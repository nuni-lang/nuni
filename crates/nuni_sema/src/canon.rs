//! Canonicalization: the CST of one module to its HIR.
//!
//! Resolves every name (locals by lexical scope, then the module's top-level definitions),
//! checks the binding rules Elm checks in its Names phase, pairs annotations with their
//! definitions, and orders the definitions for inference.
//!
//! Binding rules, as in elm 0.19.1:
//! - A parameter or lambda binder may not shadow a local or a top-level name
//!   (`Canonicalize/Environment.hs:140`, `addLocalBoth`), nor repeat within one pattern list.
//! - A top-level name may be defined once (NAME CLASH).
//! - `exposing` may list only defined names, each once (`Canonicalize/Module.hs:225-277`).
//! - An annotation must be followed by the definition of the same name; a mismatch is a
//!   *syntax* error in Elm (`Parse/Declaration.hs:107`).
//!
//! Definition order (`Canonicalize/Module.hs:70-117,187-202`): strongly connected components
//! over *all* references give the inference order (Tarjan, dependencies first). Each cyclic
//! component is split again using only *direct* references, those not under a lambda, and
//! only from zero-parameter definitions; a cycle there would never terminate (CYCLIC VALUE).

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use nuni_base::{Diagnostic, Idx, IndexVec, Phase, Span, Symbol, codes};
use nuni_ir::{
    AnnId, AnnKind, Def, DefIndex, ExprId, ExprKind, GlobalRef, Hir, ItemKind, ItemRef, Literal,
    LocalId, PatId, PatKind, Range, TyCon,
};
use nuni_syntax::ast::{self, Syntax};
use nuni_syntax::{NodeId, SyntaxKind, TokenKind};

use crate::ModuleInput;

struct Lower<'a> {
    c: &'a ModuleInput<'a>,
    hir: Hir,
    diags: Vec<Diagnostic>,
    top: HashMap<Symbol, DefIndex>,
    /// Binders in scope, innermost last, for truncation at scope exit.
    scope: Vec<Symbol>,
    /// The bindings of each name in scope, innermost last: O(1) lookup and shadowing checks.
    in_scope: HashMap<Symbol, Vec<LocalId>>,
    /// Per definition: every top-level it references, and those referenced directly.
    deps: IndexVec<DefIndex, (Vec<DefIndex>, Vec<DefIndex>)>,
    current: Option<DefIndex>,
    lambda_depth: u32,
    /// Scratch child lists for the views' `*_into` helpers, reused across the recursion.
    scratch: Vec<Vec<NodeId>>,
}

impl<'a> Lower<'a> {
    fn span(&self, (s, e): (u32, u32)) -> Span {
        Span::new(self.c.file, s, e)
    }

    /// A construct the parser accepts and canon does not handle yet (plan M2-D6): a Names
    /// error, so the module is never accepted by mistake.
    fn unsupported(&mut self, id: NodeId, kind: SyntaxKind) {
        let at = self.node_bytes(id);
        self.names(codes::UNSUPPORTED, at, format!("{kind:?} is not supported yet"));
    }

    fn names(&mut self, code: nuni_base::DiagCode, at: (u32, u32), msg: String) {
        let span = self.span(at);
        self.diags.push(Diagnostic::error(Phase::Names, code, span, msg));
    }

    /// The byte range of a node, from its first to its last significant token (trivia
    /// excluded).
    fn node_bytes(&self, id: NodeId) -> (u32, u32) {
        let t = self.c.tree;
        match (t.first_significant(id), t.last_significant(id)) {
            (Some(first), Some(last)) => (t.tokens.range(first).0, t.tokens.range(last).1),
            _ => {
                let at = t.tokens.start[t.node(id).first_token as usize];
                (at, at)
            }
        }
    }

    /// The first significant token of a node.
    fn first_sig(&self, id: NodeId) -> Option<u32> {
        self.c.tree.first_significant(id)
    }

