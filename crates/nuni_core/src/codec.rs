//! The instances of `Codec`'s `Encode` and `Decode` that the compiler writes: for each set of
//! field names a record of the program has, for tuples and `()`, and for the custom types that
//! derive them. Each is a definition as an instance's in a module is, over the types of the
//! parts and the format, and made of calls of `Codec`'s functions:
//!
//! ```nuni
//! encode r to = endRecord (writeField False "b" r.b (writeField True "a" r.a (startRecord 2 to)))
//!
//! decode from =
//!     case field "a" from of
//!         Err why -> Err why
//!         Ok a -> case field "b" from of … -> Ok { a = a, b = b }
//! ```

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{ByteRange, NO_NAME, Range, Symbol};

use crate::class::{ClassId, Head, Instance};
use crate::ir::{Arm, Body, Core, Def, DefId, Expr, ExprId, Site, Test, VarId};
use crate::lower::{FALSE, TRUE};
use crate::types::{Type, TypeId, UnionId};

/// What the instances are written with.
pub(crate) struct Parts<'a> {
    /// The two classes.
    pub encode: ClassId,
    pub decode: ClassId,
    /// Where the instances of records and tuples are: in `Codec`.
    pub home: Site,
    /// `Codec`'s functions by name.
    pub functions: HashMap<&'static str, DefId>,
    /// The tuples of two and three.
    pub tuples: [UnionId; 2],
    /// The unions that derive one of the classes, and where they are.
    pub derived: Vec<(ClassId, UnionId, Site)>,
    /// A symbol's text.
    pub text: &'a dyn Fn(Symbol) -> &'a str,
}

/// `Codec`'s functions the instances call.
pub(crate) const FUNCTIONS: [&str; 19] = [
    "startRecord",
    "writeField",
    "endRecord",
    "startTuple",
    "writePart",
    "endTuple",
    "writeUnit",
    "writeTag",
    "startTag",
    "writeArgument",
    "endTag",
    "field",
    "isRecord",
    "part",
    "readUnit",
    "readTag",
    "bareTag",
    "argument",
    "noTag",
];

/// Adds the instances to the program.
pub(crate) fn add(core: &mut Core, parts: &Parts<'_>) {
    let mut shapes: Vec<Vec<Symbol>> = core
        .types
        .iter()
        .filter_map(|t| match t {
            Type::Record(names, types) if names.len() == types.len() => Some(names.to_vec()),
            _ => None,
        })
        .collect();
    shapes.sort_by(|a, b| {
        let text = |x: &[Symbol]| {
            let mut names: Vec<&str> = x.iter().map(|&s| (parts.text)(s)).collect();
            names.sort_unstable();
            names
        };
        text(a).cmp(&text(b))
    });
    shapes.dedup();
    for class in [parts.encode, parts.decode] {
        let encodes = class == parts.encode;
        for names in &shapes {
            let types: Vec<TypeId> = names.iter().map(|_| core.types.var()).collect();
            let ty = core.types.intern(Type::Record(names[..].into(), types[..].into()));
            // Fields go in the order of their names' text.
            let mut order: Vec<usize> = (0..names.len()).collect();
            order.sort_by_key(|&i| (parts.text)(names[i]));
            let d = Writer::new(core, parts, types, ty).record(names, &order, encodes);
            let instance = one(core, class, d);
            core.record_instances.insert((class, names[..].into()), instance);
        }
        for u in parts.tuples {
            let types: Vec<TypeId> =
                core.unions[u].params.iter().map(|_| core.types.var()).collect();
            let ty = core.types.intern(Type::Union(u, types[..].into()));
            let d = Writer::new(core, parts, types, ty).tuple(encodes);
            let instance = one(core, class, d);
            core.instances.insert((class, Head::Union(u)), instance);
        }
        let unit = core.types.intern(Type::Union(UnionId::UNIT, [].into()));
        let d = Writer::new(core, parts, Vec::new(), unit).unit(encodes);
        let instance = one(core, class, d);
        core.instances.insert((class, Head::Union(UnionId::UNIT)), instance);
    }
    for &(class, u, site) in &parts.derived {
        let quant = core.unions[u].params.clone();
        let ty = core.types.intern(Type::Union(u, quant[..].into()));
        let mut w = Writer::new(core, parts, quant, ty);
        w.site = Site { name: w.site.name, ..site };
        let d = w.union(u, class == parts.encode);
        let instance = one(core, class, d);
        core.instances.insert((class, Head::Union(u)), instance);
    }
}

