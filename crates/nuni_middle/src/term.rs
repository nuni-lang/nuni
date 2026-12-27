//! Monomorphic Core as a tree, for the passes that rewrite it ([`crate::specialize`]): owned
//! nodes, and variables and join points numbered across the whole program, so code moves from
//! one definition to another unrenamed.
//!
//! The passes recurse on it, and code nests as deep as its source: they run on a thread with a
//! stack for that ([`deep`]).

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{ByteRange, IndexVec, Range, Symbol};
use nuni_core::{Arm, Body, Core, Def, DefId, Expr, ExprId, Prim, Site, StrId, Test, TypeId, VarId};

/// A variable of a [`Program`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub(crate) struct Var(pub u32);

/// A join point of a [`Program`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Label(pub u32);

/// A node, its type and the source it comes from.
#[derive(Clone, Debug)]
pub(crate) struct Term {
    pub kind: Kind,
    pub ty: TypeId,
    pub span: ByteRange,
}

/// The nodes of [`Expr`] a monomorphic program has.
#[derive(Clone, Debug)]
pub(crate) enum Kind {
    Int(i64),
    Float(u64),
    Char(u32),
    Str(StrId),
    Var(Var),
    Global(DefId),
    Prim(Prim),
    Con(u32, Vec<Term>),
    Field { of: Var, tag: u32, index: u32 },
    Record(Vec<Term>),
    Access { of: Var, field: Symbol },
    Update { of: Var, fields: Vec<(Symbol, Term)> },
    App(Box<Term>, Vec<Term>),
    Lam(Vec<Var>, Box<Term>),
    Let(Var, Box<Term>, Box<Term>),
    LetRec(Vec<(Var, Term)>, Box<Term>),
    Switch(Var, Vec<(Test, Term)>),
    /// `join label(params) = rhs in body`.
    Join { label: Label, params: Vec<Var>, rhs: Box<Term>, body: Box<Term> },
    Jump(Label, Vec<Term>),
    Fail,
}

/// A definition: a function of `params`, or with none, a value.
#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub site: Site,
    pub rank: u32,
    pub params: Vec<Var>,
    pub body: Term,
}

/// A whole program.
#[derive(Debug)]
pub(crate) struct Program {
    /// Everything but the definitions.
    pub core: Core,
    pub defs: IndexVec<DefId, Function>,
    /// Each variable's name and type.
    pub vars: Vec<(Symbol, TypeId)>,
    pub labels: u32,
}

impl Term {
    pub fn new(kind: Kind, ty: TypeId, span: ByteRange) -> Term {
        Term { kind, ty, span }
    }

    /// Whether evaluating it is reading a variable or making a constant.
    pub fn is_atom(&self) -> bool {
        matches!(
            self.kind,
            Kind::Int(_) | Kind::Float(_) | Kind::Char(_) | Kind::Str(_) | Kind::Var(_) | Kind::Global(_) | Kind::Prim(_)
        )
    }

    /// Calls `f` on each child.
    pub fn each_child<'t>(&'t self, mut f: impl FnMut(&'t Term)) {
        match &self.kind {
            Kind::Con(_, xs) | Kind::Record(xs) | Kind::Jump(_, xs) => xs.iter().for_each(f),
            Kind::Update { fields, .. } => fields.iter().for_each(|(_, x)| f(x)),
            Kind::App(g, xs) => {
                f(g);
                xs.iter().for_each(f);
            }
            Kind::Lam(_, body) => f(body),
            Kind::Let(_, value, body) => {
                f(value);
                f(body);
            }
            Kind::LetRec(binds, body) => {
                binds.iter().for_each(|(_, x)| f(x));
                f(body);
            }
            Kind::Switch(_, arms) => arms.iter().for_each(|(_, x)| f(x)),
            Kind::Join { rhs, body, .. } => {
                f(body);
                f(rhs);
            }
            _ => {}
        }
    }

