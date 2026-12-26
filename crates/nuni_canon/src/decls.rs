//! Declarations: union types, aliases and their types (`Environment/Local.hs`, `Type.hs`),
//! `infix` declarations, ports and effect managers (`Effects.hs`), and the module's
//! `exposing` list (`Module.hs` `canonicalizeExports`).

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{ByteRange, Symbol, codes, graph};
use nuni_ir::{
    AliasDecl, AnnId, AnnKind, Assoc, BinopDecl, CtorDecl, GlobalRef, ItemKind, ItemRef, TyCon,
    TypeId, TypeNode, TypeTable, TypeView, UnionDecl, Visibility,
};
use nuni_syntax::NodeId;
use nuni_syntax::ast::{self, Type};

use super::messages::{self, PortProblem, Subject, TypeDecl};

use super::Lower;
use super::env::Exposed;

impl Lower<'_> {
    /// Registers the module's types: a name used twice is a clash (`addTypes`).
    pub(super) fn declare_types(
        &mut self,
        unions: &[ast::CustomType<'_>],
        aliases: &[ast::TypeAlias<'_>],
    ) {
        let mut heads = Vec::new();
        for u in unions {
            let mut vars = Vec::new();
            u.vars_into(&mut vars);
            heads.push((u.syntax().id(), u.name(), vars, true));
        }
        for a in aliases {
            let mut vars = Vec::new();
            a.vars_into(&mut vars);
            heads.push((a.syntax().id(), a.name(), vars, false));
        }
        for (d, name_tok, vars, is_union) in heads {
            let (name, params, name_span) = match name_tok {
                Some(k) => (
                    self.sym_of(k).map_or(super::NO_NAME, |s| s.1),
                    vars.iter().filter_map(|&p| self.sym_of(p).map(|s| s.1)).collect(),
                    self.token_bytes(k),
                ),
                None => (super::NO_NAME, Vec::new(), self.c.tree.extent(d)),
            };
            let item = if is_union {
                let i = self.hir.unions.len() as u32;
                self.hir.unions.push(UnionDecl {
                    name,
                    name_span,
                    params,
                    ctors: Vec::new(),
                    visibility: Visibility::Private,
                    deriving: Vec::new(),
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
            if self.declare(|l| &mut l.top_types, item, name, name_span) {
                let msg = messages::duplicate_type(self.text(name));
                self.names(codes::DUPLICATE_TYPE, name_span, msg);
            }
        }
    }

    /// Makes the type variables other than `params`, which are reported, in the annotations from
    /// the `first` on fit everything.
    fn forget_undeclared(&mut self, first: usize, params: &[Symbol]) {
        for i in first..self.hir.anns.len() {
            let ann = &mut self.hir.anns[AnnId(i as u32)];
            if matches!(*ann, AnnKind::Var(v) if !params.contains(&v)) {
                *ann = AnnKind::Error;
            }
        }
    }

    /// Checks and canonicalizes the module's types: parameters, recursive aliases, alias
    /// bodies and constructor arguments, and registers the constructors (`addCtors`).
    pub(super) fn define_types(
        &mut self,
        unions: &[ast::CustomType<'_>],
        aliases: &[ast::TypeAlias<'_>],
    ) {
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
        // Each alias body's heads and variables, from one walk.
        let (mut edges, mut alias_vars) = (Vec::new(), Vec::new());
        for a in aliases {
            let (mut heads, mut vars) = (Vec::new(), Vec::new());
            if let Some(body) = a.tipe() {
                self.type_names(body, &mut heads, &mut vars);
            }
            let edge = heads.iter().filter_map(|h| alias_index.get(h).map(|&i| i as u32));
            edges.push(edge.collect::<Vec<u32>>());
            alias_vars.push(vars);
        }
        let mut recursive = vec![false; aliases.len()];
        let sccs = graph::sccs(&edges);
        for scc in sccs.cycles() {
            let a = &self.hir.aliases[scc[0] as usize];
            let msg = messages::recursive_alias(self.text(a.name));
            let at = a.name_span;
            self.names(codes::RECURSIVE_ALIAS, at, msg);
            for &i in scc {
                recursive[i as usize] = true;
            }
        }

        let mut ctor_index = 0u32;
        let (mut variants, mut arg_nodes) = (Vec::new(), Vec::new());
        for (u, &d) in unions.iter().enumerate() {
            let params = self.hir.unions[u].params.clone();
            let name = self.hir.unions[u].name;
            self.check_params(&params, d.syntax().id(), TypeDecl::Union);
            let mut vars = Vec::new();
            d.variants_into(&mut variants);
            let mut ctors = Vec::new();
            let first = self.hir.anns.len();
            for v in variants.iter().filter_map(|&v| ast::Variant::cast(t, v)) {
                let Some(k) = v.name() else { continue };
                let Some((_, cname)) = self.sym_of(k) else { continue };
                let name_span = self.token_bytes(k);
                v.args_into(&mut arg_nodes);
                for &a in &arg_nodes {
                    self.type_vars(a, &mut vars);
                }
                let args: Vec<AnnId> = arg_nodes.iter().map(|&a| self.ty(a)).collect();
                let args = self.hir.push_extra(args.into_iter().map(|a| a.0));
                self.own_ctor_arity.push(arg_nodes.len() as u32);
                ctors.push(CtorDecl { name: cname, name_span, args });
                self.add_ctor(cname, name_span, ItemRef::new(ItemKind::Ctor, ctor_index));
                ctor_index += 1;
            }
            // A union may not use a variable it does not declare (`checkUnionFreeVars`).
            for (v, at) in vars {
                if !params.contains(&v) {
                    let msg = messages::union_unbound_var(self.text(name), self.text(v));
                    self.names(codes::UNBOUND_TYPE_VARIABLE, at, msg);
                }
            }
            self.hir.unions[u].ctors = ctors;
            self.forget_undeclared(first, &params);
        }

        for (i, &d) in aliases.iter().enumerate() {
            let params = self.hir.aliases[i].params.clone();
            let name = self.hir.aliases[i].name;
            self.check_params(&params, d.syntax().id(), TypeDecl::Alias);
            let Some(body) = d.tipe() else { continue };
            // An alias's variables are exactly its parameters (`checkAliasFreeVars`): the
            // unused parameters in order, the undeclared variables in walk order, once each.
            let used: HashSet<Symbol> = alias_vars[i].iter().map(|&(v, _)| v).collect();
            let unused: Vec<&str> =
                params.iter().filter(|p| !used.contains(p)).map(|&p| self.text(p)).collect();
            let mut seen = HashSet::default();
            let unbound: Vec<&str> = alias_vars[i]
                .iter()
                .map(|&(v, _)| v)
                .filter(|v| !params.contains(v) && seen.insert(*v))
                .map(|v| self.text(v))
                .collect();
            if !unused.is_empty() || !unbound.is_empty() {
                let msg = messages::alias_type_variables(self.text(name), &unused, &unbound);
                self.names(codes::ALIAS_TYPE_VARIABLES, self.hir.aliases[i].name_span, msg);
            }
            if recursive[i] {
                continue;
            }
            let first = self.hir.anns.len();
            let ann = self.ty(body);
            self.hir.aliases[i].body = ann;
            self.forget_undeclared(first, &params);
            // A record alias (not extensible) has a constructor, its fields in declaration
            // order (`Local.hs` `canonicalizeAlias`).
            if let Some(record) = ast::TRecord::cast(t, self.unparen(body))
                && record.extends().is_none()
            {
                let fields = self.record_field_names(record);
                self.hir.aliases[i].record_fields = Some(fields);
                let at = self.hir.aliases[i].name_span;
                self.add_ctor(name, at, ItemRef::new(ItemKind::Alias, i as u32));
            }
        }
    }

    fn add_ctor(&mut self, name: Symbol, at: ByteRange, item: ItemRef) {
        if self.declare(|l| &mut l.top_ctors, item, name, at) {
            let msg = messages::duplicate_ctor(self.text(name), item.kind() == ItemKind::Alias);
            self.names(codes::DUPLICATE_CTOR, at, msg);
        }
    }

    /// A declaration's parameters must be distinct (`DuplicateUnionArg`, `DuplicateAliasArg`).
    fn check_params(&mut self, params: &[Symbol], d: NodeId, decl: TypeDecl) {
        let mut seen = HashSet::default();
        for &p in params {
            if !seen.insert(p) {
                let at = self.c.tree.extent(d);
                let msg = messages::duplicate_type_param(decl, self.text(p));
                self.names(codes::DUPLICATE_TYPE_PARAM, at, msg);
            }
        }
    }

    /// A type without its parentheses.
    fn unparen(&self, mut id: NodeId) -> NodeId {
        while let Some(inner) = ast::TParen::cast(self.c.tree, id).and_then(|p| p.inner()) {
            id = inner;
        }
        id
    }

    fn record_field_names(&self, r: ast::TRecord<'_>) -> Vec<Symbol> {
        let mut fields = Vec::new();
        r.fields_into(&mut fields);
        let name = |f| ast::TField::cast(self.c.tree, f)?.name();
        fields
            .into_iter()
            .filter_map(|f| name(f).and_then(|k| self.sym_of(k)).map(|s| s.1))
            .collect()
    }

    /// Fills `out` (cleared first) with the types directly inside type `id`, in source order: a
    /// constructor's arguments, a function's parts, a record's field types.
    fn inner_types(&self, id: NodeId, out: &mut Vec<NodeId>) {
        let t = self.c.tree;
        out.clear();
        match Type::of(t, id) {
            Type::Con(c) => c.args_into(out),
            Type::App(a) => a.args_into(out),
            Type::Arrow(a) => a.parts_into(out),
            Type::Tuple(p) => p.parts_into(out),
            Type::Paren(p) => out.extend(p.inner()),
            Type::Record(r) => {
                r.fields_into(out);
                let fields = std::mem::take(out);
                out.extend(fields.into_iter().filter_map(|f| ast::TField::cast(t, f)?.tipe()));
            }
            Type::Var(_) | Type::Unit(_) | Type::Hole(_) => {}
        }
    }

    /// Visits type `id` and every type inside it, from a stack: the last part first.
    fn each_type(&self, id: NodeId, mut visit: impl FnMut(Type<'_>)) {
        let (mut stack, mut inner) = (vec![id], Vec::new());
        while let Some(n) = stack.pop() {
            visit(Type::of(self.c.tree, n));
            self.inner_types(n, &mut inner);
            stack.append(&mut inner);
        }
    }

    /// The unqualified type names a type mentions (`getEdges`), into `heads`, and every type
    /// variable with its span (`TVar`s and record extensions), into `vars`: one walk.
    fn type_names(&self, id: NodeId, heads: &mut Vec<Symbol>, vars: &mut Vec<(Symbol, ByteRange)>) {
        self.each_type(id, |ty| {
            let var = match ty {
                Type::Con(c) => {
                    if let Some(k) = c.name()
                        && let Some((None, name)) = self.sym_of(k)
                    {
                        heads.push(name);
                    }
                    return;
                }
                Type::Var(v) => v.name(),
                Type::App(a) => a.head(),
                Type::Record(r) => r.extends(),
                _ => None,
            };
            if let Some(k) = var
                && let Some((_, v)) = self.sym_of(k)
            {
                vars.push((v, self.token_bytes(k)));
            }
        });
    }

    /// Every type variable a type mentions, with its span ([`Lower::type_names`]).
    pub(super) fn type_vars(&self, id: NodeId, out: &mut Vec<(Symbol, ByteRange)>) {
        self.type_names(id, &mut Vec::new(), out);
    }

    /// A type's head: the module's own type, else an imported one (`Env.findType`,
    /// `findTypeQual`), with its arity.
    pub(super) fn type_head(&mut self, tok: u32, at: ByteRange) -> Option<(GlobalRef, usize)> {
        let (qual, name) = self.sym_of(tok)?;
        let found = self.find_named(
            |l| &l.top_types,
            super::env::Ns::Types,
            Subject::Type,
            qual,
            name,
            at,
        )?;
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
        nuni_ir::builder::tycon(
            &self.hir,
            &self.foreign.interfaces,
            self.c.module,
            self.c.canonical,
            g,
        )
    }

    /// A type annotation (`Type.canonicalize`).
    pub(super) fn ty(&mut self, id: NodeId) -> AnnId {
        self.ty_at(id, false)
    }

    /// A type annotation as another type's argument, where a union or a primitive type may
    /// have fewer arguments than it takes (`T List`; kinds decide what fits).
    fn ty_arg(&mut self, id: NodeId) -> AnnId {
        self.ty_at(id, true)
    }

    /// A type annotation, `argument` if it is another type's argument.
    fn ty_at(&mut self, id: NodeId, argument: bool) -> AnnId {
        let t = self.c.tree;
        let at = t.extent(id);
        let kind = match Type::of(t, id) {
            Type::Var(v) => match v.name().and_then(|k| self.sym_of(k)) {
                Some((_, v)) => AnnKind::Var(v),
                None => AnnKind::Error,
            },
            Type::Unit(_) => AnnKind::Unit,
            Type::Con(c) => {
                let Some(tok) = c.name() else {
                    return self.push_ann(AnnKind::Error, at);
                };
                let args = self.lowered(|v| c.args_into(v), Self::ty_arg);
                match self.type_head(tok, self.token_bytes(tok)) {
                    Some((g, arity))
                        if arity == args.len()
                            || (argument
                                && args.len() < arity
                                && g.item.kind() != ItemKind::Alias) =>
                    {
                        let head = self.hir.heads.len() as u32;
                        self.hir.heads.push(g);
                        let args = self.hir.push_extra(args.into_iter().map(|a| a.0));
                        AnnKind::App { head, args }
                    }
                    Some((g, arity)) => {
                        let name = self.tycon_of(g).name;
                        let msg = messages::type_arity(self.text(name), arity, args.len());
                        self.names(codes::TYPE_ARITY, at, msg);
                        AnnKind::Error
                    }
                    None => AnnKind::Error,
                }
            }
            Type::Arrow(a) => {
                // A flat chain `a -> b -> c` is right-associative: `a -> (b -> c)`.
                let mut parts = self.lowered(|v| a.parts_into(v), Self::ty);
                let mut result = parts.pop().unwrap_or_else(|| self.push_ann(AnnKind::Error, at));
                while let Some(arg) = parts.pop() {
                    let span = self.hir.ann_span[arg].to(at);
                    result = self.push_ann(AnnKind::Arrow(arg, result), span);
                }
                return result;
            }
            Type::Paren(p) => match p.inner() {
                Some(inner) => return self.ty_at(inner, argument),
                None => AnnKind::Error,
            },
            Type::Tuple(tuple) => {
                let parts = self.lowered(|v| tuple.parts_into(v), Self::ty);
                if parts.len() > 3 {
                    self.names(codes::TUPLE_TOO_LARGE, at, messages::TUPLE_TYPE_TOO_LARGE);
                    AnnKind::Error
                } else {
                    AnnKind::Tuple(self.hir.push_extra(parts.into_iter().map(|a| a.0)))
                }
            }
            Type::Record(r) => {
                let ext =
                    r.extends().and_then(|k| self.sym_of(k)).map_or(u32::MAX, |s| s.1.as_u32());
                let mut seen = HashSet::default();
                let mut pairs = Vec::new();
                let mut fields = Vec::new();
                r.fields_into(&mut fields);
                for f in fields.into_iter().filter_map(|f| ast::TField::cast(t, f)) {
                    let Some(k) = f.name() else { continue };
                    let Some((_, name)) = self.sym_of(k) else { continue };
                    let fty = match f.tipe() {
                        Some(c) => self.ty(c),
                        None => self.push_ann(AnnKind::Error, at),
                    };
                    if !seen.insert(name) {
                        let msg = messages::duplicate_record_type_field(self.text(name));
                        self.names(codes::DUPLICATE_FIELD, self.token_bytes(k), msg);
                        continue;
                    }
                    pairs.push(name.as_u32());
                    pairs.push(fty.0);
                }
                AnnKind::Record { fields: self.hir.push_extra(pairs), ext }
            }
            Type::App(app) => {
                let var = app.head().and_then(|k| self.sym_of(k));
                let args = self.lowered(|v| app.args_into(v), Self::ty_arg);
                match var {
                    Some((_, var)) => AnnKind::VarApp {
                        var,
                        args: self.hir.push_extra(args.into_iter().map(|a| a.0)),
                    },
                    None => AnnKind::Error,
                }
            }
            Type::Hole(_) => AnnKind::Error,
        };
        self.push_ann(kind, at)
    }

    /// `infix left 6 (+) = add` (kernel packages only; `Module.hs` `canonicalizeBinop`).
    pub(super) fn infixes(&mut self, infixes: &[ast::InfixDecl<'_>]) {
        let mut ops = Vec::new();
        for &d in infixes {
            d.ops_into(&mut ops);
            let (Some(assoc_tok), Some(prec_tok), Some(&op_tok), Some(func_tok)) =
                (d.associativity(), d.precedence(), ops.first(), d.function())
            else {
                continue;
            };
            let (Some((_, op)), Some((_, func)), Some((_, assoc))) =
                (self.sym_of(op_tok), self.sym_of(func_tok), self.sym_of(assoc_tok))
            else {
                continue;
            };
            let prec = std::str::from_utf8(&self.c.source[self.token_bytes(prec_tok).as_usize()])
                .ok()
                .and_then(|p| p.parse::<u8>().ok())
                .unwrap_or(0);
            let assoc = match self.text(assoc) {
                "left" => Assoc::Left,
                "right" => Assoc::Right,
                _ => Assoc::Non,
            };
            let name_span = self.token_bytes(op_tok);
            let decl = BinopDecl { name: op, name_span, func, assoc, prec, exposed: false };
            self.hir.binops.push(decl);
        }
    }

    /// Ports: their types, which must be `payload -> Cmd msg` or `(payload -> msg) -> Sub msg`
    /// with a payload JSON can carry (`Effects.hs` `canonicalizePort`, `checkPayload`).
    pub(super) fn ports(&mut self, ports: &[ast::PortDecl<'_>]) {
        // `declare_values` gave each named port its value, in order, first.
        let named: Vec<_> = ports.iter().filter(|&&p| self.port_name(p).is_some()).collect();
        for (k, &&p) in named.iter().enumerate() {
            let Some(other) = self.hir.other_values.get(k) else { break };
            if other.kind != nuni_ir::OtherValueKind::Port {
                break;
            }
            let node = p.syntax().id();
            if self.c.tree.node(node).errored() {
                let at = self.c.tree.extent(node);
                self.hir.other_values[k].annotation = Some(self.push_ann(AnnKind::Error, at));
                continue;
            }
            let Some(ty) = p.tipe() else { continue };
            let errors_before = self.diags.len();
            let ann = self.ty(ty);
            self.hir.other_values[k].annotation = Some(ann);
            if self.diags.len() > errors_before {
                continue; // already rejected
            }
            let at = self.hir.other_values[k].name_span;
            let mut b = self.builder();
            let ty = b.ann(ann);
            // A type cut at the depth is reported as such, not judged as a port's.
            if b.cut().is_some() {
                self.depth_limit(ann);
                continue;
            }
            if let Err(why) = self.check_port(b.table(), ty) {
                let name = self.hir.other_values[k].name;
                let msg = messages::bad_port(self.text(name), why);
                self.names(codes::BAD_PORT, at, msg);
            }
        }
    }

    /// Whether `ty`, a port's type in `tt`, is one a port may have.
    fn check_port(&self, tt: &TypeTable, ty: TypeId) -> Result<(), PortProblem> {
        let carried = |t| {
            nuni_ir::elm_compat::payload_ok(tt, self.c.interner, t).map_err(PortProblem::Payload)
        };
        // `Type.delambda (Type.deepDealias t)`, from the right.
        let mut parts = Vec::new();
        let mut cur = tt.unalias(ty);
        while let TypeView::Fn(a, r) = tt.view(cur) {
            parts.push(a);
            cur = tt.unalias(r);
        }
        let result = tt.view(cur).to_node();
        match result {
            TypeNode::App(c, args) if args.len() == 1 && c == TyCon::CMD => {
                let msg = tt.unalias(args[0]);
                match parts.as_slice() {
                    [] => Err(PortProblem::NoPayload),
                    [payload] => {
                        if !matches!(tt.view(msg), TypeView::Var { .. }) {
                            return Err(PortProblem::OutgoingCommand);
                        }
                        carried(*payload)
                    }
                    _ => Err(PortProblem::OutgoingArity),
                }
            }
            TypeNode::App(c, args) if args.len() == 1 && c == TyCon::SUB => {
                let msg2 = tt.unalias(args[0]);
                match parts.as_slice() {
                    [f] => {
                        let f = tt.unalias(*f);
                        match tt.view(f).to_node() {
                            TypeNode::Fn(incoming, m1) => {
                                let m1 = tt.unalias(m1);
                                match (tt.view(m1), tt.view(msg2)) {
                                    (
                                        TypeView::Var { name: n1, .. },
                                        TypeView::Var { name: n2, .. },
                                    ) if n1 == n2 => carried(incoming),
                                    _ => Err(PortProblem::Incoming),
                                }
                            }
                            _ => Err(PortProblem::Incoming),
                        }
                    }
                    _ => Err(PortProblem::Incoming),
                }
            }
            _ => Err(PortProblem::NotCmdOrSub),
        }
    }

    /// An effect manager's checks: its `command`/`subscription` types are unions of the
    /// module, and it defines `init`, `onEffects`, `onSelfMsg` and `cmdMap`/`subMap`
    /// (`Effects.hs` `verifyManager`, `verifyEffectType`).
    pub(super) fn effects(&mut self, fields: Vec<super::EffectField>) {
        if fields.is_empty() {
            return;
        }
        let mut needed = vec!["init", "onEffects", "onSelfMsg"];
        for f in &fields {
            let Some((_, effect)) = f.effect else { continue };
            let command = effect == super::Effect::Command;
            needed.push(if command { "cmdMap" } else { "subMap" });
            let ty = f.ty;
            let Some((_, tname)) = self.sym_of(ty) else { continue };
            let union = self.top_types.get(&tname).filter(|i| i.kind() == ItemKind::Union);
            if let Some(u) = union {
                let slot =
                    if command { &mut self.hir.effect_cmd } else { &mut self.hir.effect_sub };
                *slot = Some(u.index());
            } else {
                let msg = messages::effect_type_not_union(self.text(tname));
                self.names(codes::EFFECT_PROBLEM, self.token_bytes(ty), msg);
            }
        }
        let at = self.token_bytes(fields[0].key);
        for f in needed {
            let defined = self
                .c
                .interner
                .get(f)
                .and_then(|s| self.top.get(&s))
                .is_some_and(|i| (i.index() as usize) < self.hir.defs.len());
            if !defined {
                let msg = messages::effect_missing(f);
                self.names(codes::EFFECT_PROBLEM, at, msg);
            }
        }
    }

    /// The module's `exposing` list (`Module.hs` `canonicalizeExports`); no header means
    /// `exposing (..)`.
    pub(super) fn exports(&mut self, header: Option<ast::ModuleHeader<'_>>) {
        let exposing = header.and_then(|h| h.exposing());
        let (all, entries) = match exposing {
            None if header.is_none() => (true, Vec::new()),
            None => return,
            Some(e) => self.exposing_entries(e),
        };
        if all {
            for d in self.hir.defs.iter_mut().filter(|d| d.owner == nuni_ir::Owner::Module) {
                d.exposed = true;
            }
            for o in self.hir.other_values.iter_mut() {
                o.exposed = true;
            }
            for c in self.hir.classes.iter_mut() {
                c.visibility = Visibility::Open;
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
                let msg = messages::exposed_twice(self.text(name));
                self.names(codes::EXPORT_DUPLICATE, at, msg);
                continue;
            }
            let ok = match e {
                Exposed::Lower(n) => match self.top.get(&n) {
                    Some(&i) if i.kind() == ItemKind::Method && self.poisoned.contains(&i) => true,
                    Some(&i) if i.kind() == ItemKind::Method => {
                        let class = self.hir.classes[self.hir.method_class(i)].name;
                        let msg = messages::method_by_name(self.text(class), false);
                        self.names(codes::METHOD_BY_NAME, at, msg);
                        continue;
                    }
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
                    Some(i) if self.poisoned.contains(&i) => true,
                    Some(_) => {
                        let msg = messages::export_open_alias(self.text(n));
                        self.names(codes::EXPORT_OPEN_ALIAS, at, msg);
                        continue;
                    }
                    None => match self.top_classes.get(&n) {
                        Some(&i) => {
                            self.hir.classes[i.index() as usize].visibility =
                                if open { Visibility::Open } else { Visibility::Closed };
                            true
                        }
                        None => false,
                    },
                },
            };
            if !ok && !self.nameless_flagged {
                let msg = messages::export_not_found(self.text(name));
                self.names(codes::EXPORT_NOT_FOUND, at, msg);
            }
        }
    }
}
