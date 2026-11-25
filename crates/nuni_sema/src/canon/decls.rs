//! Declarations: union types, aliases and their types (`Environment/Local.hs`, `Type.hs`),
//! `infix` declarations, ports and effect managers (`Effects.hs`), and the module's
//! `exposing` list (`Module.hs` `canonicalizeExports`).

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{Symbol, codes};
use nuni_ir::{
    AliasDecl, AnnId, AnnKind, Assoc, BinopDecl, CtorDecl, GlobalRef, ItemKind, ItemRef, TyCon,
    TypeNode, TypeView, UnionDecl, Visibility,
};
use nuni_syntax::{NodeId, SyntaxKind, TokenKind};

use super::Lower;
use super::env::Exposed;
use super::env::Lookup;
use crate::types::TypeBuilder;

impl Lower<'_> {
    /// A union's or alias's name token and parameter tokens (its own lower names before `=`).
    fn type_head_tokens(&self, d: NodeId) -> Option<(u32, Vec<u32>)> {
        let t = self.c.tree;
        let toks = self.own_tokens(d);
        let name = *toks.iter().find(|&&k| t.tokens.kind[k as usize] == TokenKind::UpperName)?;
        let params = toks
            .iter()
            .copied()
            .skip_while(|&k| k != name)
            .skip(1)
            .take_while(|&k| t.tokens.kind[k as usize] == TokenKind::LowerName)
            .collect();
        Some((name, params))
    }

    /// Registers the module's types: a name used twice is a clash (`addTypes`).
    pub(super) fn declare_types(&mut self, unions: &[NodeId], aliases: &[NodeId]) {
        let mut seen: HashSet<Symbol> = HashSet::default();
        let decls = unions.iter().map(|&d| (d, true)).chain(aliases.iter().map(|&d| (d, false)));
        for (d, is_union) in decls {
            let (name, params, name_span) = match self.type_head_tokens(d) {
                Some((k, ps)) => (
                    self.sym_of(k).map_or(super::NO_NAME, |s| s.1),
                    ps.iter().filter_map(|&p| self.sym_of(p).map(|s| s.1)).collect(),
                    self.token_bytes(k),
                ),
                None => (super::NO_NAME, Vec::new(), self.node_bytes(d)),
            };
            let item = if is_union {
                let i = self.hir.unions.len() as u32;
                self.hir.unions.push(UnionDecl {
                    name,
                    name_span,
                    params,
                    ctors: Vec::new(),
                    visibility: Visibility::Private,
                });
                ItemRef::new(ItemKind::Union, i)
            } else {
                let i = self.hir.aliases.len() as u32;
                let body = self.push_ann(AnnKind::Error, name_span);
                self.hir.aliases.push(AliasDecl {
                    name,
                    name_span,
                    params,
                    body,
                    record_fields: None,
                    exposed: false,
                });
                ItemRef::new(ItemKind::Alias, i)
            };
            if name == super::NO_NAME {
                continue;
            }
            if !seen.insert(name) {
                let msg = format!("there are multiple types named `{}`", self.text(name));
                self.names(codes::DUPLICATE_TYPE, name_span, msg);
                continue;
            }
            self.top_types.insert(name, item);
        }
    }

    /// Checks and canonicalizes the module's types: parameters, recursive aliases, alias
    /// bodies and constructor arguments, and registers the constructors (`addCtors`).
    pub(super) fn define_types(&mut self, unions: &[NodeId], aliases: &[NodeId]) {
        let t = self.c.tree;
        // Recursive aliases: Tarjan over unqualified references between aliases
        // (`Local.hs` `addAliases`, `getEdges`).
        let alias_index: HashMap<Symbol, usize> = (0..aliases.len())
            .filter_map(|i| {
                let a = &self.hir.aliases[i];
                (self.top_types.get(&a.name) == Some(&ItemRef::new(ItemKind::Alias, i as u32)))
                    .then_some((a.name, i))
            })
            .collect();
        let edges: Vec<Vec<usize>> = aliases
            .iter()
            .map(|&d| {
                let mut heads = Vec::new();
                if let Some(body) = self.type_child(d) {
                    self.unqualified_heads(body, &mut heads);
                }
                heads.iter().filter_map(|h| alias_index.get(h).copied()).collect()
            })
            .collect();
        let mut recursive = vec![false; aliases.len()];
        for scc in super::tarjan(aliases.len(), &edges) {
            if scc.len() > 1 || edges[scc[0]].contains(&scc[0]) {
                let first = scc[0];
                let a = &self.hir.aliases[first];
                let msg = format!("the type alias `{}` refers to itself", self.text(a.name));
                let at = a.name_span;
                self.names(codes::RECURSIVE_ALIAS, at, msg);
                for i in scc {
                    recursive[i] = true;
                }
            }
        }

        let mut ctors_seen: HashSet<Symbol> = HashSet::default();
        let mut ctor_index = 0u32;
        for (u, &d) in unions.iter().enumerate() {
            let params = self.hir.unions[u].params.clone();
            let name = self.hir.unions[u].name;
            self.check_params(&params, d, "union");
            let mut vars = Vec::new();
            let variants: Vec<NodeId> = t
                .children(d)
                .into_iter()
                .filter(|&c| t.node(c).kind == SyntaxKind::Variant)
                .collect();
            let mut ctors = Vec::new();
            for v in variants {
                let Some(k) = self.first_sig(v) else { continue };
                let Some((_, cname)) = self.sym_of(k) else { continue };
                let name_span = self.token_bytes(k);
                let arg_nodes = t.children(v);
                for &a in &arg_nodes {
                    self.type_vars(a, &mut vars);
                }
                let args: Vec<AnnId> = arg_nodes.iter().map(|&a| self.ty(a)).collect();
                let args = self.hir.push_extra(args.into_iter().map(|a| a.0));
                self.own_ctor_arity.push(arg_nodes.len() as u32);
                ctors.push(CtorDecl { name: cname, name_span, args });
                self.add_ctor(
                    &mut ctors_seen,
                    cname,
                    name_span,
                    ItemRef::new(ItemKind::Ctor, ctor_index),
                );
                ctor_index += 1;
            }
            // A union may not use a variable it does not declare (`checkUnionFreeVars`).
            for (v, at) in vars {
                if !params.contains(&v) {
                    let msg = format!(
                        "the type `{}` uses a type variable `{}` it does not declare",
                        self.text(name),
                        self.text(v)
                    );
                    self.names(codes::UNBOUND_TYPE_VARIABLE, at, msg);
                }
            }
            self.hir.unions[u].ctors = ctors;
        }

        for (i, &d) in aliases.iter().enumerate() {
            let params = self.hir.aliases[i].params.clone();
            let name = self.hir.aliases[i].name;
            self.check_params(&params, d, "alias");
            let Some(body) = self.type_child(d) else { continue };
            // An alias's variables are exactly its parameters (`checkAliasFreeVars`).
            let mut vars = Vec::new();
            self.type_vars(body, &mut vars);
            let used: HashSet<Symbol> = vars.iter().map(|(v, _)| *v).collect();
            let unused: Vec<&Symbol> = params.iter().filter(|p| !used.contains(p)).collect();
            let unbound: Vec<&(Symbol, (u32, u32))> =
                vars.iter().filter(|(v, _)| !params.contains(v)).collect();
            if !unused.is_empty() || !unbound.is_empty() {
                let at = self.hir.aliases[i].name_span;
                let list = |vs: Vec<Symbol>, what: &str| {
                    let names: Vec<String> =
                        vs.into_iter().map(|v| format!("`{}`", self.text(v))).collect();
                    (!names.is_empty()).then(|| format!("{what} {}", names.join(", ")))
                };
                let mut unbound_names: Vec<Symbol> = unbound.iter().map(|(v, _)| *v).collect();
                let mut seen = HashSet::default();
                unbound_names.retain(|v| seen.insert(*v));
                let detail: Vec<String> = [
                    list(unused.iter().map(|v| **v).collect(), "unused:"),
                    list(unbound_names, "undeclared:"),
                ]
                .into_iter()
                .flatten()
                .collect();
                let msg = format!(
                    "the type alias `{}` must use exactly the type variables it declares ({})",
                    self.text(name),
                    detail.join("; ")
                );
                self.names(codes::ALIAS_TYPE_VARIABLES, at, msg);
            }
            if recursive[i] {
                continue;
            }
            let ann = self.ty(body);
            self.hir.aliases[i].body = ann;
            // A record alias (not extensible) has a constructor, its fields in declaration
            // order (`Local.hs` `canonicalizeAlias`).
            let inner = self.unparen(body);
            if t.node(inner).kind == SyntaxKind::TRecord
                && self.own_token(inner, TokenKind::Bar).is_none()
            {
                let fields = self.record_field_names(inner);
                self.hir.aliases[i].record_fields = Some(fields);
                let at = self.hir.aliases[i].name_span;
                self.add_ctor(&mut ctors_seen, name, at, ItemRef::new(ItemKind::Alias, i as u32));
            }
        }
    }

    fn add_ctor(
        &mut self,
        seen: &mut HashSet<Symbol>,
        name: Symbol,
        at: (u32, u32),
        item: ItemRef,
    ) {
        if !seen.insert(name) {
            let msg = format!("there are multiple constructors named `{}`", self.text(name));
            self.names(codes::DUPLICATE_CTOR, at, msg);
            return;
        }
        self.top_ctors.insert(name, item);
    }

    /// A declaration's parameters must be distinct (`DuplicateUnionArg`, `DuplicateAliasArg`).
    fn check_params(&mut self, params: &[Symbol], d: NodeId, what: &str) {
        let mut seen = HashSet::default();
        for &p in params {
            if !seen.insert(p) {
                let at = self.node_bytes(d);
                let msg =
                    format!("this {what} declares the type variable `{}` twice", self.text(p));
                self.names(codes::DUPLICATE_TYPE_PARAM, at, msg);
            }
        }
    }

    /// The type child of a declaration (an alias body, a port's type).
    fn type_child(&self, d: NodeId) -> Option<NodeId> {
        let t = self.c.tree;
        t.children(d).into_iter().find(|&c| {
            matches!(
                t.node(c).kind,
                SyntaxKind::TVar
                    | SyntaxKind::TCon
                    | SyntaxKind::TArrow
                    | SyntaxKind::TParen
                    | SyntaxKind::TUnit
                    | SyntaxKind::TTuple
                    | SyntaxKind::TRecord
                    | SyntaxKind::Missing
                    | SyntaxKind::Error
            )
        })
    }

    fn unparen(&self, mut id: NodeId) -> NodeId {
        let t = self.c.tree;
        while t.node(id).kind == SyntaxKind::TParen {
            match t.children(id).first() {
                Some(&inner) => id = inner,
                None => break,
            }
        }
        id
    }

    fn record_field_names(&self, r: NodeId) -> Vec<Symbol> {
        let t = self.c.tree;
        t.children(r)
            .into_iter()
            .filter(|&f| t.node(f).kind == SyntaxKind::TField)
            .filter_map(|f| self.first_sig(f).and_then(|k| self.sym_of(k)).map(|s| s.1))
            .collect()
    }

    /// The unqualified type names a type mentions (`getEdges`).
    fn unqualified_heads(&self, id: NodeId, out: &mut Vec<Symbol>) {
        let t = self.c.tree;
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            if t.node(n).kind == SyntaxKind::TCon
                && let Some(k) = self.first_sig(n)
                && t.tokens.kind[k as usize] == TokenKind::UpperName
                && let Some((None, name)) = self.sym_of(k)
            {
                out.push(name);
            }
            stack.extend(t.children(n));
        }
    }

    /// Every type variable a type mentions, with its span: `TVar`s and record extensions.
    fn type_vars(&self, id: NodeId, out: &mut Vec<(Symbol, (u32, u32))>) {
        let t = self.c.tree;
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            match t.node(n).kind {
                SyntaxKind::TVar => {
                    if let Some(k) = self.first_sig(n)
                        && let Some((_, v)) = self.sym_of(k)
                    {
                        out.push((v, self.token_bytes(k)));
                    }
                }
                SyntaxKind::TRecord => {
                    if let Some(k) = self.record_ext(n)
                        && let Some((_, v)) = self.sym_of(k)
                    {
                        out.push((v, self.token_bytes(k)));
                    }
                }
                _ => {}
            }
            stack.extend(t.children(n));
        }
    }

    /// A type's head: the module's own type, else an imported one (`Env.findType`,
    /// `findTypeQual`), with its arity.
    fn type_head(&mut self, tok: u32, at: (u32, u32)) -> Option<(GlobalRef, usize)> {
        let (qual, name) = self.sym_of(tok)?;
        let found = match qual {
            None => match self.top_types.get(&name) {
                Some(&item) => Some(GlobalRef { module: self.c.module, item }),
                None => {
                    let l = self.foreign.exposed(super::env::Ns::Types, name);
                    self.report_lookup("type", None, name, at, l)
                }
            },
            Some(q) => {
                let l: Lookup = self.foreign.qualified(super::env::Ns::Types, q, name);
                self.report_lookup("type", qual, name, at, l)
            }
        }?;
        let arity = if found == GlobalRef::LIST {
            1
        } else if found.module == self.c.module {
            match found.item.kind() {
                ItemKind::Union => self.hir.unions[found.item.index() as usize].params.len(),
                _ => self.hir.aliases[found.item.index() as usize].params.len(),
            }
        } else {
            let iface = self.foreign.interfaces[&found.module];
            match found.item.kind() {
                ItemKind::Union => iface.unions[found.item.index() as usize].params.len(),
                _ => iface.aliases[found.item.index() as usize].params.len(),
            }
        };
        Some((found, arity))
    }

    /// The canonical name of a type head, as interface types name it.
    pub(super) fn tycon_of(&self, g: GlobalRef) -> TyCon {
        crate::types::tycon(&self.hir, &self.foreign.interfaces, self.c.module, self.c.canonical, g)
    }

    /// A type annotation (`Type.canonicalize`).
    pub(super) fn ty(&mut self, id: NodeId) -> AnnId {
        let t = self.c.tree;
        let at = self.node_bytes(id);
        let kind = match t.node(id).kind {
            SyntaxKind::TVar => match self.first_sig(id).and_then(|k| self.sym_of(k)) {
                Some((_, v)) => AnnKind::Var(v),
                None => AnnKind::Error,
            },
            SyntaxKind::TUnit => AnnKind::Unit,
            SyntaxKind::TCon => {
                let Some(tok) = self.first_sig(id) else {
                    return self.push_ann(AnnKind::Error, at);
                };
                let arg_nodes = t.children(id);
                let args: Vec<AnnId> = arg_nodes.iter().map(|&a| self.ty(a)).collect();
                match self.type_head(tok, self.token_bytes(tok)) {
                    Some((g, arity)) if arity == args.len() => {
                        let head = self.hir.heads.len() as u32;
                        self.hir.heads.push(g);
                        let args = self.hir.push_extra(args.into_iter().map(|a| a.0));
                        AnnKind::App { head, args }
                    }
                    Some((g, arity)) => {
                        let name = self.tycon_of(g).name;
                        let msg = format!(
                            "the `{}` type needs {arity} argument{}, but it got {}",
                            self.text(name),
                            if arity == 1 { "" } else { "s" },
                            args.len()
                        );
                        self.names(codes::TYPE_ARITY, at, msg);
                        AnnKind::Error
                    }
                    None => AnnKind::Error,
                }
            }
            SyntaxKind::TArrow => {
                // A flat chain `a -> b -> c` is right-associative: `a -> (b -> c)`.
                let parts: Vec<AnnId> = t.children(id).into_iter().map(|c| self.ty(c)).collect();
                let mut parts = parts;
                let mut result = parts.pop().unwrap_or_else(|| self.push_ann(AnnKind::Error, at));
                while let Some(arg) = parts.pop() {
                    let span = (self.hir.ann_span[arg].0, at.1);
                    result = self.push_ann(AnnKind::Arrow(arg, result), span);
                }
                return result;
            }
            SyntaxKind::TParen => match t.children(id).first() {
                Some(&inner) => return self.ty(inner),
                None => AnnKind::Error,
            },
            SyntaxKind::TTuple => {
                let parts: Vec<AnnId> = t.children(id).into_iter().map(|c| self.ty(c)).collect();
                if parts.len() > 3 {
                    let msg = "a tuple type has at most three parts; use a record".to_owned();
                    self.names(codes::TUPLE_TOO_LARGE, at, msg);
                    AnnKind::Error
                } else {
                    AnnKind::Tuple(self.hir.push_extra(parts.into_iter().map(|a| a.0)))
                }
            }
            SyntaxKind::TRecord => {
                let ext = self
                    .record_ext(id)
                    .and_then(|k| self.sym_of(k))
                    .map_or(u32::MAX, |s| s.1.as_u32());
                let mut seen = HashSet::default();
                let mut pairs = Vec::new();
                for f in
                    t.children(id).into_iter().filter(|&f| t.node(f).kind == SyntaxKind::TField)
                {
                    let Some(k) = self.first_sig(f) else { continue };
                    let Some((_, name)) = self.sym_of(k) else { continue };
                    let fty = match t.children(f).first() {
                        Some(&c) => self.ty(c),
                        None => self.push_ann(AnnKind::Error, at),
                    };
                    if !seen.insert(name) {
                        let msg =
                            format!("this record type has the field `{}` twice", self.text(name));
                        self.names(codes::DUPLICATE_FIELD, self.token_bytes(k), msg);
                        continue;
                    }
                    pairs.push(name.as_u32());
                    pairs.push(fty.0);
                }
                AnnKind::Record { fields: self.hir.push_extra(pairs), ext }
            }
            _ => AnnKind::Error,
        };
        self.push_ann(kind, at)
    }

    /// `infix left 6 (+) = add` (kernel packages only; `Module.hs` `canonicalizeBinop`).
    pub(super) fn infixes(&mut self, infixes: &[NodeId]) {
        let t = self.c.tree;
        for &d in infixes {
            let toks = self.own_tokens(d);
            let kind = |k: u32| t.tokens.kind[k as usize];
            let lowers: Vec<u32> =
                toks.iter().copied().filter(|&k| kind(k) == TokenKind::LowerName).collect();
            // `infix` itself lexes as a lower name: the associativity is the next one.
            let (Some(&assoc_tok), Some(&func_tok)) = (lowers.get(1), lowers.last()) else {
                continue;
            };
            let Some(&op_tok) = toks.iter().find(|&&k| kind(k).is_op_char()) else { continue };
            let Some(&prec_tok) = toks.iter().find(|&&k| kind(k) == TokenKind::Int) else {
                continue;
            };
            let (Some((_, op)), Some((_, func)), Some((_, assoc))) =
                (self.sym_of(op_tok), self.sym_of(func_tok), self.sym_of(assoc_tok))
            else {
                continue;
            };
            let (s, e) = self.token_bytes(prec_tok);
            let prec = std::str::from_utf8(&self.c.source[s as usize..e as usize])
                .ok()
                .and_then(|p| p.parse::<u8>().ok())
                .unwrap_or(0);
            let assoc = match self.text(assoc) {
                "left" => Assoc::Left,
                "right" => Assoc::Right,
                _ => Assoc::Non,
            };
            self.hir.binops.push(BinopDecl { name: op, func, assoc, prec, exposed: false });
        }
    }

    /// Ports: their types, which must be `payload -> Cmd msg` or `(payload -> msg) -> Sub msg`
    /// with a payload JSON can carry (`Effects.hs` `canonicalizePort`, `checkPayload`).
    pub(super) fn ports(&mut self, ports: &[NodeId]) {
        let mut k = 0;
        for &p in ports {
            let Some(other) = self.hir.other_values.get(k) else { break };
            if other.kind != nuni_ir::OtherValueKind::Port {
                break;
            }
            // Ports without a name token were skipped by `declare_values`.
            if self.own_token(p, TokenKind::LowerName).is_none() {
                continue;
            }
            k += 1;
            let Some(ty) = self.type_child(p) else { continue };
            let errors_before = self.diags.len();
            let ann = self.ty(ty);
            self.hir.other_values[k - 1].annotation = Some(ann);
            if self.diags.len() > errors_before {
                continue; // already rejected
            }
            let at = self.hir.other_values[k - 1].name_span;
            if let Err(why) = self.check_port(ann) {
                let name = self.hir.other_values[k - 1].name;
                let msg = format!("the port `{}` has an unsupported type: {why}", self.text(name));
                self.names(codes::BAD_PORT, at, msg);
            }
        }
    }

    fn check_port(&self, ann: AnnId) -> Result<(), &'static str> {
        const INCOMING: &str = "an incoming port must be `(payload -> msg) -> Sub msg`";
        let mut b = TypeBuilder::new(
            &self.hir,
            &self.foreign.interfaces,
            self.c.module,
            self.c.interner,
            self.c.canonical,
        );
        let ty = b.ann(ann);
        let tt = b.table();
        // `Type.delambda (Type.deepDealias t)`, from the right.
        let mut parts = Vec::new();
        let mut cur = b.dealias(ty);
        while let TypeView::Fn(a, r) = tt.view(cur) {
            parts.push(a);
            cur = b.dealias(r);
        }
        let is = |c: &TyCon, module: &str, name: &str| {
            self.text(c.module) == module
                && self.text(c.name) == name
                && c.author == Symbol::ELM
                && c.project == Symbol::CORE
        };
        let result = b.table().view(cur).to_node();
        match result {
            TypeNode::App(c, args) if args.len() == 1 && is(&c, "Platform.Cmd", "Cmd") => {
                let msg = b.dealias(args[0]);
                match parts.as_slice() {
                    [] => Err("an outgoing port needs a payload: `payload -> Cmd msg`"),
                    [payload] => {
                        if !matches!(b.table().view(msg), TypeView::Var { .. }) {
                            return Err("an outgoing port's command must be `Cmd msg`");
                        }
                        b.payload_ok(*payload)
                    }
                    _ => Err("an outgoing port takes one argument"),
                }
            }
            TypeNode::App(c, args) if args.len() == 1 && is(&c, "Platform.Sub", "Sub") => {
                let msg2 = b.dealias(args[0]);
                match parts.as_slice() {
                    [f] => {
                        let f = b.dealias(*f);
                        match b.table().view(f).to_node() {
                            TypeNode::Fn(incoming, m1) => {
                                let m1 = b.dealias(m1);
                                match (b.table().view(m1), b.table().view(msg2)) {
                                    (
                                        TypeView::Var { name: n1, .. },
                                        TypeView::Var { name: n2, .. },
                                    ) if n1 == n2 => b.payload_ok(incoming),
                                    _ => Err(INCOMING),
                                }
                            }
                            _ => Err(INCOMING),
                        }
                    }
                    _ => Err(INCOMING),
                }
            }
            _ => Err("a port must produce a `Cmd` or a `Sub`"),
        }
    }

    /// An effect manager's checks: its `command`/`subscription` types are unions of the
    /// module, and it defines `init`, `onEffects`, `onSelfMsg` and `cmdMap`/`subMap`
    /// (`Effects.hs` `verifyManager`, `verifyEffectType`).
    pub(super) fn effects(&mut self, fields: Vec<(u32, u32)>) {
        if fields.is_empty() {
            return;
        }
        let mut needed = vec!["init", "onEffects", "onSelfMsg"];
        for &(key, ty) in &fields {
            let Some((_, k)) = self.sym_of(key) else { continue };
            let command = match self.text(k) {
                "command" => true,
                "subscription" => false,
                _ => continue,
            };
            needed.push(if command { "cmdMap" } else { "subMap" });
            let Some((_, tname)) = self.sym_of(ty) else { continue };
            let union = self.top_types.get(&tname).filter(|i| i.kind() == ItemKind::Union);
            if let Some(u) = union {
                let slot =
                    if command { &mut self.hir.effect_cmd } else { &mut self.hir.effect_sub };
                *slot = Some(u.index());
            } else {
                let msg = format!(
                    "the effect type `{}` must be a union type of this module",
                    self.text(tname)
                );
                self.names(codes::EFFECT_PROBLEM, self.token_bytes(ty), msg);
            }
        }
        let at = self.token_bytes(fields[0].0);
        for f in needed {
            let defined = self
                .c
                .interner
                .get(f)
                .and_then(|s| self.top.get(&s))
                .is_some_and(|i| (i.index() as usize) < self.hir.defs.len());
            if !defined {
                let msg = format!("an effect manager must define `{f}`");
                self.names(codes::EFFECT_PROBLEM, at, msg);
            }
        }
    }

    /// The module's `exposing` list (`Module.hs` `canonicalizeExports`); no header means
    /// `exposing (..)`.
    pub(super) fn exports(&mut self, header: Option<NodeId>) {
        let t = self.c.tree;
        let exposing = header.and_then(|h| {
            t.children(h).into_iter().find(|&c| t.node(c).kind == SyntaxKind::Exposing)
        });
        let (all, entries) = match exposing {
            None if header.is_none() => (true, Vec::new()),
            None => return,
            Some(e) => self.exposing_entries(e),
        };
        if all {
            for d in self.hir.defs.iter_mut() {
                d.exposed = true;
            }
            for o in self.hir.other_values.iter_mut() {
                o.exposed = true;
            }
            for u in self.hir.unions.iter_mut() {
                u.visibility = Visibility::Open;
            }
            for a in self.hir.aliases.iter_mut() {
                a.exposed = true;
            }
            for b in self.hir.binops.iter_mut() {
                b.exposed = true;
            }
            return;
        }
        let mut seen: HashSet<Symbol> = HashSet::default();
        for (e, at) in entries {
            let name = match e {
                Exposed::Lower(n) | Exposed::Upper { name: n, .. } | Exposed::Operator(n) => n,
            };
            if !seen.insert(name) {
                let msg = format!("`{}` is exposed more than once", self.text(name));
                self.names(codes::EXPORT_DUPLICATE, at, msg);
                continue;
            }
            let ok = match e {
                Exposed::Lower(n) => match self.top.get(&n) {
                    Some(&i) => {
                        let i = i.index() as usize;
                        let ndefs = self.hir.defs.len();
                        if i < ndefs {
                            self.hir.defs[nuni_ir::DefIndex(i as u32)].exposed = true;
                            true
                        } else if self.hir.other_values[i - ndefs].kind
                            == nuni_ir::OtherValueKind::Port
                        {
                            self.hir.other_values[i - ndefs].exposed = true;
                            true
                        } else {
                            false
                        }
                    }
                    None => false,
                },
                Exposed::Operator(op) => match self.hir.binops.iter_mut().find(|b| b.name == op) {
                    Some(b) => {
                        b.exposed = true;
                        true
                    }
                    None => false,
                },
                Exposed::Upper { name: n, open } => match self.top_types.get(&n).copied() {
                    Some(i) if i.kind() == ItemKind::Union => {
                        self.hir.unions[i.index() as usize].visibility =
                            if open { Visibility::Open } else { Visibility::Closed };
                        true
                    }
                    Some(i) if !open => {
                        self.hir.aliases[i.index() as usize].exposed = true;
                        true
                    }
                    Some(_) => {
                        let msg = format!(
                            "`{}` is a type alias: it has no constructors to expose",
                            self.text(n)
                        );
                        self.names(codes::EXPORT_OPEN_ALIAS, at, msg);
                        continue;
                    }
                    None => false,
                },
            };
            if !ok {
                let msg =
                    format!("this module exposes `{}`, but it is not defined", self.text(name));
                self.names(codes::EXPORT_NOT_FOUND, at, msg);
            }
        }
    }
}