    /// [`Term::each_child`], to change them.
    pub fn each_child_mut(&mut self, mut f: impl FnMut(&mut Term)) {
        match &mut self.kind {
            Kind::Con(_, xs) | Kind::Record(xs) | Kind::Jump(_, xs) => xs.iter_mut().for_each(f),
            Kind::Update { fields, .. } => fields.iter_mut().for_each(|(_, x)| f(x)),
            Kind::App(g, xs) => {
                f(g);
                xs.iter_mut().for_each(f);
            }
            Kind::Lam(_, body) => f(body),
            Kind::Let(_, value, body) => {
                f(value);
                f(body);
            }
            Kind::LetRec(binds, body) => {
                binds.iter_mut().for_each(|(_, x)| f(x));
                f(body);
            }
            Kind::Switch(_, arms) => arms.iter_mut().for_each(|(_, x)| f(x)),
            Kind::Join { rhs, body, .. } => {
                f(body);
                f(rhs);
            }
            _ => {}
        }
    }

    /// Calls `used` on every use of a variable in it, and `bound` on every variable it binds.
    pub fn each_var(&self, used: &mut impl FnMut(Var), bound: &mut impl FnMut(Var)) {
        match &self.kind {
            Kind::Var(v) | Kind::Field { of: v, .. } | Kind::Access { of: v, .. } | Kind::Update { of: v, .. } | Kind::Switch(v, _) => used(*v),
            Kind::Lam(params, _) | Kind::Join { params, .. } => params.iter().for_each(|&p| bound(p)),
            Kind::Let(v, ..) => bound(*v),
            Kind::LetRec(binds, _) => binds.iter().for_each(|&(v, _)| bound(v)),
            _ => {}
        }
        self.each_child(|x| x.each_var(used, bound));
    }

    /// Puts `to` wherever it uses `from`.
    pub fn rename(&mut self, from: Var, to: Var) {
        if let Kind::Var(v) | Kind::Field { of: v, .. } | Kind::Access { of: v, .. } | Kind::Update { of: v, .. } | Kind::Switch(v, _) =
            &mut self.kind
            && *v == from
        {
            *v = to;
        }
        self.each_child_mut(|x| x.rename(from, to));
    }

    /// The variables it uses but does not bind, each once, in the order of their first use.
    pub fn free_vars(&self) -> Vec<Var> {
        let (mut uses, mut bound) = (Vec::new(), nuni_base::hash::FxHashSet::default());
        self.each_var(&mut |v| uses.push(v), &mut |v| {
            bound.insert(v);
        });
        let mut seen = bound;
        uses.retain(|&v| seen.insert(v));
        uses
    }

    /// Whether it has at most `limit` nodes, found in that many steps.
    pub fn fits(&self, limit: usize) -> bool {
        fn count(t: &Term, left: &mut usize) {
            if *left > 0 {
                *left -= 1;
                t.each_child(|x| count(x, left));
            }
        }
        let mut left = limit + 1;
        count(self, &mut left);
        left > 0
    }

    /// Its nodes.
    pub fn size(&self) -> usize {
        let mut n = 1;
        self.each_child(|x| n += x.size());
        n
    }
}

impl Program {
    /// The tree of `core`, a monomorphic program.
    pub fn new(core: &Core) -> Program {
        let mut program = Program { core: core.without_defs(), defs: IndexVec::new(), vars: Vec::new(), labels: 0 };
        for def in core.defs.iter() {
            let body = &def.body;
            let first = program.vars.len() as u32;
            program.vars.extend(body.vars.iter().map(|v| (v.name, v.ty)));
            let mut reader = Reader { body, first, labels: HashMap::default(), next: &mut program.labels };
            let root = reader.read(body.root);
            let (params, body) = match root.kind {
                Kind::Lam(params, body) => (params, *body),
                _ => (Vec::new(), root),
            };
            program.defs.push(Function { site: def.site, rank: def.rank, params, body });
        }
        program
    }

    pub fn var(&mut self, name: Symbol, ty: TypeId) -> Var {
        self.vars.push((name, ty));
        Var(self.vars.len() as u32 - 1)
    }