    fn sym_of(&self, token: u32) -> Option<(Option<Symbol>, Symbol)> {
        let (q, n) = self.c.tree.name_syms.get(token)?;
        let q = (q != nuni_syntax::NO_QUALIFIER).then(|| Symbol::from_raw(q));
        Some((q, Symbol::from_raw(n)))
    }

    fn text(&self, s: Symbol) -> &str {
        self.c.interner.resolve(s)
    }

    // ---- top level ----

    /// A scratch list from the pool.
    fn take(&mut self) -> Vec<NodeId> {
        self.scratch.pop().unwrap_or_default()
    }

    /// Returns a scratch list to the pool.
    fn give(&mut self, mut v: Vec<NodeId>) {
        v.clear();
        self.scratch.push(v);
    }

    fn module(&mut self) {
        let t = self.c.tree;
        let mut decls: Vec<NodeId> = Vec::new();
        let mut header = None;
        let mut items = Vec::new();
        Syntax::root(t).children_into(&mut items);
        for child in items {
            match t.node(child).kind {
                SyntaxKind::ModuleHeader => header = Some(child),
                SyntaxKind::ValueDecl => decls.push(child),
                SyntaxKind::Error | SyntaxKind::Eof => {}
                kind => self.unsupported(child, kind),
            }
        }

        // An annotation is the definition's own child; the parser checks that it names the
        // definition (`Parse/Declaration.hs` `chompMatchingName`).
        let defs: Vec<(NodeId, Option<NodeId>)> = decls
            .into_iter()
            .map(|d| {
                let ann = ast::ValueDecl::cast(t, d)
                    .and_then(|v| v.annotation())
                    .map(|a| a.syntax().id());
                (d, ann)
            })
            .collect();

        // Register top-level names first, so bodies can refer to later definitions.
        let mut lowered: Vec<(DefIndex, NodeId, Option<NodeId>)> = Vec::new();
        for (d, ann) in defs {
            let Some((_, name)) = self.decl_name(d) else { continue };
            let name_tok = self.first_sig(d).expect("named decl has a token");
            let name_span = self.c.tree.tokens.range(name_tok);
            let idx = self.hir.defs.push(Def {
                name,
                name_span,
                params: Range::default(),
                body: ExprId(0),
                annotation: None,
                exposed: false,
            });
            self.deps.push((Vec::new(), Vec::new()));
            if let std::collections::hash_map::Entry::Vacant(e) = self.top.entry(name) {
                e.insert(idx);
            } else {
                let msg =
                    format!("there are multiple top-level definitions of `{}`", self.text(name));
                self.names(codes::NAME_CLASH, name_span, msg);
            }
            lowered.push((idx, d, ann));
        }

        for (idx, d, ann) in lowered {
            self.current = Some(idx);
            let annotation = ann.and_then(|a| self.annotation(a));
            let (params, body) = self.value_decl(d);
            let def = &mut self.hir.defs[idx];
            def.params = params;
            def.body = body;
            def.annotation = annotation;
        }
        self.current = None;

        self.exposing(header);
        self.order();
    }

    fn decl_name(&self, d: NodeId) -> Option<(Option<Symbol>, Symbol)> {
        self.first_sig(d).and_then(|tok| self.sym_of(tok))
    }