impl TypeBuilder<'_> {
    /// `checkPayload`: what JSON can carry.
    fn payload_ok(&mut self, t: nuni_ir::TypeId) -> Result<(), &'static str> {
        let t = self.dealias(t);
        match self.table().view(t).to_node() {
            TypeNode::App(c, args) => {
                // Full canonical names, as Elm compares (`ModuleName.basics`, `jsonEncode`, …).
                let is = |author: &str, project: &str, module: &str, name: &str| {
                    self.text(c.author) == author
                        && self.text(c.project) == project
                        && self.text(c.module) == module
                        && self.text(c.name) == name
                };
                let core = |module: &str, name: &str| is("elm", "core", module, name);
                let ok0 = is("elm", "json", "Json.Encode", "Value")
                    || core("String", "String")
                    || core("Basics", "Int")
                    || core("Basics", "Float")
                    || core("Basics", "Bool");
                let ok1 = core("List", "List") || core("Maybe", "Maybe") || core("Array", "Array");
                match args.as_slice() {
                    [] if ok0 => Ok(()),
                    [a] if ok1 => self.payload_ok(*a),
                    _ => Err("a port cannot carry this type"),
                }
            }
            TypeNode::Unit => Ok(()),
            TypeNode::Tuple(xs) => xs.iter().try_for_each(|&x| self.payload_ok(x)),
            TypeNode::Var { .. } => Err("a port cannot carry a type variable"),
            TypeNode::Fn(..) => Err("a port cannot carry a function"),
            TypeNode::Record(r) if r.ext.is_some() || self.written_extensible(t) => {
                Err("a port cannot carry an extensible record")
            }
            TypeNode::Record(r) => r.fields.iter().try_for_each(|&(_, x)| self.payload_ok(x)),
            TypeNode::Alias(_) | TypeNode::Error => Ok(()),
        }
    }
}