/// The instance of `class` whose first method, `encode` or `decode`, is `d`.
fn one(core: &Core, class: ClassId, d: DefId) -> Instance {
    let mut methods = vec![None; core.classes[class].defaults.len()];
    methods[0] = Some(d);
    Instance { methods }
}

/// A definition being written.
struct Writer<'c, 'a> {
    core: &'c mut Core,
    parts: &'c Parts<'a>,
    site: Site,
    body: Body,
    /// The types of the parts of the value, then the format.
    quant: Vec<TypeId>,
    /// The type of the value.
    of: TypeId,
    /// The format: a `Writer` or a `Reader`.
    format: TypeId,
}

/// Where a definition of the compiler's is in the source: nowhere.
const AT: ByteRange = ByteRange { start: 0, end: 0 };

impl<'c, 'a> Writer<'c, 'a> {
    fn new(core: &'c mut Core, parts: &'c Parts<'a>, mut quant: Vec<TypeId>, of: TypeId) -> Self {
        let format = core.types.var();
        quant.push(format);
        Writer { core, parts, site: parts.home, body: Body::default(), quant, of, format }
    }

    /// The definition `\params -> body`, added to the program.
    fn done(mut self, params: &[VarId], body: ExprId) -> DefId {
        let types: Vec<TypeId> = params.iter().map(|&p| self.body.vars[p].ty).collect();
        let ty = self.core.types.arrows(&types, self.body.types[body]);
        let params = self.body.list(params.iter().map(|p| p.0));
        self.body.root = self.body.push(Expr::Lam { params, body }, ty, AT);
        let (site, quant, body) = (self.site, self.quant, self.body);
        self.core.defs.push(Def { site, rank: 0, quant, constrained: true, ty, body })
    }

    fn var(&mut self, ty: TypeId) -> VarId {
        self.body.var(NO_NAME, ty, &[])
    }

    fn local(&mut self, v: VarId) -> ExprId {
        let ty = self.body.vars[v].ty;
        self.body.push(Expr::Local(v, Range::default()), ty, AT)
    }

    fn int(&mut self, n: usize) -> ExprId {
        let ty = self.core.types.intern(Type::Int);
        self.body.push(Expr::Int(n as i64), ty, AT)
    }

    fn string(&mut self, text: &str) -> ExprId {
        let ty = self.core.types.intern(Type::String);
        let id = self.core.strings.push(text.as_bytes());
        self.body.push(Expr::Str(id), ty, AT)
    }

    fn bool(&mut self, b: bool) -> ExprId {
        let union = self.core.known.bool.expect("`Codec` uses `Bool`");
        let ty = self.core.types.intern(Type::Union(union, [].into()));
        let tag = if b { TRUE } else { FALSE };
        self.body.push(Expr::Con { tag, args: Range::default() }, ty, AT)
    }

    /// `Codec.name args…`, at `part`, the type of a part it is about, if it is about one.
    fn call(&mut self, name: &str, part: Option<TypeId>, args: &[ExprId]) -> ExprId {
        let d = self.parts.functions[name];
        let quant = self.core.defs[d].quant.clone();
        let ty = self.core.defs[d].ty;
        // Which quantifier is the format and which the part: found by the arguments' types.
        let mut map: HashMap<TypeId, TypeId> = HashMap::default();
        let mut rest = ty;
        for &arg in args {
            let Type::Fn([from, to]) = self.core.types[rest] else { unreachable!("{name}") };
            self.meet(from, self.body.types[arg], &mut map);
            rest = to;
        }
        for &q in &quant {
            map.entry(q).or_insert_with(|| part.expect("the only type no argument has"));
        }
        let pairs: Vec<(TypeId, TypeId)> = quant.iter().map(|q| (*q, map[q])).collect();
        let (whole, result) =
            (self.core.types.subst(ty, &pairs), self.core.types.subst(rest, &pairs));
        let inst = self.body.list(quant.iter().map(|q| map[q].0));
        let func = self.body.push(Expr::Global(d, inst), whole, AT);
        let args = self.body.list(args.iter().map(|a| a.0));
        self.body.push(Expr::App { func, args }, result, AT)
    }

    /// Matches a function's parameter `from` with the type `is` of its argument.
    fn meet(&self, from: TypeId, is: TypeId, map: &mut HashMap<TypeId, TypeId>) {
        match (&self.core.types[from], &self.core.types[is]) {
            (Type::Var { .. }, _) => {
                map.insert(from, is);
            }
            (a, b) => {
                for (&x, &y) in a.children().iter().zip(b.children()) {
                    self.meet(x, y, map);
                }
            }
        }
    }