    fn exposing(&mut self, header: Option<NodeId>) {
        let t = self.c.tree;
        // No header means `module Main exposing (..)`.
        let Some(h) = header else {
            for i in 0..self.hir.defs.len() {
                self.hir.defs[DefIndex::from_usize(i)].exposed = true;
            }
            return;
        };
        let Some(exp) = ast::ModuleHeader::cast(t, h).and_then(|h| h.exposing()) else {
            return;
        };
        if exp.exposes_all() {
            for i in 0..self.hir.defs.len() {
                self.hir.defs[DefIndex::from_usize(i)].exposed = true;
            }
            return;
        }
        // Exposed operators come with infix declarations, beyond milestone 1 (M2-D6).
        let ops: Vec<NodeId> = exp
            .syntax()
            .children_rev()
            .filter(|&c| t.node(c).kind == SyntaxKind::ExposedOperator)
            .collect();
        for op in ops.into_iter().rev() {
            self.unsupported(op, SyntaxKind::ExposedOperator);
        }
        let mut seen: HashSet<Symbol> = HashSet::default();
        let mut items = Vec::new();
        exp.names_into(&mut items);
        for item in items {
            let Some(tok) = self.first_sig(item) else { continue };
            let Some((_, name)) = self.sym_of(tok) else { continue };
            let at = self.node_bytes(item);
            if seen.contains(&name) {
                let msg = format!("`{}` is exposed more than once", self.text(name));
                self.names(codes::EXPORT_DUPLICATE, at, msg);
                continue;
            }
            seen.insert(name);
            match self.top.get(&name) {
                Some(&idx) if t.tokens.kind[tok as usize] == TokenKind::LowerName => {
                    self.hir.defs[idx].exposed = true
                }
                _ => {
                    let msg =
                        format!("this module exposes `{}`, but it is not defined", self.text(name));
                    self.names(codes::EXPORT_NOT_FOUND, at, msg);
                }
            }
        }
    }

    // ---- definitions and expressions ----

    fn value_decl(&mut self, d: NodeId) -> (Range, ExprId) {
        self.function(d, false)
    }

    /// Lowers the parameters and body of a definition or a lambda (`id`'s pattern children,
    /// then its one other child). A lambda's body is `delayed`: references in it do not count
    /// as direct uses for the cycle check.
    fn function(&mut self, id: NodeId, delayed: bool) -> (Range, ExprId) {
        let t = self.c.tree;
        let mut pats = self.take();
        let body_node = if let Some(d) = ast::ValueDecl::cast(t, id) {
            d.params_into(&mut pats);
            d.body()
        } else if let Some(l) = ast::ELambda::cast(t, id) {
            l.params_into(&mut pats);
            l.body()
        } else {
            None
        };
        let mark = self.scope.len();
        let params = self.binders(&pats);
        self.give(pats);
        self.lambda_depth += u32::from(delayed);
        let body = match body_node {
            Some(b) => self.expr(b),
            None => {
                let at = self.node_bytes(id);
                self.error_expr(at)
            }
        };
        self.lambda_depth -= u32::from(delayed);
        self.exit_scope(mark);
        (self.hir.push_extra(params.into_iter().map(|p| p.0)), body)
    }

    /// Binds one pattern list (parameters of a definition or a lambda), checking duplicates
    /// within the list and shadowing of anything in scope.
    fn binders(&mut self, pats: &[NodeId]) -> Vec<PatId> {
        let t = self.c.tree;
        let mut bound_here: HashSet<Symbol> = HashSet::default();
        let mut out = Vec::new();
        for &p in pats {
            let at = self.node_bytes(p);
            let kind = match t.node(p).kind {
                SyntaxKind::PVar => {
                    let tok = self.first_sig(p).expect("PVar has a token");
                    let (_, name) = self.sym_of(tok).expect("PVar is a name");
                    if bound_here.contains(&name) {
                        let msg = format!(
                            "the name `{}` is used for more than one argument",
                            self.text(name)
                        );
                        self.names(codes::DUPLICATE_PARAMETER, at, msg);
                    } else if self.in_scope.get(&name).is_some_and(|b| !b.is_empty())
                        || self.top.contains_key(&name)
                    {
                        let msg = format!(
                            "the name `{}` is first defined elsewhere; shadowing is not allowed",
                            self.text(name)
                        );
                        self.names(codes::SHADOWING, at, msg);
                    }
                    bound_here.insert(name);
                    let local = self.hir.locals.push((name, at));
                    self.scope.push(name);
                    self.in_scope.entry(name).or_default().push(local);
                    PatKind::Var(local)
                }
                SyntaxKind::PAnything => PatKind::Anything,
                kind => {
                    self.unsupported(p, kind);
                    PatKind::Error
                }
            };
            let id = self.hir.pats.push(kind);
            self.hir.pat_span.push(at);
            out.push(id);
        }
        out
    }

