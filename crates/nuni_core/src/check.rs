//! The Core checker, B-I1 (`language.md` Part IV): every definition's types agree,
//! every variable is bound once and used in its binder's scope, every jump goes to a join
//! point in scope from a tail position, and every switch covers its scrutinee.
//!
//! Each node is checked against its children's recorded types by the rules of a typed lambda
//! calculus with ML's polymorphism (Damas and Milner, "Principal type-schemes for functional
//! programs", POPL 1982; checked, not inferred, as in Pierce, *Types and Programming
//! Languages*, ch. 22): a use of a polymorphic binder agrees with the binder's type
//! under the use's instantiation (or with the binder's own type, uninstantiated), a constructor
//! and a field with its union's declared fields under the union type's arguments, a record
//! (of a closed type), an access and an update with the record type's fields. The poison
//! type agrees with anything ([`Types::agree`]). A method's use agrees with its method's
//! scheme under its instantiation, as a definition's. Join points, and the tail positions a jump
//! may leave from, are those of Maurer, Downen, Ariola and Peyton Jones, "Compiling without
//! Continuations", PLDI 2017. Bodies nest arbitrarily deep, so each is walked from an
//! explicit stack of tasks.

use nuni_base::{IndexVec, Symbol};

use crate::ir::{Body, Core, DefId, Expr, ExprId, Test, VarId};
use crate::prim::{Prim, PrimType};
use crate::types::{Type, TypeId, Types};

/// A broken invariant: where, and which rule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IrError {
    /// The definition.
    pub def: DefId,
    /// The expression.
    pub expr: ExprId,
    /// The rule it breaks.
    pub message: String,
}