    pub fn label(&mut self) -> Label {
        self.labels += 1;
        Label(self.labels - 1)
    }

    /// A new variable named and typed as `like`.
    pub fn fresh(&mut self, like: Var) -> Var {
        let (name, ty) = self.vars[like.0 as usize];
        self.var(name, ty)
    }

    /// The parameters and body of `d`, every variable and join point they bind new.
    pub fn copy(&mut self, d: DefId) -> (Vec<Var>, Term) {
        let (params, mut body) = (self.defs[d].params.clone(), self.defs[d].body.clone());
        let mut vars = HashMap::default();
        let params = params.into_iter().map(|p| self.renewed(p, &mut vars)).collect();
        self.renew(&mut body, &mut vars, &mut HashMap::default());
        (params, body)
    }

    /// `t` once more: every variable and join point it binds new.
    pub fn again(&mut self, t: &Term) -> Term {
        let mut t = t.clone();
        self.renew(&mut t, &mut HashMap::default(), &mut HashMap::default());
        t
    }

    fn renewed(&mut self, v: Var, vars: &mut HashMap<Var, Var>) -> Var {
        let new = self.fresh(v);
        vars.insert(v, new);
        new
    }

    /// Gives what `t` binds new names, and its uses of what `vars` and `labels` name theirs.
    fn renew(&mut self, t: &mut Term, vars: &mut HashMap<Var, Var>, labels: &mut HashMap<Label, Label>) {
        match &mut t.kind {
            Kind::Var(v) | Kind::Field { of: v, .. } | Kind::Access { of: v, .. } | Kind::Update { of: v, .. } | Kind::Switch(v, _) => {
                *v = vars.get(v).copied().unwrap_or(*v);
            }
            Kind::Lam(params, _) => params.iter_mut().for_each(|p| *p = self.renewed(*p, vars)),
            Kind::Let(v, ..) => *v = self.renewed(*v, vars),
            Kind::LetRec(binds, _) => binds.iter_mut().for_each(|(v, _)| *v = self.renewed(*v, vars)),
            Kind::Join { label, params, .. } => {
                let new = self.label();
                labels.insert(*label, new);
                *label = new;
                params.iter_mut().for_each(|p| *p = self.renewed(*p, vars));
            }
            Kind::Jump(label, _) => *label = labels.get(label).copied().unwrap_or(*label),
            _ => {}
        }
        t.each_child_mut(|x| self.renew(x, vars, labels));
    }

    /// The type of `v`.
    pub fn type_of(&self, v: Var) -> TypeId {
        self.vars[v.0 as usize].1
    }

    /// The type of a function of `params` returning `result`.
    pub fn function_type(&mut self, params: &[Var], result: TypeId) -> TypeId {
        let params: Vec<TypeId> = params.iter().map(|&p| self.type_of(p)).collect();
        self.core.types.arrows(&params, result)
    }

    /// The program as Core.
    pub fn core(mut self) -> Core {
        let defs = std::mem::take(&mut self.defs);
        for f in defs.iter() {
            let ty = self.function_type(&f.params, f.body.ty);
            let mut writer = Writer { program: &self, body: Body::default(), vars: HashMap::default(), labels: HashMap::default() };
            let span = f.body.span;
            let root = if f.params.is_empty() {
                writer.write(&f.body)
            } else {
                writer.lambda(&f.params, &f.body, ty, span)
            };
            let mut body = writer.body;
            body.root = root;
            let def = Def { site: f.site, rank: f.rank, quant: Vec::new(), constrained: false, ty, body };
            self.core.defs.push(def);
        }
        self.core
    }
}

/// Reads one definition's body.
struct Reader<'a> {
    body: &'a Body,
    /// The program's number of the body's first variable.
    first: u32,
    labels: HashMap<ExprId, Label>,
    next: &'a mut u32,
}