    /// Leaves every scope entered since `mark`.
    fn exit_scope(&mut self, mark: usize) {
        for name in self.scope.drain(mark..) {
            if let Some(b) = self.in_scope.get_mut(&name) {
                b.pop();
            }
        }
    }

    fn push_expr(&mut self, kind: ExprKind, at: (u32, u32)) -> ExprId {
        self.hir.expr_span.push(at);
        self.hir.exprs.push(kind)
    }

    fn error_expr(&mut self, at: (u32, u32)) -> ExprId {
        self.push_expr(ExprKind::Error, at)
    }

    fn expr(&mut self, id: NodeId) -> ExprId {
        let t = self.c.tree;
        let at = self.node_bytes(id);
        match t.node(id).kind {
            SyntaxKind::ELiteral => {
                let tok = self.first_sig(id).expect("literal token");
                let lit = match t.tokens.kind[tok as usize] {
                    TokenKind::Int => Literal::Int,
                    TokenKind::Float => Literal::Float,
                    TokenKind::String | TokenKind::MultiString => Literal::String,
                    TokenKind::Char => Literal::Char,
                    _ => Literal::Unit,
                };
                self.push_expr(ExprKind::Literal(lit), at)
            }
            SyntaxKind::EVar => {
                let tok = self.first_sig(id).expect("variable token");
                let kind = t.tokens.kind[tok as usize];
                let (qual, name) = self.sym_of(tok).expect("variable is a name");
                if kind == TokenKind::LowerName && qual.is_none() {
                    if let Some(&local) = self.in_scope.get(&name).and_then(|b| b.last()) {
                        return self.push_expr(ExprKind::Local(local), at);
                    }
                    if let Some(&def) = self.top.get(&name) {
                        if let Some(cur) = self.current {
                            self.deps[cur].0.push(def);
                            if self.lambda_depth == 0 {
                                self.deps[cur].1.push(def);
                            }
                        }
                        let r = GlobalRef {
                            module: self.c.module,
                            item: ItemRef::new(ItemKind::Value, def.0),
                        };
                        return self.push_expr(ExprKind::Global(r), at);
                    }
                }
                let text = match qual {
                    Some(q) => format!("{}.{}", self.text(q), self.text(name)),
                    None => self.text(name).to_owned(),
                };
                self.names(
                    codes::UNBOUND_VARIABLE,
                    at,
                    format!("I cannot find a `{text}` variable"),
                );
                self.error_expr(at)
            }
            SyntaxKind::ELambda => {
                let (params, body) = self.function(id, true);
                self.push_expr(ExprKind::Lambda { params, body }, at)
            }
            SyntaxKind::ECall => {
                let mut parts = self.take();
                ast::ECall::cast(t, id).expect("kind checked").parts_into(&mut parts);
                let func = self.expr(parts[0]);
                let args: Vec<ExprId> = parts[1..].iter().map(|&c| self.expr(c)).collect();
                self.give(parts);
                let args = self.hir.push_extra(args.into_iter().map(|a| a.0));
                self.push_expr(ExprKind::Call { func, args }, at)
            }
            SyntaxKind::EParen => match ast::EParen::cast(t, id).and_then(|p| p.inner()) {
                Some(inner) => self.expr(inner),
                None => self.error_expr(at),
            },
            SyntaxKind::EUnit => self.push_expr(ExprKind::Literal(Literal::Unit), at),
            SyntaxKind::Missing | SyntaxKind::Error => self.error_expr(at),
            kind => {
                self.unsupported(id, kind);
                self.error_expr(at)
            }
        }
    }

