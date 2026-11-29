//! The typing walk over expressions (Elm's `Type/Constrain/Expression.hs`, solved as it goes:
//! architecture D6). Calls are walked iteratively.

use super::*;

impl Infer<'_> {
    /// An expression's type. Calls are walked iteratively (architecture, "Spines"): an
    /// operator chain of n terms is n nested calls with no syntactic limit, so the calls in a
    /// call's function or argument position are taken from an explicit stack; every other
    /// form recurses, bounded by the CST's nesting limit. The order is Elm's `constrainCall`,
    /// argument by argument: the function's type, then each argument's, the function against
    /// `p -> r` and the argument against `p` (a failing argument poisons its own class, I6).
    pub(super) fn expr(&mut self, e: ExprId) -> u32 {
        /// A call being checked: the next child to walk (0 the function, k the k-th argument)
        /// and the function type so far.
        struct Frame {
            call: ExprId,
            next: usize,
            f: u32,
        }
        let hir = self.hir;
        let mut stack: Vec<Frame> = Vec::new();
        let mut cur = e;
        loop {
            // Descend to the first non-call child.
            let mut val = match hir.exprs[cur] {
                ExprKind::Call { func, .. } => {
                    stack.push(Frame { call: cur, next: 0, f: NONE });
                    cur = func;
                    continue;
                }
                _ => self.expr_here(cur),
            };
            // Ascend: hand `val` to the call waiting for it.
            loop {
                let Some(top) = stack.last_mut() else { return val };
                let ExprKind::Call { func, args } = hir.exprs[top.call] else {
                    unreachable!("only calls are stacked")
                };
                let argv = hir.extra(args);
                if top.next == 0 {
                    top.f = val;
                } else {
                    let a = ExprId(argv[top.next - 1]);
                    let (call, f) = (top.call, top.f);
                    let p = self.fresh(Content::Flex(None));
                    let r = self.fresh(Content::Flex(None));
                    let want = self.fresh(Content::Fn(p, r));
                    // A function that is not one at the function, an argument that does not
                    // fit at the argument (Elm's `constrainCall` and `CallArg` regions).
                    self.expect(f, want, hir.expr_span[func]);
                    self.expect(val, p, hir.expr_span[a]);
                    let top = stack.last_mut().expect("the call is still on the stack");
                    debug_assert_eq!(top.call, call);
                    top.f = r;
                }
                let top = stack.last_mut().expect("the call is still on the stack");
                top.next += 1;
                if top.next <= argv.len() {
                    cur = ExprId(argv[top.next - 1]);
                    break;
                }
                let Frame { call, f, .. } = stack.pop().expect("a call");
                self.expr_var[call] = f;
                val = f;
            }
        }
    }

    pub(super) fn expr_here(&mut self, e: ExprId) -> u32 {
        let at = self.hir.expr_span[e];
        let v = match self.hir.exprs[e] {
            ExprKind::Literal(Literal::Int) => self.fresh(Content::Flex(Some(Class::Number))),
            ExprKind::Literal(Literal::Float) => self.app(TyCon::FLOAT, &[]),
            ExprKind::Literal(Literal::String) => self.app(TyCon::STRING, &[]),
            ExprKind::Literal(Literal::Char) => self.app(TyCon::CHAR, &[]),
            ExprKind::Literal(Literal::Unit) => self.unit_node,
            ExprKind::Local(l) => match self.local_var[l] {
                NONE => self.fresh(Content::Error),
                _ if let Some(t) = self.own_type(Binder::Local(l)) => t,
                _ if self.local_poly[l] => self.use_local(e, l),
                v => v,
            },
            ExprKind::Global(g) if matches!(g.item.kind(), ItemKind::Ctor | ItemKind::Alias) => {
                self.ctor_use(e, g)
            }
            ExprKind::Global(g) if g.module != self.hir.module => self.import_value(e, g, at),
            ExprKind::Global(g) if g.item.index() as usize >= self.hir.defs.len() => {
                let k = g.item.index() as usize - self.hir.defs.len();
                match self.other_var.get(k) {
                    Some(&v) => {
                        let vars = self.gen_vars(self.other_gen[k]);
                        self.instance(e, v, &vars)
                    }
                    None => self.fresh(Content::Error),
                }
            }
            ExprKind::Global(g) => {
                debug_assert_eq!(g.item.kind(), ItemKind::Value);
                let def = DefIndex(g.item.index());
                let dv = self.def_var[def];
                if self.over_budget(at) {
                    self.fresh(Content::Error)
                } else if let Some(t) = self.own_type(Binder::Def(def)) {
                    t
                } else if self.def_done[def] {
                    let vars = self.gen_vars(self.def_gen[def]);
                    self.instance(e, dv, &vars)
                } else {
                    dv
                }
            }
            ExprKind::Lambda { params, body } => self.function_type(params, body),
            ExprKind::Call { .. } => unreachable!("calls are walked by `expr`"),
            // A kernel value is unconstrained (`Constrain/Expression.hs:49`, `CTrue`).
            ExprKind::Kernel(..) => self.fresh(Content::Flex(None)),
            ExprKind::Negate(x) => {
                let n = self.fresh(Content::Flex(Some(Class::Number)));
                let xv = self.expr(x);
                self.expect(xv, n, self.hir.expr_span[x]);
                n
            }
            ExprKind::List(r) => {
                let elem = self.fresh(Content::Flex(None));
                let hir = self.hir;
                for &x in hir.extra(r) {
                    let xv = self.expr(ExprId(x));
                    self.expect(xv, elem, hir.expr_span[ExprId(x)]);
                }
                self.app(TyCon::LIST, &[elem])
            }
            ExprKind::Tuple(r) => {
                let hir = self.hir;
                let xs: Vec<u32> = hir.extra(r).iter().map(|&x| self.expr(ExprId(x))).collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::Tuple(start, len))
            }
            ExprKind::If { branches, otherwise } => {
                // Conditions are `Bool`; the branches and the final `else` share one type.
                let result = self.fresh(Content::Flex(None));
                let hir = self.hir;
                for pair in hir.extra(branches).chunks(2) {
                    let (c, b) = (ExprId(pair[0]), ExprId(pair[1]));
                    let cv = self.expr(c);
                    let bool_ = self.app(TyCon::BOOL, &[]);
                    self.expect(cv, bool_, hir.expr_span[c]);
                    let bv = self.expr(b);
                    self.expect(bv, result, hir.expr_span[b]);
                }
                let ov = self.expr(otherwise);
                self.expect(ov, result, hir.expr_span[otherwise]);
                result
            }
            ExprKind::Case { scrutinee, branches } => {
                // Each branch's pattern matches the scrutinee; the branches share one type.
                let sv = self.expr(scrutinee);
                let result = self.fresh(Content::Flex(None));
                let hir = self.hir;
                for pair in hir.extra(branches).chunks(2) {
                    let (p, b) = (PatId(pair[0]), ExprId(pair[1]));
                    let pv = self.pattern(p);
                    self.expect(pv, sv, hir.pat_span[p]);
                    let bv = self.expr(b);
                    self.expect(bv, result, hir.expr_span[b]);
                }
                result
            }
            ExprKind::Let { defs, body } => {
                // Groups of mutually dependent definitions, in dependency order.
                let hir = self.hir;
                for group in hir.let_groups(defs) {
                    self.let_group(group);
                }
                self.expr(body)
            }
            // `{ f = e, … }`: a closed record of the fields' types.
            ExprKind::Record(r) => {
                let hir = self.hir;
                let fields: Vec<(Symbol, u32)> = hir
                    .extra(r)
                    .chunks(2)
                    .filter_map(|p| match p {
                        [f, x] => Some((Symbol::from_raw(*f), *x)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                // In name order, as Elm's `Map` of fields is constrained.
                let mut fields = fields;
                fields.sort_by_key(|&(f, _)| self.rank(f));
                let fields: Vec<(Symbol, u32)> =
                    fields.into_iter().map(|(f, x)| (f, self.expr(ExprId(x)))).collect();
                if fields.is_empty() {
                    self.empty_record
                } else {
                    self.record(fields, self.empty_record)
                }
            }
            // `e.f`: `e` is `{ f : a | r }`, and the access is `a` (`constrain`, `Access`).
            ExprKind::Access { record, field } => {
                let fv = self.fresh(Content::Flex(None));
                let ext = self.fresh(Content::Flex(None));
                let want = self.record(vec![(field, fv)], ext);
                let rv = self.expr(record);
                self.expect(rv, want, self.hir.expr_span[record]);
                fv
            }
            // `.f : { f : a | r } -> a`.
            ExprKind::Accessor(field) => {
                let fv = self.fresh(Content::Flex(None));
                let ext = self.fresh(Content::Flex(None));
                let r = self.record(vec![(field, fv)], ext);
                self.fresh(Content::Fn(r, fv))
            }
            // `{ r | f = e }` (`constrainUpdate`): `r` is `{ f : t | ext }` with each `t` the new
            // value's type, so an update keeps every field's type.
            ExprKind::Update { record, fields } => {
                let hir = self.hir;
                let mut pairs: Vec<(Symbol, ExprId)> = hir
                    .extra(fields)
                    .chunks(2)
                    .filter_map(|p| match p {
                        [f, x] => Some((Symbol::from_raw(*f), ExprId(*x))),
                        _ => None,
                    })
                    .collect();
                // In name order, as Elm's `Map` of updates is constrained.
                pairs.sort_by_key(|&(f, _)| self.rank(f));
                let ext = self.fresh(Content::Flex(None));
                let vars: Vec<u32> =
                    pairs.iter().map(|_| self.fresh(Content::Flex(None))).collect();
                let fields_type = self
                    .record(pairs.iter().map(|&(f, _)| f).zip(vars.iter().copied()).collect(), ext);
                let rec = self.fresh(Content::Flex(None));
                self.expect(rec, fields_type, at);
                let rv = self.expr(record);
                self.expect(rv, rec, hir.expr_span[record]);
                for (&(_, x), &v) in pairs.iter().zip(&vars) {
                    let xv = self.expr(x);
                    self.expect(xv, v, hir.expr_span[x]);
                }
                rec
            }
            ExprKind::Error => self.fresh(Content::Error),
        };
        self.expr_var[e] = v;
        v
    }

    /// A use of one of the module's union constructors: its arguments' types (from the
    /// union's declaration, over fresh copies of the union's parameters) folded into arrows
    /// around the union applied to those copies. The copies are the use's `inst` row, in the
    /// union's parameter order. An imported constructor comes from its module's interface.
    pub(super) fn ctor_use(&mut self, e: ExprId, g: nuni_ir::GlobalRef) -> u32 {
        let Some((params, arg_types, mut t)) = self.ctor_parts(g) else {
            return self.fresh(Content::Error);
        };
        for &a in arg_types.iter().rev() {
            t = self.fresh(Content::Fn(a, t));
        }
        if !params.is_empty() {
            self.inst.push((e, params));
        }
        t
    }

    /// A record alias's constructor (`Point 1 2`): over fresh copies of the alias's parameters,
    /// its fields' types in declaration order, and the record.
    pub(super) fn alias_ctor_parts(&mut self, k: u32) -> Option<(Vec<u32>, Vec<u32>, u32)> {
        let hir = self.hir;
        let decl = hir.aliases.get(k as usize)?;
        let order = decl.record_fields.as_ref()?;
        let params = self.class_params(&decl.params);
        let mut names: HashMap<Symbol, u32> =
            decl.params.iter().copied().zip(params.iter().copied()).collect();
        let record = self.annotation_type(decl.body, &mut names);
        let (start, len, _) = self.flatten(record, 0).ok()?;
        let mut args = Vec::with_capacity(order.len());
        for &f in order {
            let rk = self.rank(f);
            let range = self.fields(start, len);
            let j = range.binary_search_by_key(&rk, |&(g, _)| self.rank(g)).ok()?;
            args.push(range[j].1);
        }
        Some((params, args, record))
    }

    /// A constructor at a fresh instance: the copies of its union's parameters (classed by
    /// name, `nameToFlex`), its argument types over them, and the union applied to them; an
    /// imported constructor's from its interface, a record alias's from its fields.
    pub(super) fn ctor_parts(
        &mut self,
        g: nuni_ir::GlobalRef,
    ) -> Option<(Vec<u32>, Vec<u32>, u32)> {
        if g.module != self.hir.module {
            return self.import_ctor_parts(g);
        }
        if g.item.kind() == ItemKind::Alias {
            return self.alias_ctor_parts(g.item.index());
        }
        if g.item.kind() != ItemKind::Ctor {
            return None;
        }
        let (u, k) = self.ctor_of[g.item.index() as usize];
        let (u, k) = (u as usize, k as usize);
        let hir = self.hir;
        let union = &hir.unions[u];
        let params = self.class_params(&union.params);
        let mut names: HashMap<Symbol, u32> =
            union.params.iter().copied().zip(params.iter().copied()).collect();
        let args: Vec<AnnId> = hir.extra(union.ctors[k].args).iter().map(|&a| AnnId(a)).collect();
        let arg_types: Vec<u32> =
            args.iter().map(|&a| self.annotation_type(a, &mut names)).collect();
        let con = (self.tycon)(
            hir,
            nuni_ir::GlobalRef {
                module: g.module,
                item: nuni_ir::ItemRef::new(ItemKind::Union, u as u32),
            },
        );
        let result = self.app(con, &params);
        Some((params, arg_types, result))
    }

    /// The type of `\params -> body`: the parameters' types, then the body's, folded into
    /// arrows from the right.
    pub(super) fn function_type(&mut self, params: nuni_ir::Range, body: ExprId) -> u32 {
        let ps: Vec<PatId> = self.hir.extra(params).iter().map(|&p| PatId(p)).collect();
        let pvs: Vec<u32> = ps.iter().map(|&p| self.pattern(p)).collect();
        let mut t = self.expr(body);
        for &pv in pvs.iter().rev() {
            t = self.fresh(Content::Fn(pv, t));
        }
        t
    }

    pub(super) fn def_body(&mut self, d: DefIndex) -> u32 {
        let def = self.hir.defs[d];
        self.function_type(def.params, def.body)
    }

    /// Checks `\params -> body` against `want`, an annotation's type (Elm's `constrainDef` of
    /// a `TypedDef`): each parameter's pattern against its argument type, at the pattern, then
    /// the body against the result type ([`Infer::check`]).
    pub(super) fn check_function(&mut self, params: nuni_ir::Range, body: ExprId, want: u32) {
        let hir = self.hir;
        let ps = hir.extra(params);
        let mut rest = want;
        for (i, &p) in ps.iter().enumerate() {
            let p = PatId(p);
            let pv = self.pattern(p);
            let r = self.find(rest);
            let Content::Fn(arg, result) = self.content_of(r) else {
                // More parameters than the annotation has arguments (a Names error), or an
                // erroneous annotation: the rest is inferred and matched as a whole.
                let more: Vec<u32> = ps[i + 1..].iter().map(|&q| self.pattern(PatId(q))).collect();
                let mut t = self.expr(body);
                for &v in more.iter().rev() {
                    t = self.fresh(Content::Fn(v, t));
                }
                let t = self.fresh(Content::Fn(pv, t));
                self.expect(t, rest, hir.expr_span[body]);
                return;
            };
            self.expect(pv, arg, hir.pat_span[p]);
            rest = result;
        }
        self.check(body, rest);
    }

    /// Checks `e` against `want`, a type an annotation gives it: the branches of an `if` or a
    /// `case`, and a `let`'s body, are each checked against it (Elm's `TypedIfBranch`,
    /// `TypedCaseBranch`); any other expression's type is matched with it at the expression.
    pub(super) fn check(&mut self, e: ExprId, want: u32) {
        let hir = self.hir;
        match hir.exprs[e] {
            ExprKind::If { branches, otherwise } => {
                for pair in hir.extra(branches).chunks(2) {
                    let (c, b) = (ExprId(pair[0]), ExprId(pair[1]));
                    let cv = self.expr(c);
                    let bool_ = self.app(TyCon::BOOL, &[]);
                    self.expect(cv, bool_, hir.expr_span[c]);
                    self.check(b, want);
                }
                self.check(otherwise, want);
            }
            ExprKind::Case { scrutinee, branches } => {
                let sv = self.expr(scrutinee);
                for pair in hir.extra(branches).chunks(2) {
                    let (p, b) = (PatId(pair[0]), ExprId(pair[1]));
                    let pv = self.pattern(p);
                    self.expect(pv, sv, hir.pat_span[p]);
                    self.check(b, want);
                }
            }
            ExprKind::Let { defs, body } => {
                for group in hir.let_groups(defs) {
                    self.let_group(group);
                }
                self.check(body, want);
            }
            _ => {
                let t = self.expr(e);
                self.expect(t, want, hir.expr_span[e]);
                return;
            }
        }
        self.expr_var[e] = want;
    }
}