    fn bind(&mut self, value: ExprId) -> VarId {
        self.var(self.body.types[value])
    }

    /// `let v = value in …` for each of `binds`, the first outermost.
    fn lets(&mut self, binds: Vec<(VarId, ExprId)>, mut body: ExprId) -> ExprId {
        for (var, value) in binds.into_iter().rev() {
            let ty = self.body.types[body];
            body = self.body.push(Expr::Let { var, value, body }, ty, AT);
        }
        body
    }

    /// `union`'s constructor `tag` of these arguments, at type `ty`.
    fn con(&mut self, ty: TypeId, tag: u32, args: &[ExprId]) -> ExprId {
        let args = self.body.list(args.iter().map(|a| a.0));
        self.body.push(Expr::Con { tag, args }, ty, AT)
    }

    fn field(&mut self, of: VarId, tag: u32, index: usize, ty: TypeId) -> ExprId {
        self.body.push(Expr::Field { of, tag, index: index as u32 }, ty, AT)
    }

    /// `Result Problem of`, given any `Result Problem _`.
    fn result(&mut self, like: TypeId) -> TypeId {
        let Type::Union(u, args) = self.core.types[like].clone() else { unreachable!("a result") };
        self.core.types.intern(Type::Union(u, [args[0], self.of].into()))
    }

    /// Runs each of `steps`, a `Result Problem _`, and the first `Err` is the result; if there is
    /// none, `Ok` of what `whole` makes of their values.
    fn each(
        &mut self,
        steps: Vec<ExprId>,
        whole: impl FnOnce(&mut Self, &[ExprId]) -> ExprId,
    ) -> ExprId {
        let ty = self.result(self.body.types[steps[0]]);
        let (vars, mut values) = (Vec::from_iter(steps.iter().map(|&s| self.bind(s))), Vec::new());
        for &v in &vars {
            let Type::Union(_, args) = &self.core.types[self.body.vars[v].ty] else {
                unreachable!("a result")
            };
            values.push(self.field(v, OK, 0, args[1]));
        }
        let all = whole(self, &values);
        let mut out = self.con(ty, OK, &[all]);
        for (v, step) in vars.into_iter().zip(steps).rev() {
            let Type::Union(_, args) = &self.core.types[self.body.vars[v].ty] else {
                unreachable!("a result")
            };
            let why = self.field(v, ERR, 0, args[0]);
            let bad = self.con(ty, ERR, &[why]);
            let arms = self.body.arm_list([
                Arm { test: Test::Tag(OK), body: out },
                Arm { test: Test::Tag(ERR), body: bad },
            ]);
            let one = self.body.push(Expr::Switch { on: v, arms }, ty, AT);
            out = self.body.push(Expr::Let { var: v, value: step, body: one }, ty, AT);
        }
        out
    }

    fn record(mut self, names: &[Symbol], order: &[usize], encodes: bool) -> DefId {
        let types = self.quant.clone();
        if encodes {
            let (value, to) = (self.var(self.of), self.var(self.format));
            let count = self.int(names.len());
            let last = self.local(to);
            let mut last = self.call("startRecord", None, &[count, last]);
            let mut binds = Vec::new();
            for (k, &i) in order.iter().enumerate() {
                let v = self.bind(last);
                binds.push((v, last));
                let first = self.bool(k == 0);
                let name = self.string((self.parts.text)(names[i]));
                let part = Expr::Access { of: value, field: names[i] };
                let part = self.body.push(part, types[i], AT);
                let so_far = self.local(v);
                last = self.call("writeField", None, &[first, name, part, so_far]);
            }
            let end = self.call("endRecord", None, &[last]);
            let body = self.lets(binds, end);
            return self.done(&[value, to], body);
        }
        let from = self.var(self.format);
        let mut steps = Vec::new();
        for &i in order {
            let name = self.string((self.parts.text)(names[i]));
            let r = self.local(from);
            steps.push(self.call("field", Some(types[i]), &[name, r]));
        }
        if steps.is_empty() {
            let r = self.local(from);
            steps.push(self.call("isRecord", None, &[r]));
        }
        let body = self.each(steps, |w, values| {
            // From the names' order to the type's.
            let mut args = vec![ExprId(0); names.len()];
            order.iter().zip(values).for_each(|(&i, &v)| args[i] = v);
            let args = w.body.list(args.iter().map(|a| a.0));
            w.body.push(Expr::Record { args }, w.of, AT)
        });
        self.done(&[from], body)
    }