    fn annotation(&mut self, a: NodeId) -> Option<AnnId> {
        let ty = ast::Annotation::cast(self.c.tree, a)?.tipe()?;
        Some(self.ann(ty))
    }

    fn ann(&mut self, id: NodeId) -> AnnId {
        let t = self.c.tree;
        let at = self.node_bytes(id);
        let kind = match t.node(id).kind {
            SyntaxKind::TVar => {
                let tok = self.first_sig(id).expect("type variable token");
                AnnKind::Var(self.sym_of(tok).expect("name").1)
            }
            SyntaxKind::TUnit => AnnKind::Unit,
            // A type with arguments is beyond milestone 1's types.
            SyntaxKind::TCon if ast::TCon::cast(t, id).is_some_and(|c| c.has_args()) => {
                self.unsupported(id, SyntaxKind::TCon);
                AnnKind::Error
            }
            SyntaxKind::TCon => {
                let tok = self.first_sig(id).expect("type token");
                match self.sym_of(tok) {
                    None => AnnKind::Error,
                    Some((None, n)) if n == Symbol::INT => AnnKind::Con(TyCon::INT),
                    Some((None, n)) if n == Symbol::FLOAT => AnnKind::Con(TyCon::FLOAT),
                    Some((None, n)) if n == Symbol::STRING => AnnKind::Con(TyCon::STRING),
                    Some((None, n)) if n == Symbol::CHAR => AnnKind::Con(TyCon::CHAR),
                    Some((_, n)) => {
                        let msg = format!("I cannot find a `{}` type", self.text(n));
                        self.names(codes::UNKNOWN_TYPE, at, msg);
                        AnnKind::Error
                    }
                }
            }
            SyntaxKind::TArrow => {
                // A flat chain `a -> b -> c` is right-associative: `a -> (b -> c)`.
                let mut cs = self.take();
                ast::TArrow::cast(t, id).expect("kind checked").parts_into(&mut cs);
                let mut parts: Vec<AnnId> = cs.iter().map(|&c| self.ann(c)).collect();
                self.give(cs);
                let mut result = parts.pop().unwrap_or_else(|| self.push_ann(AnnKind::Error, at));
                while let Some(arg) = parts.pop() {
                    let span = (self.hir.ann_span[arg].0, at.1);
                    result = self.push_ann(AnnKind::Arrow(arg, result), span);
                }
                return result;
            }
            SyntaxKind::TParen => match ast::TParen::cast(t, id).and_then(|p| p.inner()) {
                Some(inner) => return self.ann(inner),
                None => AnnKind::Error,
            },
            SyntaxKind::Missing | SyntaxKind::Error => AnnKind::Error,
            kind => {
                self.unsupported(id, kind);
                AnnKind::Error
            }
        };
        self.push_ann(kind, at)
    }

    fn push_ann(&mut self, kind: AnnKind, at: (u32, u32)) -> AnnId {
        self.hir.ann_span.push(at);
        self.hir.anns.push(kind)
    }

    // ---- ordering ----