impl Reader<'_> {
    fn var(&self, v: VarId) -> Var {
        Var(self.first + v.0)
    }

    fn read(&mut self, e: ExprId) -> Term {
        let b = self.body;
        let kind = match b.exprs[e] {
            Expr::Int(n) => Kind::Int(n),
            Expr::Float(x) => Kind::Float(x),
            Expr::Char(c) => Kind::Char(c),
            Expr::Str(s) => Kind::Str(s),
            Expr::Local(v, _) => Kind::Var(self.var(v)),
            Expr::Global(d, _) => Kind::Global(d),
            Expr::Prim(p) => Kind::Prim(p),
            Expr::Con { tag, args } => Kind::Con(tag, self.all(args)),
            Expr::Field { of, tag, index } => Kind::Field { of: self.var(of), tag, index },
            Expr::Record { args } => Kind::Record(self.all(args)),
            Expr::Access { of, field } => Kind::Access { of: self.var(of), field },
            Expr::Update { of, fields } => {
                let pairs: Vec<(Symbol, ExprId)> = b.pairs(fields).collect();
                let fields = pairs.into_iter().map(|(f, x)| (f, self.read(x))).collect();
                Kind::Update { of: self.var(of), fields }
            }
            Expr::App { func, args } => Kind::App(Box::new(self.read(func)), self.all(args)),
            Expr::Lam { params, body } => {
                let params = b.ids(params).map(|p| self.var(p)).collect();
                Kind::Lam(params, Box::new(self.read(body)))
            }
            Expr::Let { var, value, body } => {
                Kind::Let(self.var(var), Box::new(self.read(value)), Box::new(self.read(body)))
            }
            Expr::LetRec { binds, body } => {
                let pairs: Vec<(VarId, ExprId)> = b.pairs(binds).collect();
                let binds = pairs.into_iter().map(|(v, x)| (self.var(v), self.read(x))).collect();
                Kind::LetRec(binds, Box::new(self.read(body)))
            }
            Expr::Switch { on, arms } => {
                let arms = b.arms(arms).iter().map(|a| (a.test, self.read(a.body))).collect();
                Kind::Switch(self.var(on), arms)
            }
            Expr::Join { params, rhs, body } => {
                let label = Label(*self.next);
                *self.next += 1;
                self.labels.insert(e, label);
                let params = b.ids(params).map(|p| self.var(p)).collect();
                let body = Box::new(self.read(body));
                Kind::Join { label, params, rhs: Box::new(self.read(rhs)), body }
            }
            Expr::Jump { to, args } => Kind::Jump(self.labels[&to], self.all(args)),
            Expr::Fail => Kind::Fail,
            Expr::Method(..) | Expr::Primitive(_) | Expr::Unsupported(_) => {
                unreachable!("a monomorphic program has none")
            }
        };
        Term::new(kind, b.types[e], b.spans[e])
    }

    fn all(&mut self, args: Range<ExprId>) -> Vec<Term> {
        let args: Vec<ExprId> = self.body.ids(args).collect();
        args.into_iter().map(|a| self.read(a)).collect()
    }
}

/// Writes one definition's body.
struct Writer<'a> {
    program: &'a Program,
    body: Body,
    vars: HashMap<Var, VarId>,
    labels: HashMap<Label, ExprId>,
}