/// Checks every definition of `core`.
pub fn check(core: &Core) -> Result<(), Vec<IrError>> {
    // Instantiation interns substituted types: into a copy, so checking changes nothing.
    let mut types = core.types.clone();
    let mut errors = Vec::new();
    for (d, def) in core.defs.iter_enumerated() {
        let mut c = Checker {
            core,
            types: &mut types,
            def: d,
            body: &def.body,
            scope: IndexVec::from_iter(def.body.vars.iter().map(|_| Scope::Before)),
            joins: Vec::new(),
            join_at: IndexVec::from_iter(def.body.exprs.iter().map(|_| OUT_OF_SCOPE)),
            errors: &mut errors,
        };
        for &q in &def.quant {
            if !matches!(core.types[q], Type::Var { .. }) {
                c.error(def.body.root, "a quantifier is not a type variable");
            }
        }
        c.expect(
            def.body.root,
            def.ty,
            def.body.types[def.body.root],
            "the value's type is not the definition's",
        );
        c.walk();
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Checks that `core` is monomorphic, B-I2: no definition is quantified, no type holds a variable,
/// no use is instantiated, and no expression is a method, a primitive or unsupported. [`check`] checks
/// the rest.
pub fn check_monomorphic(core: &Core) -> Result<(), Vec<IrError>> {
    let mut errors = Vec::new();
    for (d, def) in core.defs.iter_enumerated() {
        let body = &def.body;
        let mut error = |expr, message: &str| {
            errors.push(IrError { def: d, expr, message: message.to_owned() });
        };
        if !def.quant.is_empty() || core.types.open(def.ty) {
            error(body.root, "a polymorphic definition");
        }
        if body.vars.iter().any(|v| v.quant.len > 0 || core.types.open(v.ty)) {
            error(body.root, "a polymorphic variable");
        }
        for e in body.walk() {
            let message = match body.exprs[e] {
                _ if core.types.open(body.types[e]) => "a type with a variable",
                Expr::Local(_, inst) | Expr::Global(_, inst) if inst.len > 0 => "an instantiation",
                Expr::Method(..) => "a method",
                Expr::Primitive(_) => "a primitive",
                Expr::Unsupported(_) => "unsupported code",
                _ => continue,
            };
            error(e, message);
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Where a variable stands as the walk goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Before,
    In,
    After,
}

/// [`Checker::join_at`] of an expression not a join point in scope.
const OUT_OF_SCOPE: u32 = u32::MAX;

/// Work left in a walk.
enum Task {
    /// Check `e`. A tail position may jump to the join points from `floor` up; any other
    /// (`None`) to none.
    Visit {
        e: ExprId,
        floor: Option<usize>,
    },
    /// Binds a variable at its binding node.
    Bind(VarId, ExprId),
    Unbind(VarId),
    PushJoin(ExprId),
    PopJoin,
}

struct Checker<'c> {
    core: &'c Core,
    types: &'c mut Types,
    def: DefId,
    body: &'c Body,
    scope: IndexVec<VarId, Scope>,
    /// The join points in scope, innermost last, each with its [`Checker::join_at`] before.
    joins: Vec<(ExprId, u32)>,
    /// Per join point in scope, its place in `joins`: a jump's is found in constant time.
    join_at: IndexVec<ExprId, u32>,
    errors: &'c mut Vec<IrError>,
}

impl Checker<'_> {
    fn error(&mut self, e: ExprId, message: &str) {
        self.errors.push(IrError { def: self.def, expr: e, message: message.to_owned() });
    }

    /// Reports `message` at `e` unless `want` and `got` agree.
    fn expect(&mut self, e: ExprId, want: TypeId, got: TypeId, message: &str) {
        if !self.types.agree(want, got) {
            let message = format!("{message} ({got:?}, expected {want:?})");
            self.error(e, &message);
        }
    }

    fn walk(&mut self) {
        let mut tasks = vec![Task::Visit { e: self.body.root, floor: None }];
        while let Some(task) = tasks.pop() {
            match task {
                Task::Visit { e, floor } => {
                    let floor = floor.unwrap_or(self.joins.len());
                    self.visit(e, floor, &mut tasks);
                }
                Task::Bind(v, at) => {
                    if self.scope[v] != Scope::Before {
                        self.error(at, &format!("{v:?} is bound twice"));
                    }
                    self.scope[v] = Scope::In;
                }
                Task::Unbind(v) => self.scope[v] = Scope::After,
                Task::PushJoin(j) => {
                    let before = std::mem::replace(&mut self.join_at[j], self.joins.len() as u32);
                    self.joins.push((j, before));
                }
                Task::PopJoin => {
                    let (j, before) = self.joins.pop().expect("a join point was pushed");
                    self.join_at[j] = before;
                }
            }
        }
    }

    /// Reports a use of `v` outside its binder's scope.
    fn used(&mut self, e: ExprId, v: VarId) {
        if self.scope[v] != Scope::In {
            self.error(e, &format!("{v:?} is used outside its scope"));
        }
    }

    /// Checks `e`'s rule and schedules its children (pushed last-first, so they run in order).
    fn visit(&mut self, e: ExprId, floor: usize, tasks: &mut Vec<Task>) {
        let body = self.body;
        let ty = body.types[e];
        let tail = |e: ExprId| Task::Visit { e, floor: Some(floor) };
        let other = |e: ExprId| Task::Visit { e, floor: None };
        match body.exprs[e] {
            Expr::Int(_) => self.prim(e, Type::Int),
            Expr::Float(_) => self.prim(e, Type::Float),
            Expr::Char(_) => self.prim(e, Type::Char),
            Expr::Str(_) => self.prim(e, Type::String),
            Expr::Local(v, inst) => {
                self.used(e, v);
                let b = body.vars[v];
                let quant: Vec<TypeId> = body.ids(b.quant).collect();
                let inst: Vec<TypeId> = body.ids(inst).collect();
                self.instance(e, b.ty, &quant, &inst);
            }
            Expr::Global(d, inst) => {
                let def = &self.core.defs[d];
                let inst: Vec<TypeId> = body.ids(inst).collect();
                self.instance(e, def.ty, &def.quant, &inst);
            }
            Expr::Method(m, inst) => {
                let method = &self.core.methods[m];
                let inst: Vec<TypeId> = body.ids(inst).collect();
                self.instance(e, method.ty, &method.quant, &inst);
            }
            Expr::Primitive(_) | Expr::Fail | Expr::Unsupported(_) => {}
            Expr::Prim(p) => match self.prim_type(p, ty) {
                Some(want) => self.expect(e, want, ty, "a primitive's type is not its operation's"),
                None => self.error(e, "a primitive at a type it has no case for"),
            },
            Expr::Con { tag, args } => {
                let args: Vec<ExprId> = body.ids(args).collect();
                if let Some(fields) = self.fields(e, ty, tag) {
                    if fields.len() != args.len() {
                        self.error(e, "a constructor is given the wrong number of fields");
                    }
                    for (&f, &a) in fields.iter().zip(&args) {
                        self.expect(
                            a,
                            f,
                            body.types[a],
                            "a constructor's argument does not fit its field",
                        );
                    }
                }
                tasks.extend(args.into_iter().rev().map(other));
            }
            Expr::Field { of, tag, index } => {
                self.used(e, of);
                let of_ty = body.vars[of].ty;
                match self.fields(e, of_ty, tag).and_then(|f| f.get(index as usize).copied()) {
                    Some(f) => self.expect(e, f, ty, "a field's type is not its declared one"),
                    None => self.error(e, "a field its constructor does not have"),
                }
            }
            Expr::Record { args } => {
                match self.types[ty].clone() {
                    Type::Record(names, types) if names.len() == types.len() => {
                        if types.len() != args.len as usize {
                            self.error(e, "a record is given the wrong number of fields");
                        }
                        for (&f, a) in types.iter().zip(body.ids(args)) {
                            let message = "a record's argument does not fit its field";
                            self.expect(a, f, body.types[a], message);
                        }
                    }
                    _ if self.types.poisoned(ty) => {}
                    _ => self.error(e, "a record whose type is not a closed record"),
                }
                tasks.extend(body.ids(args).rev().map(other));
            }
            Expr::Access { of, field } => {
                self.used(e, of);
                if let Some(f) = self.record_field(e, body.vars[of].ty, field) {
                    self.expect(e, f, ty, "a field's type is not its record's");
                }
            }
            Expr::Update { of, fields } => {
                self.used(e, of);
                let of_ty = body.vars[of].ty;
                self.expect(e, of_ty, ty, "an update's type is not its record's");
                for (field, value) in body.pairs(fields) {
                    if let Some(f) = self.record_field(e, of_ty, field) {
                        let message = "an updated field's value does not fit it";
                        self.expect(value, f, body.types[value], message);
                    }
                }
                tasks.extend(body.pairs(fields).rev().map(|(_, value)| other(value)));
            }
            Expr::App { func, args } => {
                let mut f = body.types[func];
                for a in body.ids(args) {
                    let Type::Fn([p, r]) = self.types[f] else {
                        if !self.types.poisoned(f) {
                            self.error(e, "a call has more arguments than its function takes");
                        }
                        return;
                    };
                    self.expect(a, p, body.types[a], "an argument does not fit its parameter");
                    f = r;
                }
                self.expect(e, f, ty, "a call's type is not its function's result");
                tasks.extend(body.ids(args).rev().map(other));
                tasks.push(other(func));
            }
            Expr::Lam { params, body: b } => {
                let ps: Vec<TypeId> = body.ids(params).map(|p| body.vars[p].ty).collect();
                let want = self.types.arrows(&ps, body.types[b]);
                self.expect(e, want, ty, "a lambda's type is not its parameters' and body's");
                tasks.extend(body.ids(params).map(Task::Unbind));
                tasks.push(other(b));
                tasks.extend(body.ids(params).map(|p| Task::Bind(p, e)));
            }
            Expr::Let { var, value, body: b } => {
                self.expect(
                    value,
                    body.vars[var].ty,
                    body.types[value],
                    "a let's value is not its variable's type",
                );
                self.expect(e, ty, body.types[b], "a let's type is not its body's");
                tasks.extend([Task::Unbind(var), tail(b), Task::Bind(var, e), other(value)]);
            }
            Expr::LetRec { binds, body: b } => {
                for (v, value) in body.pairs(binds) {
                    if !matches!(body.exprs[value], Expr::Lam { .. } | Expr::Unsupported(_)) {
                        self.error(value, "a recursive binding is not a function");
                    }
                    self.expect(
                        value,
                        body.vars[v].ty,
                        body.types[value],
                        "a recursive binding is not its variable's type",
                    );
                }
                self.expect(e, ty, body.types[b], "a letrec's type is not its body's");
                tasks.extend(body.pairs(binds).map(|(v, _)| Task::Unbind(v)));
                tasks.push(tail(b));
                tasks.extend(body.pairs(binds).rev().map(|(_, value)| other(value)));
                tasks.extend(body.pairs(binds).map(|(v, _)| Task::Bind(v, e)));
            }
            Expr::Switch { on, arms } => {
                self.used(e, on);
                self.switch(e, on, body.arms(arms).iter().map(|a| a.test));
                for arm in body.arms(arms) {
                    self.expect(
                        arm.body,
                        ty,
                        body.types[arm.body],
                        "an arm's type is not its switch's",
                    );
                }
                tasks.extend(body.arms(arms).iter().rev().map(|a| tail(a.body)));
            }
            Expr::Join { params, rhs, body: b } => {
                self.expect(rhs, ty, body.types[rhs], "a join point's code is not its type");
                self.expect(b, ty, body.types[b], "a join point's body is not its type");
                tasks.extend([Task::PopJoin, tail(b), Task::PushJoin(e)]);
                tasks.extend(body.ids(params).map(Task::Unbind));
                tasks.push(tail(rhs));
                tasks.extend(body.ids(params).map(|p| Task::Bind(p, e)));
            }
            Expr::Jump { to, args } => {
                let at = self.join_at[to];
                if at == OUT_OF_SCOPE || (at as usize) < floor {
                    self.error(
                        e,
                        "a jump to a join point out of scope, or not from a tail position",
                    );
                }
                let Expr::Join { params, .. } = body.exprs[to] else {
                    self.error(e, "a jump to something not a join point");
                    return;
                };
                if params.len != args.len {
                    self.error(e, "a jump with the wrong number of arguments");
                }
                for (p, a) in body.ids(params).zip(body.ids(args)) {
                    self.expect(
                        a,
                        body.vars[p].ty,
                        body.types[a],
                        "a jump's argument does not fit its parameter",
                    );
                }
                self.expect(e, body.types[to], ty, "a jump's type is not its join point's");
                tasks.extend(body.ids(args).rev().map(other));
            }
        }
    }

    /// The type of operation `p` at a node of type `ty`, which fixes its type variable, if
    /// it has one there.
    fn prim_type(&mut self, p: Prim, ty: TypeId) -> Option<TypeId> {
        let info = p.info();
        let known = self.core.known;
        let t = &mut *self.types;
        let mut node = Vec::with_capacity(info.params.len() + 1);
        let mut rest = ty;
        for _ in info.params {
            let Type::Fn([a, r]) = t[rest] else { return None };
            node.push(a);
            rest = r;
        }
        node.push(rest);
        let positions = || info.params.iter().chain([&info.result]);
        let var = positions().zip(&node).find_map(|(p, &v)| match (p, &t[v]) {
            (PrimType::Listed, Type::Union(crate::UnionId::LIST, args)) => args.first().copied(),
            _ => p.is_var().then_some(v),
        });
        let mut at = |p: &PrimType| p.intern(t, &known, var);
        let params: Option<Vec<TypeId>> = info.params.iter().map(&mut at).collect();
        let result = at(&info.result)?;
        Some(t.arrows(&params?, result))
    }

    fn prim(&mut self, e: ExprId, t: Type) {
        let want = self.types.intern(t);
        self.expect(e, want, self.body.types[e], "a literal's type");
    }

    /// A use of a binder of type `ty` quantified over `quant`, at `inst`.
    fn instance(&mut self, e: ExprId, ty: TypeId, quant: &[TypeId], inst: &[TypeId]) {
        let want = match inst.len() {
            0 => ty,
            n if n == quant.len() => {
                let map: Vec<(TypeId, TypeId)> =
                    quant.iter().copied().zip(inst.iter().copied()).collect();
                self.types.subst(ty, &map)
            }
            _ => return self.error(e, "an instantiation of the wrong length"),
        };
        self.expect(
            e,
            want,
            self.body.types[e],
            "a use is not its binder's type at its instantiation",
        );
    }

    /// Constructor `tag`'s fields at union type `ty`.
    fn fields(&mut self, e: ExprId, ty: TypeId, tag: u32) -> Option<Vec<TypeId>> {
        let Type::Union(u, args) = &self.types[ty] else {
            if !self.types.poisoned(ty) {
                self.error(e, "a constructor of a type that is not a union");
            }
            return None;
        };
        let union = &self.core.unions[*u];
        let Some(fields) = union.ctors.get(tag as usize) else {
            self.error(e, "a constructor its union does not have");
            return None;
        };
        let map: Vec<(TypeId, TypeId)> =
            union.params.iter().copied().zip(args.iter().copied()).collect();
        let fields = fields.clone();
        Some(fields.into_iter().map(|f| self.types.subst(f, &map)).collect())
    }

    /// The type of field `field` of record type `ty`, if it has one.
    fn record_field(&mut self, e: ExprId, ty: TypeId, field: Symbol) -> Option<TypeId> {
        let found = self.types.field(ty, field).map(|(_, f)| f);
        if found.is_none() && !self.types.poisoned(ty) {
            self.error(e, "a field its record does not have");
        }
        found
    }

    /// A switch on `on` with arms testing `tests`: each test of the scrutinee's type, a
    /// default arm last, and every constructor taken or a default.
    fn switch(&mut self, e: ExprId, on: VarId, tests: impl Iterator<Item = Test>) {
        let ty = self.body.vars[on].ty;
        let ctors = match &self.types[ty] {
            Type::Union(u, _) => self.core.unions[*u].ctors.len(),
            _ => 0,
        };
        let mut taken = vec![false; ctors];
        let mut default = false;
        for test in tests {
            if default {
                self.error(e, "an arm after the default");
            }
            let fits = match test {
                Test::Tag(t) => {
                    taken.get_mut(t as usize).is_some_and(|seen| !std::mem::replace(seen, true))
                }
                Test::Int(_) => self.types[ty] == Type::Int,
                Test::Char(_) => self.types[ty] == Type::Char,
                Test::Str(_) => self.types[ty] == Type::String,
                Test::Default => {
                    default = true;
                    true
                }
            };
            if !fits {
                self.error(e, "a test that is repeated or not of the scrutinee's type");
            }
        }
        if !default && (ctors == 0 || taken.contains(&false)) {
            self.error(e, "a switch that covers neither every constructor nor a default");
        }
    }
}

#[cfg(test)]
mod tests {
    use nuni_base::Range;

    use super::*;
    use crate::fixture::{Fixture, node};
    use crate::ir::{Arm, Expr, Reason};

    fn local(b: &mut Body, v: VarId, ty: TypeId) -> ExprId {
        node(b, Expr::Local(v, Range::default()), ty)
    }

    fn int_lit(b: &mut Body, f: &Fixture) -> ExprId {
        node(b, Expr::Int(1), f.int)
    }

    fn str(b: &mut Body, f: &Fixture) -> ExprId {
        node(b, Expr::Str(crate::ir::StrId(0)), f.string)
    }

    /// `let v = value in body`, of `body`'s type.
    fn let_in(b: &mut Body, v: VarId, value: ExprId, body: ExprId) -> ExprId {
        node(b, Expr::Let { var: v, value, body }, b.types[body])
    }

    fn switch(b: &mut Body, on: VarId, arms: &[Arm], ty: TypeId) -> ExprId {
        let arms = b.arm_list(arms.iter().copied());
        node(b, Expr::Switch { on, arms }, ty)
    }

    /// `let b = True in switch b [arms]`, of type `Int`.
    fn bool_switch(b: &mut Body, f: &Fixture, arms: &[(Test, ExprId)]) -> ExprId {
        let on = b.var(f.name, f.bool, &[]);
        let arms: Vec<Arm> = arms.iter().map(|&(test, body)| Arm { test, body }).collect();
        let s = switch(b, on, &arms, f.int);
        let t = node(b, Expr::Con { tag: 0, args: Range::default() }, f.bool);
        let_in(b, on, t, s)
    }

    /// `join j(p : Int) = p in body`, where `body` builds the body given `j`'s node ID
    /// (reserved first, so the jump can name it).
    fn join(b: &mut Body, f: &Fixture, body: impl FnOnce(&mut Body, ExprId) -> ExprId) -> ExprId {
        let j = node(b, Expr::Fail, f.int);
        let p = b.var(f.name, f.int, &[]);
        let params = b.list([p.0]);
        let rhs = local(b, p, f.int);
        let body = body(b, j);
        b.exprs[j] = Expr::Join { params, rhs, body };
        j
    }

    fn jump(b: &mut Body, to: ExprId, args: &[ExprId], ty: TypeId) -> ExprId {
        let args = b.list(args.iter().map(|a| a.0));
        node(b, Expr::Jump { to, args }, ty)
    }

    fn app(b: &mut Body, func: ExprId, args: &[ExprId], ty: TypeId) -> ExprId {
        let args = b.list(args.iter().map(|a| a.0));
        node(b, Expr::App { func, args }, ty)
    }

    /// One program using every node kind, well formed: the checker must accept it.
    fn every_node(f: &mut Fixture) {
        let int = f.int;
        let list_int = f.list(int);
        let int_int = f.arrow(int, int);
        let id = f.def(int_int, |b, f| {
            let x = b.var(f.name, int, &[]);
            let params = b.list([x.0]);
            let body = local(b, x, int);
            node(b, Expr::Lam { params, body }, int_int)
        });
        f.def(int, |b, f| {
            // letrec g = \n -> id n in
            let g = b.var(f.name, int_int, &[]);
            let n = b.var(f.name, int, &[]);
            let params = b.list([n.0]);
            let global = node(b, Expr::Global(id, Range::default()), int_int);
            let use_n = local(b, n, int);
            let call = app(b, global, &[use_n], int);
            let lam = node(b, Expr::Lam { params, body: call }, int_int);
            // let xs = [1] in case xs of
            //     head :: _ -> join j p = p in (case True of True -> jump j (g head); False -> …)
            //     _ -> fail
            let xs = b.var(f.name, list_int, &[]);
            let one = int_lit(b, f);
            let nil = node(b, Expr::Con { tag: 0, args: Range::default() }, list_int);
            let cons_args = b.list([one.0, nil.0]);
            let cons = node(b, Expr::Con { tag: 1, args: cons_args }, list_int);
            let head = node(b, Expr::Field { of: xs, tag: 1, index: 0 }, int);
            let j = join(b, f, |b, j| {
                let g_use = local(b, g, int_int);
                let called = app(b, g_use, &[head], int);
                let to_j = jump(b, j, &[called], int);
                let unsupported = node(b, Expr::Unsupported(Reason::Error), int);
                bool_switch(b, f, &[(Test::Tag(0), to_j), (Test::Tag(1), unsupported)])
            });
            let fail = node(b, Expr::Fail, int);
            let arms =
                [Arm { test: Test::Tag(1), body: j }, Arm { test: Test::Default, body: fail }];
            let s = switch(b, xs, &arms, int);
            let in_xs = let_in(b, xs, cons, s);
            let binds = b.list([g.0, lam.0]);
            node(b, Expr::LetRec { binds, body: in_xs }, int)
        });
        // let r = { x = 1 } in let s = { r | x = 2 } in s.x
        let record = record_type(f);
        f.def(int, |b, f| {
            with_record(b, f, record, |b, r| {
                let s = b.var(f.name, record, &[]);
                let two = int_lit(b, f);
                let fields = b.list([f.name.as_u32(), two.0]);
                let update = node(b, Expr::Update { of: r, fields }, record);
                let x = node(b, Expr::Access { of: s, field: f.name }, int);
                let_in(b, s, update, x)
            })
        });
    }

    /// `{ x : Int }`.
    fn record_type(f: &mut Fixture) -> TypeId {
        f.core.types.intern(Type::Record([f.name].into(), [f.int].into()))
    }

    /// `let r = { x = 1 } in body r`, `r` of type `ty`.
    fn with_record(
        b: &mut Body,
        f: &Fixture,
        ty: TypeId,
        body: impl FnOnce(&mut Body, VarId) -> ExprId,
    ) -> ExprId {
        let r = b.var(f.name, ty, &[]);
        let one = int_lit(b, f);
        let args = b.list([one.0]);
        let record = node(b, Expr::Record { args }, ty);
        let body = body(b, r);
        let_in(b, r, record, body)
    }

    /// `let r = { x = 1 } in { r | field = value }`, of type `ty`.
    fn update(f: &mut Fixture, field: Symbol, string_value: bool, ty: TypeId) {
        let record = record_type(f);
        f.def(ty, |b, f| {
            with_record(b, f, record, |b, r| {
                let value = if string_value { str(b, f) } else { int_lit(b, f) };
                let fields = b.list([field.as_u32(), value.0]);
                node(b, Expr::Update { of: r, fields }, ty)
            })
        });
    }

    /// A rule's message, and a definition breaking it.
    type Broken = (&'static str, fn(&mut Fixture));

    /// Each rule broken once.
    const BROKEN: &[Broken] = &[
        ("a primitive's type is not its operation's", |f| {
            let ty = f.arrow(f.string, f.string);
            let ty = f.arrow(f.string, ty);
            f.def(ty, |b, _| node(b, Expr::Prim(Prim::Add), ty));
        }),
        ("a primitive at a type it has no case for", |f| {
            let ty = f.arrow(f.int, f.bool);
            let ty = f.arrow(f.int, ty);
            f.def(ty, |b, _| node(b, Expr::Prim(Prim::FnEq), ty));
        }),
        ("a quantifier is not a type variable", |f| {
            let (int, d) = (f.int, f.def(f.int, int_lit));
            f.core.defs[d].quant.push(int);
        }),
        ("the value's type is not the definition's", |f| {
            f.def(f.int, str);
        }),
        ("a literal's type", |f| {
            f.def(f.string, |b, f| node(b, Expr::Int(1), f.string));
        }),
        ("is used outside its scope", |f| {
            f.def(f.int, |b, f| {
                let v = b.var(f.name, f.int, &[]);
                local(b, v, f.int)
            });
        }),
        ("is bound twice", |f| {
            f.def(f.int, |b, f| {
                let v = b.var(f.name, f.int, &[]);
                let (one, two, use_v) = (int_lit(b, f), int_lit(b, f), local(b, v, f.int));
                let inner = let_in(b, v, two, use_v);
                let_in(b, v, one, inner)
            });
        }),
        ("an instantiation of the wrong length", |f| {
            f.def(f.int, |b, f| {
                let v = b.var(f.name, f.int, &[]);
                let one = int_lit(b, f);
                let inst = b.list([f.int.0]);
                let use_v = node(b, Expr::Local(v, inst), f.int);
                let_in(b, v, one, use_v)
            });
        }),
        ("a use is not its binder's type at its instantiation", |f| {
            f.def(f.string, |b, f| {
                let v = b.var(f.name, f.int, &[]);
                let one = int_lit(b, f);
                let use_v = local(b, v, f.string);
                let_in(b, v, one, use_v)
            });
        }),
        ("a constructor's argument does not fit its field", |f| {
            let list_int = f.list(f.int);
            f.def(list_int, |b, f| {
                let (s, nil) =
                    (str(b, f), node(b, Expr::Con { tag: 0, args: Range::default() }, list_int));
                let args = b.list([s.0, nil.0]);
                node(b, Expr::Con { tag: 1, args }, list_int)
            });
        }),
        ("a constructor is given the wrong number of fields", |f| {
            let list_int = f.list(f.int);
            f.def(list_int, |b, f| {
                let one = int_lit(b, f);
                let args = b.list([one.0]);
                node(b, Expr::Con { tag: 1, args }, list_int)
            });
        }),
        ("a constructor of a type that is not a union", |f| {
            f.def(f.int, |b, f| node(b, Expr::Con { tag: 0, args: Range::default() }, f.int));
        }),
        ("a constructor its union does not have", |f| {
            f.def(f.bool, |b, f| node(b, Expr::Con { tag: 2, args: Range::default() }, f.bool));
        }),
        ("a field's type is not its declared one", |f| field(f, 0)),
        ("a field its constructor does not have", |f| field(f, 5)),
        ("a call has more arguments than its function takes", |f| {
            f.def(f.int, |b, f| {
                let (one, two) = (int_lit(b, f), int_lit(b, f));
                app(b, one, &[two], f.int)
            });
        }),
        ("an argument does not fit its parameter", |f| call(f, true, f.int)),
        ("a call's type is not its function's result", |f| call(f, false, f.string)),
        ("a lambda's type is not its parameters' and body's", |f| {
            let ty = f.arrow(f.int, f.string);
            f.def(ty, |b, f| {
                let x = b.var(f.name, f.int, &[]);
                let params = b.list([x.0]);
                let body = local(b, x, f.int);
                node(b, Expr::Lam { params, body }, ty)
            });
        }),
        ("a let's value is not its variable's type", |f| {
            f.def(f.int, |b, f| {
                let v = b.var(f.name, f.int, &[]);
                let (s, one) = (str(b, f), int_lit(b, f));
                let_in(b, v, s, one)
            });
        }),
        ("a let's type is not its body's", |f| {
            f.def(f.int, |b, f| {
                let v = b.var(f.name, f.int, &[]);
                let (one, s) = (int_lit(b, f), str(b, f));
                node(b, Expr::Let { var: v, value: one, body: s }, f.int)
            });
        }),
        ("a recursive binding is not a function", |f| {
            f.def(f.int, |b, f| {
                let v = b.var(f.name, f.int, &[]);
                let (one, use_v) = (int_lit(b, f), local(b, v, f.int));
                let binds = b.list([v.0, one.0]);
                node(b, Expr::LetRec { binds, body: use_v }, f.int)
            });
        }),
        ("a recursive binding is not its variable's type", |f| letrec(f, f.string, f.int)),
        ("a letrec's type is not its body's", |f| letrec(f, f.int, f.string)),
        ("an arm after the default", |f| {
            f.def(f.int, |b, f| {
                let (one, two) = (int_lit(b, f), int_lit(b, f));
                bool_switch(b, f, &[(Test::Default, one), (Test::Tag(0), two)])
            });
        }),
        ("a test that is repeated or not of the scrutinee's type", |f| {
            f.def(f.int, |b, f| {
                let (one, two, three) = (int_lit(b, f), int_lit(b, f), int_lit(b, f));
                bool_switch(
                    b,
                    f,
                    &[(Test::Tag(0), one), (Test::Tag(0), two), (Test::Default, three)],
                )
            });
        }),
        ("a test that is repeated or not of the scrutinee's type", |f| {
            f.def(f.int, |b, f| {
                let n = b.var(f.name, f.int, &[]);
                let (one, two, three) = (int_lit(b, f), int_lit(b, f), int_lit(b, f));
                let arms = [
                    Arm { test: Test::Str(crate::ir::StrId(0)), body: two },
                    Arm { test: Test::Default, body: three },
                ];
                let s = switch(b, n, &arms, f.int);
                let_in(b, n, one, s)
            });
        }),
        ("a switch that covers neither every constructor nor a default", |f| {
            f.def(f.int, |b, f| {
                let one = int_lit(b, f);
                bool_switch(b, f, &[(Test::Tag(1), one)])
            });
        }),
        ("an arm's type is not its switch's", |f| {
            f.def(f.int, |b, f| {
                let (one, s) = (int_lit(b, f), str(b, f));
                bool_switch(b, f, &[(Test::Tag(0), one), (Test::Default, s)])
            });
        }),
        ("a join point's code is not its type", |f| {
            f.def(f.string, |b, f| {
                let j = join(b, f, |b, _| str(b, f));
                b.types[j] = f.string;
                j
            });
        }),
        ("a join point's body is not its type", |f| {
            f.def(f.int, |b, f| join(b, f, |b, _| str(b, f)));
        }),
        ("a jump to a join point out of scope, or not from a tail position", |f| {
            f.def(f.int, |b, f| {
                join(b, f, |b, j| {
                    let v = b.var(f.name, f.int, &[]);
                    let (one, use_v) = (int_lit(b, f), local(b, v, f.int));
                    let to_j = jump(b, j, &[one], f.int);
                    let_in(b, v, to_j, use_v)
                })
            });
        }),
        ("a jump to something not a join point", |f| {
            f.def(f.int, |b, f| {
                let one = int_lit(b, f);
                jump(b, one, &[], f.int)
            });
        }),
        ("a jump with the wrong number of arguments", |f| {
            f.def(f.int, |b, f| join(b, f, |b, j| jump(b, j, &[], f.int)));
        }),
        ("a jump's argument does not fit its parameter", |f| {
            f.def(f.int, |b, f| {
                join(b, f, |b, j| {
                    let s = str(b, f);
                    jump(b, j, &[s], f.int)
                })
            });
        }),
        ("a jump's type is not its join point's", |f| {
            f.def(f.int, |b, f| {
                join(b, f, |b, j| {
                    let one = int_lit(b, f);
                    let to_j = jump(b, j, &[one], f.string);
                    b.types[to_j] = f.string;
                    to_j
                })
            });
        }),
        ("a record whose type is not a closed record", |f| {
            let open = f.core.types.var();
            let open = f.core.types.intern(Type::Record([f.name].into(), [f.int, open].into()));
            f.def(open, |b, f| {
                let one = int_lit(b, f);
                let args = b.list([one.0]);
                node(b, Expr::Record { args }, open)
            });
        }),
        ("a record is given the wrong number of fields", |f| {
            let record = record_type(f);
            f.def(record, |b, _| node(b, Expr::Record { args: Range::default() }, record));
        }),
        ("a record's argument does not fit its field", |f| {
            let record = record_type(f);
            f.def(record, |b, f| {
                let s = str(b, f);
                let args = b.list([s.0]);
                node(b, Expr::Record { args }, record)
            });
        }),
        ("a field its record does not have", |f| {
            let record = record_type(f);
            f.def(f.int, |b, f| {
                with_record(b, f, record, |b, r| {
                    node(b, Expr::Access { of: r, field: Symbol::LIST }, f.int)
                })
            });
        }),
        ("a field its record does not have", |f| update(f, Symbol::LIST, false, f.int)),
        ("a field's type is not its record's", |f| {
            let record = record_type(f);
            f.def(f.string, |b, f| {
                with_record(b, f, record, |b, r| {
                    node(b, Expr::Access { of: r, field: f.name }, f.string)
                })
            });
        }),
        ("an update's type is not its record's", |f| update(f, f.name, false, f.int)),
        ("an updated field's value does not fit it", |f| {
            let record = record_type(f);
            update(f, f.name, true, record);
        }),
    ];

    /// `let xs = [] in xs.field(::, index)`, of type `String`.
    fn field(f: &mut Fixture, index: u32) {
        let list_int = f.list(f.int);
        f.def(f.string, |b, f| {
            let xs = b.var(f.name, list_int, &[]);
            let nil = node(b, Expr::Con { tag: 0, args: Range::default() }, list_int);
            let get = node(b, Expr::Field { of: xs, tag: 1, index }, f.string);
            let_in(b, xs, nil, get)
        });
    }

    /// `(\x : Int -> x) arg`, of type `ty`, with a `String` argument if `bad_arg`.
    fn call(f: &mut Fixture, bad_arg: bool, ty: TypeId) {
        let int = f.int;
        let lam_ty = f.arrow(int, int);
        f.def(ty, |b, f| {
            let x = b.var(f.name, int, &[]);
            let params = b.list([x.0]);
            let body = local(b, x, int);
            let lam = node(b, Expr::Lam { params, body }, lam_ty);
            let arg = if bad_arg { str(b, f) } else { int_lit(b, f) };
            app(b, lam, &[arg], ty)
        });
    }

    /// `letrec g : Int -> var_result = (\x : Int -> 1) in 1`, the letrec of type `ty`.
    fn letrec(f: &mut Fixture, var_result: TypeId, ty: TypeId) {
        let (int, var_ty, lam_ty) = (f.int, f.arrow(f.int, var_result), f.arrow(f.int, f.int));
        f.def(ty, |b, f| {
            let g = b.var(f.name, var_ty, &[]);
            let x = b.var(f.name, int, &[]);
            let params = b.list([x.0]);
            let one = int_lit(b, f);
            let lam = node(b, Expr::Lam { params, body: one }, lam_ty);
            let binds = b.list([g.0, lam.0]);
            let body = int_lit(b, f);
            node(b, Expr::LetRec { binds, body }, ty)
        });
    }

    #[test]
    fn a_program_using_every_node_checks() {
        let mut f = Fixture::new();
        every_node(&mut f);
        assert_eq!(check(&f.core), Ok(()));
    }

    #[test]
    fn each_rule_broken_is_reported() {
        let mut missed = Vec::new();
        for &(message, build) in BROKEN {
            let mut f = Fixture::new();
            build(&mut f);
            let errors = check(&f.core).err().unwrap_or_default();
            if !errors.iter().any(|e| e.message.contains(message)) {
                missed.push(format!("{message}: {errors:?}"));
            }
        }
        assert!(missed.is_empty(), "{missed:#?}");
    }

    /// Monomorphic programs broken one B-I2 rule each, with the message expected.
    const POLYMORPHIC: &[Broken] = &[
        ("a polymorphic definition", |f| {
            let a = f.core.types.var();
            let d = f.def(a, |b, _| node(b, Expr::Fail, a));
            f.core.defs[d].quant.push(a);
        }),
        ("a polymorphic variable", |f| {
            let a = f.core.types.var();
            f.def(f.int, |b, f| {
                let v = b.var(f.name, a, &[a]);
                let (fail, one) = (node(b, Expr::Fail, a), int_lit(b, f));
                let_in(b, v, fail, one)
            });
        }),
        ("a type with a variable", |f| {
            let a = f.core.types.var();
            let list_a = f.list(a);
            let list_int = f.list(f.int);
            f.def(list_int, |b, _| node(b, Expr::Con { tag: 0, args: Range::default() }, list_a));
        }),
        ("an instantiation", |f| {
            let g = f.def(f.int, int_lit);
            f.def(f.int, |b, f| {
                let inst = b.list([f.int.0]);
                node(b, Expr::Global(g, inst), f.int)
            });
        }),
        ("a method", |f| {
            let method = crate::class::Method {
                name: f.name,
                class: crate::ClassId(0),
                index: 0,
                quant: Vec::new(),
                ty: f.int,
            };
            let m = f.core.methods.push(method);
            f.def(f.int, |b, f| node(b, Expr::Method(m, Range::default()), f.int));
        }),
        ("a primitive", |f| {
            let k = f.core.primitives.push("Basics.add".to_owned());
            f.def(f.int, |b, f| node(b, Expr::Primitive(k), f.int));
        }),
        ("unsupported code", |f| {
            f.def(f.int, |b, f| node(b, Expr::Unsupported(Reason::Error), f.int));
        }),
    ];

    #[test]
    fn each_polymorphic_part_is_reported_and_none_otherwise() {
        let mut f = Fixture::new();
        f.def(f.int, int_lit);
        assert_eq!(check_monomorphic(&f.core), Ok(()));
        let mut missed = Vec::new();
        for &(message, build) in POLYMORPHIC {
            let mut f = Fixture::new();
            build(&mut f);
            let errors = check_monomorphic(&f.core).err().unwrap_or_default();
            if !errors.iter().any(|e| e.message.contains(message)) {
                missed.push(format!("{message}: {errors:?}"));
            }
        }
        assert!(missed.is_empty(), "{missed:#?}");
    }
}