    fn order(&mut self) {
        let n = self.hir.defs.len();
        let all: Vec<Vec<usize>> = (0..n)
            .map(|i| self.deps[DefIndex::from_usize(i)].0.iter().map(|d| d.index()).collect())
            .collect();
        let sccs = tarjan(n, &all);
        for scc in &sccs {
            let cyclic = scc.len() > 1 || all[scc[0]].contains(&scc[0]);
            if !cyclic {
                continue;
            }
            // Direct references from zero-parameter definitions, within the component.
            let local: HashMap<usize, usize> =
                scc.iter().enumerate().map(|(k, &d)| (d, k)).collect();
            let direct: Vec<Vec<usize>> = scc
                .iter()
                .map(|&d| {
                    let def = &self.hir.defs[DefIndex::from_usize(d)];
                    if def.params.len > 0 {
                        return Vec::new();
                    }
                    self.deps[DefIndex::from_usize(d)]
                        .1
                        .iter()
                        .filter_map(|x| local.get(&x.index()).copied())
                        .collect()
                })
                .collect();
            for sub in tarjan(scc.len(), &direct) {
                let bad = sub.len() > 1 || direct[sub[0]].contains(&sub[0]);
                if bad {
                    let first = DefIndex::from_usize(scc[*sub.iter().min().expect("non-empty")]);
                    let def = self.hir.defs[first];
                    let msg = format!(
                        "the `{}` value is defined directly in terms of itself, causing an infinite loop",
                        self.text(def.name)
                    );
                    self.names(codes::CYCLIC_VALUE, def.name_span, msg);
                }
            }
        }
        self.hir.sccs =
            sccs.into_iter().map(|s| s.into_iter().map(DefIndex::from_usize).collect()).collect();
    }
}

/// Tarjan's strongly connected components (Tarjan 1972), iterative so deep dependency chains
/// cannot overflow the stack. Components come out in reverse topological order: every
/// component appears after the components it depends on. Each component's members are in
/// ascending order.
pub fn tarjan(n: usize, edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const UNSEEN: usize = usize::MAX;
    let mut index = vec![UNSEEN; n];
    let mut low = vec![0; n];
    let mut on_stack = vec![false; n];
    let mut stack = Vec::new();
    let mut out = Vec::new();
    let mut next = 0;
    for root in 0..n {
        if index[root] != UNSEEN {
            continue;
        }
        let mut call: Vec<(usize, usize)> = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&mut (v, ref mut i)) = call.last_mut() {
            if let Some(&w) = edges[v].get(*i) {
                *i += 1;
                if index[w] == UNSEEN {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    call.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(parent, _)) = call.last() {
                    low[parent] = low[parent].min(low[v]);
                }
                if low[v] == index[v] {
                    let mut comp = Vec::new();
                    loop {
                        let w = stack.pop().expect("on stack");
                        on_stack[w] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    comp.sort_unstable();
                    out.push(comp);
                }
            }
        }
    }
    out
}

/// Canonicalizes one module.
pub fn canonicalize(c: &ModuleInput<'_>) -> (Hir, Vec<Diagnostic>) {
    let mut l = Lower {
        c,
        hir: Hir { module: c.module, ..Hir::default() },
        diags: Vec::new(),
        top: HashMap::default(),
        scope: Vec::new(),
        in_scope: HashMap::default(),
        deps: IndexVec::new(),
        current: None,
        lambda_depth: 0,
        scratch: Vec::new(),
    };
    l.module();
    (l.hir, l.diags)
}

#[cfg(test)]
mod tests {
    use super::tarjan;

    #[test]
    fn tarjan_orders_dependencies_first_and_finds_self_loops() {
        // 0 -> 1 -> 2 -> 1, 3 -> 3, 4 alone.
        let edges = vec![vec![1], vec![2], vec![1], vec![3], vec![]];
        let sccs = tarjan(5, &edges);
        let pos = |x: usize| sccs.iter().position(|c| c.contains(&x)).unwrap();
        assert!(pos(1) < pos(0), "dependencies come first: {sccs:?}");
        assert_eq!(sccs[pos(1)], vec![1, 2]);
        assert_eq!(sccs[pos(3)], vec![3]);
        assert_eq!(sccs.len(), 4);
    }

    #[test]
    fn tarjan_handles_long_chains_without_recursion() {
        let n = 200_000;
        let edges: Vec<Vec<usize>> =
            (0..n).map(|i| if i + 1 < n { vec![i + 1] } else { vec![] }).collect();
        let sccs = tarjan(n, &edges);
        assert_eq!(sccs.len(), n);
        assert_eq!(sccs[0], vec![n - 1]);
    }
}