impl Writer<'_> {
    fn bind(&mut self, v: Var) -> VarId {
        let (name, ty) = self.program.vars[v.0 as usize];
        let id = self.body.var(name, ty, &[]);
        let before = self.vars.insert(v, id);
        debug_assert!(before.is_none(), "a variable is bound once");
        id
    }

    fn lambda(&mut self, params: &[Var], body: &Term, ty: TypeId, span: ByteRange) -> ExprId {
        let params: Vec<u32> = params.iter().map(|&p| self.bind(p).0).collect();
        let body = self.write(body);
        let params = self.body.list(params);
        self.body.push(Expr::Lam { params, body }, ty, span)
    }

    fn all(&mut self, args: &[Term]) -> Range<ExprId> {
        let args: Vec<u32> = args.iter().map(|a| self.write(a).0).collect();
        self.body.list(args)
    }

    fn write(&mut self, t: &Term) -> ExprId {
        let expr = match &t.kind {
            Kind::Int(n) => Expr::Int(*n),
            Kind::Float(x) => Expr::Float(*x),
            Kind::Char(c) => Expr::Char(*c),
            Kind::Str(s) => Expr::Str(*s),
            Kind::Var(v) => Expr::Local(self.vars[v], Range::default()),
            Kind::Global(d) => Expr::Global(*d, Range::default()),
            Kind::Prim(p) => Expr::Prim(*p),
            Kind::Con(tag, args) => Expr::Con { tag: *tag, args: self.all(args) },
            Kind::Field { of, tag, index } => {
                Expr::Field { of: self.vars[of], tag: *tag, index: *index }
            }
            Kind::Record(args) => Expr::Record { args: self.all(args) },
            Kind::Access { of, field } => Expr::Access { of: self.vars[of], field: *field },
            Kind::Update { of, fields } => {
                let pairs: Vec<u32> =
                    fields.iter().flat_map(|(f, x)| [f.as_u32(), self.write(x).0]).collect();
                Expr::Update { of: self.vars[of], fields: self.body.list(pairs) }
            }
            Kind::App(func, args) => {
                let func = self.write(func);
                Expr::App { func, args: self.all(args) }
            }
            Kind::Lam(params, body) => return self.lambda(params, body, t.ty, t.span),
            Kind::Let(v, value, body) => {
                let value = self.write(value);
                let var = self.bind(*v);
                Expr::Let { var, value, body: self.write(body) }
            }
            Kind::LetRec(binds, body) => {
                let vars: Vec<VarId> = binds.iter().map(|&(v, _)| self.bind(v)).collect();
                let pairs: Vec<u32> =
                    vars.iter().zip(binds).flat_map(|(v, (_, x))| [v.0, self.write(x).0]).collect();
                Expr::LetRec { binds: self.body.list(pairs), body: self.write(body) }
            }
            Kind::Switch(on, arms) => {
                let on = self.vars[on];
                let arms: Vec<Arm> =
                    arms.iter().map(|(test, x)| Arm { test: *test, body: self.write(x) }).collect();
                Expr::Switch { on, arms: self.body.arm_list(arms) }
            }
            Kind::Join { label, params, rhs, body } => {
                let at = self.body.push(Expr::Fail, t.ty, t.span);
                self.labels.insert(*label, at);
                let body = self.write(body);
                let params: Vec<u32> = params.iter().map(|&p| self.bind(p).0).collect();
                let rhs = self.write(rhs);
                self.body.exprs[at] = Expr::Join { params: self.body.list(params), rhs, body };
                return at;
            }
            Kind::Jump(label, args) => {
                Expr::Jump { to: self.labels[label], args: self.all(args) }
            }
            Kind::Fail => Expr::Fail,
        };
        self.body.push(expr, t.ty, t.span)
    }
}

/// The stack [`deep`] gives: address space, of which a program touches what its nesting needs.
const STACK: usize = 16 << 30;

/// `run`'s result, on a thread whose stack holds a recursion as deep as any source nests. Linux grants no more at
/// once than the memory of the machine, so with less than [`STACK`] it is the most that halving finds.
pub(crate) fn deep<T: Send>(run: impl FnOnce() -> T + Send) -> T {
    let mut run = Some(run);
    let mut stack = STACK;
    loop {
        let done = std::thread::scope(|s| {
            let thread = std::thread::Builder::new()
                .stack_size(stack)
                .spawn_scoped(s, || run.take().expect("no thread before had it")());
            match thread {
                Ok(thread) => Some(thread.join().unwrap_or_else(|e| std::panic::resume_unwind(e))),
                Err(_) if stack > nuni_base::STACK_SIZE => None,
                Err(e) => panic!("a thread: {e:?}"),
            }
        });
        if let Some(done) = done {
            return done;
        }
        stack /= 2;
    }
}
