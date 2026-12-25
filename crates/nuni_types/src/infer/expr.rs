//! The typing walk over expressions: Elm's constraint generation
//! (`compiler/src/Type/Constrain/Expression.hs:40`, `constrain`), each constraint solved where
//! Elm would emit it (architecture D6), in Elm's order, so a failure is reported where Elm
//! reports it. A type an annotation gives is pushed into `if`, `case` and `let` bodies
//! (`check`), as Elm's expected types are. Calls are walked iteratively (`expr`).

use super::*;

impl Infer<'_> {
    /// An expression's type. Calls are walked iteratively (architecture, "Spines"): an
    /// operator chain of n terms is n nested calls with no syntactic limit, so the calls in a
    /// call's function or argument position are taken from an explicit stack; every other
    /// form recurses, bounded by the CST's nesting limit. The order is Elm's `constrainCall`
    /// (`:184`), argument by argument: the function's type, then each argument's, the function
    /// against `p -> r` and the argument against `p` (a failing argument poisons its own
    /// class, I6).
    pub(super) fn expr(&mut self, e: ExprId) -> Var {
        /// A call being checked: the next child to walk (0 the function, k the k-th argument)
        /// and the function type so far.
        struct Frame {
            call: ExprId,
            next: usize,
            f: Var,
        }
        let hir = self.hir;
        let mut stack: Vec<Frame> = Vec::new();
        let mut cur = e;
        loop {
            // Descend to the first non-call child.
            let mut val = match hir.exprs[cur] {
                ExprKind::Call { .. } if self.do_line(cur) => {
                    let result = self.flex();
                    self.do_block(cur, result, false);
                    result
                }
                ExprKind::Call { func, .. } => {
                    stack.push(Frame { call: cur, next: 0, f: Var::NONE });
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
                if top.next == 0 {
                    top.f = val;
                } else {
                    let a = hir.at(args, top.next - 1);
                    let (call, f) = (top.call, top.f);
                    let p = self.flex();
                    let r = self.flex();
                    let want = self.fresh(Content::Fn(p, r));
                    // A function that is not one at the function, an argument that does not
                    // fit at the argument (Elm's `constrainCall` and `CallArg` regions).
                    let index = top.next - 1;
                    self.expect(f, want, hir.expr_span[func], Place::Callee { call, index });
                    self.expect(val, p, hir.expr_span[a], Place::Argument { call, index });
                    let top = stack.last_mut().expect("the call is still on the stack");
                    debug_assert_eq!(top.call, call);
                    top.f = r;
                }
                let top = stack.last_mut().expect("the call is still on the stack");
                top.next += 1;
                if top.next <= args.len as usize {
                    cur = hir.at(args, top.next - 1);
                    break;
                }
                let Frame { call, f, .. } = stack.pop().expect("a call");
                self.expr_var[call] = f;
                val = f;
            }
        }
    }

    /// Whether a line of a `do` became `e`.
    fn do_line(&self, e: ExprId) -> bool {
        self.hir.do_lines.binary_search_by_key(&e, |l| l.0).is_ok()
    }

    /// Checks a `do` block, from its line `e` on, against `want`: each line's step is of the
    /// block's type, then what it finds is what the lines below have names for. As the calls of
    /// `andThen` they are, the last line would come first, before the types of its names are
    /// known, and a step of another type would be an argument of a function not in the program.
    /// `annotated` is whether `want` is an annotation's type ([`Infer::check`]).
    fn do_block(&mut self, e: ExprId, mut want: Var, mut annotated: bool) {
        let hir = self.hir;
        let mut line = e;
        loop {
            self.expr_var[line] = want;
            match hir.exprs[line] {
                ExprKind::Let { defs, body } if self.do_line(line) => {
                    for group in hir.let_groups(defs) {
                        self.let_group(group);
                    }
                    line = body;
                }
                ExprKind::Call { func, args } if self.do_line(line) => {
                    let (next, step) = (hir.at(args, 0), hir.at(args, 1));
                    let ExprKind::Lambda { params, body } = hir.exprs[next] else {
                        unreachable!("a line's names and the lines below are a function")
                    };
                    let pat = hir.at(params, 0);
                    let at = hir.expr_span[step];
                    // `(a -> m b) -> m a -> m b`.
                    let (found, below, whole, gives) = (self.flex(), self.flex(), self.flex(), self.flex());
                    let names = self.fresh(Content::Fn(found, below));
                    let rest = self.fresh(Content::Fn(whole, gives));
                    let shape = self.fresh(Content::Fn(names, rest));
                    let and_then = self.expr_here(func);
                    self.expect(and_then, shape, at, Place::Other);
                    let errors = self.diags.len();
                    self.expect(gives, want, hir.expr_span[line], Place::Block);
                    if self.diags.len() > errors {
                        // No line can be right: the lines below are checked on their own.
                        (want, annotated) = (gives, false);
                    }

                    let sv = self.expr(step);
                    self.expect(sv, whole, at, Place::Step);
                    let pv = self.pattern(pat);
                    let alone = hir.pats[pat] == PatKind::Unit && hir.pat_span[pat] == at;
                    let place = if alone { Place::Alone } else { Place::Found };
                    self.expect(pv, found, hir.pat_span[pat], place);
                    self.expr_var[next] = names;
                    line = body;
                }
                _ if !annotated => {
                    let v = self.expr(line);
                    self.expect(v, want, hir.expr_span[line], Place::LastStep);
                    return;
                }
                _ => return self.check(line, want),
            }
        }
    }

    /// The type of `e`, which is not a call, recorded as `e`'s.
    pub(super) fn expr_here(&mut self, e: ExprId) -> Var {
        let at = self.hir.expr_span[e];
        let v = match self.hir.exprs[e] {
            ExprKind::Literal(Literal::Int(_)) => self.number(at),
            ExprKind::Literal(Literal::Float(_)) => self.app(TyCon::FLOAT, &[]),
            ExprKind::Literal(Literal::String(_)) => self.app(TyCon::STRING, &[]),
            ExprKind::Literal(Literal::Char(_)) => self.app(TyCon::CHAR, &[]),
            ExprKind::Literal(Literal::Unit) => self.unit_node,
            ExprKind::Local(l) => match self.local_var[l] {
                Var::NONE => self.fresh(Content::Error),
                _ if let Some(t) = self.own_type(Binder::Local(l)) => t,
                _ if self.local_poly[l] => self.use_local(e, l),
                v => v,
            },
            ExprKind::Global(g) if matches!(g.item.kind(), ItemKind::Ctor | ItemKind::Alias) => {
                self.ctor_use(e, g)
            }
            ExprKind::Global(g) if g.module != self.hir.module => self.import_value(e, g, at),
            ExprKind::Global(g) if g.item.kind() == ItemKind::Method => {
                self.method_use(e, g.item.index())
            }
            ExprKind::Global(g) if g.item.index() as usize >= self.hir.defs.len() => {
                let k = g.item.index() as usize - self.hir.defs.len();
                match self.other_var.get(k) {
                    Some(&v) => {
                        let vars = self.gen_vars(self.other_gen[k]);
                        self.instance(e, v, &vars, &[])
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
                    let context = self.def_context[def].clone();
                    self.instance(e, dv, &vars, &context)
                } else {
                    dv
                }
            }
            ExprKind::Lambda { params, body } => self.function_type(params, body),
            ExprKind::Call { .. } => unreachable!("calls are walked by `expr`"),
            // A kernel value is unconstrained (`Constrain/Expression.hs:49`, `CTrue`).
            ExprKind::Kernel(..) => self.flex(),
            ExprKind::Negate(x) => {
                let n = self.number(at);
                let xv = self.expr(x);
                self.expect(xv, n, self.hir.expr_span[x], Place::Negated);
                n
            }
            ExprKind::List(r) => {
                let elem = self.flex();
                let hir = self.hir;
                for (i, x) in hir.ids(r).enumerate() {
                    let xv = self.expr(x);
                    self.expect(xv, elem, hir.expr_span[x], Place::Item(i));
                }
                self.app(TyCon::LIST, &[elem])
            }
            ExprKind::Tuple(r) => {
                let hir = self.hir;
                let xs: Vec<Var> = hir.ids(r).map(|x| self.expr(x)).collect();
                let members = self.range(&xs);
                self.fresh(Content::Tuple(members))
            }
            ExprKind::If { branches, otherwise } => {
                // Conditions are `Bool`; the branches and the final `else` share one type.
                let result = self.flex();
                let hir = self.hir;
                let of = hir.pairs(branches).count() + 1;
                for (index, (c, b)) in hir.pairs(branches).enumerate() {
                    let cv = self.expr(c);
                    let bool_ = self.app(TyCon::BOOL, &[]);
                    self.expect(cv, bool_, hir.expr_span[c], Place::Condition);
                    let bv = self.expr(b);
                    self.expect(bv, result, hir.expr_span[b], Place::IfBranch { index, of });
                }
                let ov = self.expr(otherwise);
                let last = Place::IfBranch { index: of - 1, of };
                self.expect(ov, result, hir.expr_span[otherwise], last);
                result
            }
            ExprKind::Case { scrutinee, branches } => {
                // Each branch's pattern matches the scrutinee; the branches share one type.
                let sv = self.expr(scrutinee);
                let result = self.flex();
                let hir = self.hir;
                for (i, (p, b)) in hir.pairs(branches).enumerate() {
                    let pv = self.pattern(p);
                    self.expect(pv, sv, hir.pat_span[p], Place::CasePattern);
                    let bv = self.expr(b);
                    self.expect(bv, result, hir.expr_span[b], Place::CaseBranch(i));
                }
                result
            }
            ExprKind::Let { .. } if self.do_line(e) => {
                let result = self.flex();
                self.do_block(e, result, false);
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
                // In name order, as Elm's `Map` of fields is constrained.
                let mut fields: Vec<(Symbol, ExprId)> = hir.pairs(r).collect();
                fields.sort_by_key(|&(f, _)| self.rank(f));
                let fields: Vec<(Symbol, Var)> =
                    fields.into_iter().map(|(f, x)| (f, self.expr(x))).collect();
                if fields.is_empty() {
                    self.empty_record
                } else {
                    self.record(fields, self.empty_record)
                }
            }
            // `e.f`: `e` is `{ f : a | r }`, and the access is `a` (`constrain`, `Access`,
            // `Constrain/Expression.hs:123`).
            ExprKind::Access { record, field } => {
                let fv = self.flex();
                let ext = self.flex();
                let want = self.record(vec![(field, fv)], ext);
                let rv = self.expr(record);
                self.expect(rv, want, at, Place::Access(field));
                fv
            }
            // `.f : { f : a | r } -> a`.
            ExprKind::Accessor(field) => {
                let fv = self.flex();
                let ext = self.flex();
                let r = self.record(vec![(field, fv)], ext);
                self.fresh(Content::Fn(r, fv))
            }
            // `{ r | f = e }` (`constrainUpdate`): `r` is `{ f : t | ext }` with each `t` the new
            // value's type, so an update keeps every field's type.
            ExprKind::Update { record, fields } => {
                let hir = self.hir;
                let mut pairs: Vec<(Symbol, ExprId)> = hir.pairs(fields).collect();
                // In name order, as Elm's `Map` of updates is constrained.
                pairs.sort_by_key(|&(f, _)| self.rank(f));
                let ext = self.flex();
                let vars: Vec<Var> = pairs.iter().map(|_| self.flex()).collect();
                let fields_type = self
                    .record(pairs.iter().map(|&(f, _)| f).zip(vars.iter().copied()).collect(), ext);
                let rec = self.flex();
                self.expect(rec, fields_type, at, Place::Other);
                let rv = self.expr(record);
                self.expect(rv, rec, hir.expr_span[record], Place::Updated(e));
                for (&(f, x), &v) in pairs.iter().zip(&vars) {
                    let xv = self.expr(x);
                    self.expect(xv, v, hir.expr_span[x], Place::NewValue(f));
                }
                rec
            }
            ExprKind::Error => self.fresh(Content::Error),
        };
        self.expr_var[e] = v;
        v
    }

    /// A use of a constructor (a union's or a record alias's, this module's or imported): its
    /// arguments' types folded into arrows around its result ([`Infer::ctor_parts`]). The
    /// copies of the parameters are the use's `inst` row, in declaration order.
    pub(super) fn ctor_use(&mut self, e: ExprId, g: nuni_ir::GlobalRef) -> Var {
        let Some((params, arg_types, result)) = self.ctor_parts(g, self.hir.expr_span[e]) else {
            return self.fresh(Content::Error);
        };
        let t = self.arrows(&arg_types, result);
        if !params.is_empty() {
            self.inst.push((e, params));
        }
        t
    }

    /// A record alias's constructor (`Point 1 2`): over fresh copies of the alias's parameters,
    /// its fields' types in declaration order, and the record.
    pub(super) fn alias_ctor_parts(&mut self, k: u32) -> Option<(Vec<Var>, Vec<Var>, Var)> {
        let hir = self.hir;
        let decl = hir.aliases.get(k as usize)?;
        let order = decl.record_fields.as_ref()?;
        let params = self.flexes(decl.params.len());
        let mut names: HashMap<Symbol, Var> =
            decl.params.iter().copied().zip(params.iter().copied()).collect();
        let record = self.annotation_type(decl.body, &mut names, 0);
        // Reports like every cut, though no test reaches it: the record was just built closed
        // from one annotation, so its row is one segment.
        let Ok((fields, _)) = self.flatten(record, 0) else {
            self.cut = true;
            return None;
        };
        let mut args = Vec::with_capacity(order.len());
        for &f in order {
            let rk = self.rank(f);
            let range = self.fields(fields);
            let j = range.binary_search_by_key(&rk, |&(g, _)| self.rank(g)).ok()?;
            args.push(range[j].1);
        }
        Some((params, args, record))
    }

    /// A constructor at a fresh instance: the copies of its union's parameters (classed by
    /// name, `nameToFlex`), its argument types over them, and the union applied to them; an
    /// imported constructor's from its interface, a record alias's from its fields. A depth
    /// cut converting them is reported at `at`, the constructor's use.
    pub(super) fn ctor_parts(
        &mut self,
        g: nuni_ir::GlobalRef,
        at: ByteRange,
    ) -> Option<(Vec<Var>, Vec<Var>, Var)> {
        let parts = self.ctor_parts_of(g);
        self.report_cut(at);
        parts
    }

    /// [`Infer::ctor_parts`], before a cut is reported.
    fn ctor_parts_of(&mut self, g: nuni_ir::GlobalRef) -> Option<(Vec<Var>, Vec<Var>, Var)> {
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
        let params = self.flexes(union.params.len());
        let mut names: HashMap<Symbol, Var> =
            union.params.iter().copied().zip(params.iter().copied()).collect();
        let args: Vec<AnnId> = hir.ids(union.ctors[k].args).collect();
        let arg_types: Vec<Var> =
            args.iter().map(|&a| self.annotation_type(a, &mut names, 0)).collect();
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
    /// arrows.
    pub(super) fn function_type(&mut self, params: nuni_ir::Range<PatId>, body: ExprId) -> Var {
        let ps: Vec<PatId> = self.hir.ids(params).collect();
        let pvs: Vec<Var> = ps.iter().map(|&p| self.pattern(p)).collect();
        let t = self.expr(body);
        self.arrows(&pvs, t)
    }

    /// `params[0] -> … -> result`, each arrow a new node, built from the right.
    fn arrows(&mut self, params: &[Var], mut result: Var) -> Var {
        for &p in params.iter().rev() {
            result = self.fresh(Content::Fn(p, result));
        }
        result
    }

    /// Checks `\params -> body` against `want`, an annotation's type (Elm's `constrainDef` of
    /// a `TypedDef`, `:555`): each parameter's pattern against its argument type, at the
    /// pattern, then the body against the result type ([`Infer::check`]).
    pub(super) fn check_function(
        &mut self,
        params: nuni_ir::Range<PatId>,
        body: ExprId,
        want: Var,
    ) {
        let hir = self.hir;
        let mut ps = hir.ids(params);
        let mut rest = want;
        while let Some(p) = ps.next() {
            let pv = self.pattern(p);
            let r = self.find(rest);
            let Content::Fn(arg, result) = self.content_of(r) else {
                // More parameters than the annotation has arguments (a Names error), or an
                // erroneous annotation: the rest is inferred and matched as a whole.
                let mut pvs = vec![pv];
                pvs.extend(ps.map(|q| self.pattern(q)));
                let t = self.expr(body);
                let t = self.arrows(&pvs, t);
                self.expect(t, rest, hir.expr_span[body], Place::Result);
                return;
            };
            self.expect(pv, arg, hir.pat_span[p], Place::Parameter);
            rest = result;
        }
        self.check(body, rest);
    }

    /// Checks `e` against `want`, a type an annotation gives it: the branches of an `if` or a
    /// `case`, and a `let`'s body, are each checked against it (Elm's `TypedIfBranch`,
    /// `TypedCaseBranch`); any other expression's type is matched with it at the expression.
    pub(super) fn check(&mut self, e: ExprId, want: Var) {
        let hir = self.hir;
        match hir.exprs[e] {
            ExprKind::If { branches, otherwise } => {
                for (c, b) in hir.pairs(branches) {
                    let cv = self.expr(c);
                    let bool_ = self.app(TyCon::BOOL, &[]);
                    self.expect(cv, bool_, hir.expr_span[c], Place::Condition);
                    self.check(b, want);
                }
                self.check(otherwise, want);
            }
            ExprKind::Case { scrutinee, branches } => {
                let sv = self.expr(scrutinee);
                for (p, b) in hir.pairs(branches) {
                    let pv = self.pattern(p);
                    self.expect(pv, sv, hir.pat_span[p], Place::CasePattern);
                    self.check(b, want);
                }
            }
            ExprKind::Call { .. } | ExprKind::Let { .. } if self.do_line(e) => {
                self.do_block(e, want, true);
            }
            ExprKind::Let { defs, body } => {
                for group in hir.let_groups(defs) {
                    self.let_group(group);
                }
                self.check(body, want);
            }
            _ => {
                let t = self.expr(e);
                self.expect(t, want, hir.expr_span[e], Place::Result);
                return;
            }
        }
        self.expr_var[e] = want;
    }
}