    fn tuple(mut self, encodes: bool) -> DefId {
        let types = self.quant[..self.quant.len() - 1].to_vec();
        if encodes {
            let (value, to) = (self.var(self.of), self.var(self.format));
            let count = self.int(types.len());
            let so_far = self.local(to);
            let mut last = self.call("startTuple", None, &[count, so_far]);
            for (i, &ty) in types.iter().enumerate() {
                let first = self.bool(i == 0);
                let part = self.field(value, 0, i, ty);
                last = self.call("writePart", None, &[first, part, last]);
            }
            let body = self.call("endTuple", None, &[last]);
            return self.done(&[value, to], body);
        }
        let from = self.var(self.format);
        let mut steps = Vec::new();
        for (i, &ty) in types.iter().enumerate() {
            let (at, count, r) = (self.int(i), self.int(types.len()), self.local(from));
            steps.push(self.call("part", Some(ty), &[at, count, r]));
        }
        let body = self.each(steps, |w, values| w.con(w.of, 0, values));
        self.done(&[from], body)
    }

    fn unit(mut self, encodes: bool) -> DefId {
        let format = self.var(self.format);
        let to = self.local(format);
        if encodes {
            let value = self.var(self.of);
            let body = self.call("writeUnit", None, &[to]);
            return self.done(&[value, format], body);
        }
        let body = self.call("readUnit", None, &[to]);
        self.done(&[format], body)
    }

    fn union(mut self, u: UnionId, encodes: bool) -> DefId {
        let names = self.core.ctor_names[&u].clone();
        let ctors = self.core.unions[u].ctors.clone();
        if encodes {
            let (value, to) = (self.var(self.of), self.var(self.format));
            let mut arms = Vec::new();
            for (tag, (name, fields)) in names.iter().zip(&ctors).enumerate() {
                let tag = tag as u32;
                let (name, so_far) = (self.string(name), self.local(to));
                let body = if fields.is_empty() {
                    self.call("writeTag", None, &[name, so_far])
                } else {
                    let count = self.int(fields.len());
                    let mut last = self.call("startTag", None, &[name, count, so_far]);
                    for (i, &ty) in fields.iter().enumerate() {
                        let (at, count) = (self.int(i), self.int(fields.len()));
                        let part = self.field(value, tag, i, ty);
                        last = self.call("writeArgument", None, &[at, count, part, last]);
                    }
                    let count = self.int(fields.len());
                    self.call("endTag", None, &[count, last])
                };
                arms.push(Arm { test: Test::Tag(tag), body });
            }
            let arms = self.body.arm_list(arms);
            let body = self.body.push(Expr::Switch { on: value, arms }, self.format, AT);
            return self.done(&[value, to], body);
        }
        let from = self.var(self.format);
        let r = self.local(from);
        let read = self.call("readTag", None, &[r]);
        let tag = self.bind(read);
        let string = self.core.types.intern(Type::String);
        let found = self.field(tag, 0, 0, string);
        let name = self.bind(found);
        let mut arms = Vec::new();
        for (k, (text, fields)) in names.iter().zip(&ctors).enumerate() {
            let k = k as u32;
            let body = if fields.is_empty() {
                let t = self.local(tag);
                let step = self.call("bareTag", None, &[t]);
                self.each(vec![step], |w, _| w.con(w.of, k, &[]))
            } else {
                let mut steps = Vec::new();
                for (i, &ty) in fields.iter().enumerate() {
                    let (text, at) = (self.string(text), self.int(i));
                    let (count, t) = (self.int(fields.len()), self.local(tag));
                    steps.push(self.call("argument", Some(ty), &[text, at, count, t]));
                }
                self.each(steps, |w, values| w.con(w.of, k, values))
            };
            let test = Test::Str(self.core.strings.push(text.as_bytes()));
            arms.push(Arm { test, body });
        }
        let choices = names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
        let choices = self.string(&choices);
        let r = self.local(from);
        let none = self.call("noTag", Some(self.of), &[choices, r]);
        arms.push(Arm { test: Test::Default, body: none });
        let ty = self.body.types[none];
        let arms = self.body.arm_list(arms);
        let body = self.body.push(Expr::Switch { on: name, arms }, ty, AT);
        let body = self.lets(vec![(tag, read), (name, found)], body);
        self.done(&[from], body)
    }
}

/// `type Result error value = Ok value | Err error`: its tags. Its parameters are `[error, value]`.
const OK: u32 = 0;
const ERR: u32 = 1;
