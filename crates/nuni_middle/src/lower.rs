//! Monomorphic Core to Low (`language.md`, *Closures*): closure conversion, lambda
//! lifting, A-normal form, slot maps and self tail calls.
//!
//! - **Functions.** A top-level definition whose value is a lambda is a function; any other
//!   is a [`Global`], computed by a function of no parameters in [`nuni_core::reach`]'s order. A
//!   lambda anywhere else becomes a function whose first parameters are the variables it
//!   captures, and a closure holding them (erased closures). A local recursive group is
//!   lambda-lifted (Johnsson, "Lambda Lifting", FPCA 1985): each member a function taking the
//!   group's captures first, so a known call passes them as arguments and no closure ever
//!   holds itself. A variable bound to a literal is never captured: its uses are the literal.
//! - **A-normal form** (Flanagan, Sabry, Duba and Felleisen, PLDI 1993). Each operand is
//!   an atom; a `case` or join point whose value is needed, not returned, gets a join block
//!   taking it (Maurer et al., PLDI 2017). Core's join points are blocks with parameters.
//!   Bodies nest arbitrarily deep, so each is lowered from an explicit stack of tasks.
//! - **Calls.** A call of a known function with as many arguments as it takes is a direct
//!   call, and in tail position a call of the function itself is a jump to its entry; too
//!   many arguments apply its result to the rest, too few apply a closure of it. Any other
//!   call is an `Apply` the runtime resolves.
//! - **Values.** A value is as many atoms as its type has parts ([`nuni_core::shape`]): a small
//!   record or tuple is its fields, and a small union its tag and fields, in variables,
//!   parameters, results and inside objects. A closure's result or top-level value must fit in one
//!   word, so a multipart value is *packed* into an object. A generated function packs
//!   each union according to its tag.
//! - **Objects.** A constructor's or wide record's parts are stored pointer-like first, as a
//!   closure's captures are, so a header's count of pointers is a prefix. A record is
//!   constructor 0 of its fields; an update reads the fields it keeps and builds a new one. A constructor of literals
//!   and constants is a constant: static data, no code, so a list literal of a million
//!   numbers costs the C compiler nothing.
//!
//! An object past its header's widths is a `Backend` limit.

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{
    ByteRange, Diagnostic, IndexVec, Interner, NO_NAME, Phase, Range, Span, Symbol, codes,
};
use nuni_core::layout::{MAX_CTORS, MAX_POINTERS};
use nuni_core::{Object, Shapes};
use nuni_core::{
    Arm, Body, Core, DefId, Expr, ExprId, Layout, LayoutError, LayoutId, Prim, PrimType, Site, TRUE, Test,
    Type, TypeId, UnionId, VarId as CoreVar, reach,
};

use nuni_low::{
    Atom, Block, BlockId, Cell, Const, ConstKind, End, Func, FuncId, Global, Low, Op, Place, Shape, Stmt, Top, Var,
    VarId,
};

/// The Low program of monomorphic `core` whose roots are `roots`; or the `Backend`
/// diagnostics of what it cannot hold. `names` resolves the program's symbols, for messages.
/// Debug builds check the result (B-I3).
pub fn lower(core: &Core, roots: &[DefId], names: &Interner) -> Result<Low, Vec<Diagnostic>> {
    let mut l = Lowering::new(core, names);
    let reached = reach(core, roots);
    let order = reached.order;
    for &d in &order {
        l.declare(d, reached.recursive[d]);
    }
    l.low.roots = roots.iter().map(|&r| l.root(r)).collect();
    for &d in &order {
        l.define(d);
    }
    if l.diagnostics.is_empty() {
        #[cfg(debug_assertions)]
        if let Err(e) = nuni_low::check(&l.low) {
            panic!("Low lowering broke B-I3: {:?}", &e[..e.len().min(3)]);
        }
        Ok(l.low)
    } else {
        l.diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        Err(l.diagnostics)
    }
}

/// The program being built.
struct Lowering<'c> {
    core: &'c Core,
    names: &'c Interner,
    low: Low,
    /// What each reached definition is.
    defs: IndexVec<DefId, Option<Known>>,
    /// The function of each primitive used as a value, by its type.
    wrappers: HashMap<(Prim, TypeId), FuncId>,
    diagnostics: Vec<Diagnostic>,
    ptr: LayoutId,
    /// The function packing the results of each function of several that is made a closure of.
    packers: HashMap<FuncId, FuncId>,
    /// The functions that pack and unpack the values of each flat sum.
    sums: HashMap<(TypeId, bool), FuncId>,
    shapes: Shapes<'c>,
    /// The types checked against the header's widths.
    checked: HashSet<TypeId>,
}

impl<'c> Lowering<'c> {
    fn new(core: &'c Core, names: &'c Interner) -> Self {
        let mut low = Low { strings: core.strings.clone(), ..Low::default() };
        let ptr = low.layouts.intern(Layout::Ptr);
        Lowering {
            core,
            names,
            low,
            defs: core.defs.iter().map(|_| None).collect(),
            wrappers: HashMap::default(),
            diagnostics: Vec::new(),
            ptr,
            packers: HashMap::default(),
            sums: HashMap::default(),
            shapes: Shapes::new(core),
            checked: HashSet::default(),
        }
    }

    /// What the elements of list `t` are like in its blocks.
    fn cell(&mut self, t: TypeId) -> Cell {
        let cell = self.shapes.cell(t);
        Cell { width: cell.layouts.len() as u32, pointers: cell.pointers }
    }

    /// The only constructor with fields of union type `t`, if it has one alone.
    fn lone(&self, t: TypeId) -> Option<u32> {
        let Type::Union(u, _) = self.core.types[t] else { return None };
        let ctors = &self.core.unions[u].ctors;
        let mut held = (0..).zip(ctors).filter(|(_, fields)| !fields.is_empty());
        let (tag, _) = held.next()?;
        held.next().is_none().then_some(tag)
    }

    /// Where the parts of field `k` of constructor `tag` of `t`, or of record `t`, are in its
    /// object, each with its layout.
    fn places(&mut self, t: TypeId, tag: u32, k: usize) -> Vec<(Place, LayoutId)> {
        let object = self.shapes.object(t, tag);
        let shape = Shape { tag, fields: object.layouts.len() as u32, pointers: object.pointers };
        let sure = match self.core.types[t] {
            Type::Union(u, _) => self.core.unions[u].ctors.len() == 1,
            _ => true,
        };
        let place = |&slot: &u32| {
            (Place { slot, shape, sure }, self.low.layouts.intern(object.layouts[slot as usize]))
        };
        object.fields[k].iter().map(place).collect()
    }

    /// Where the parts of constructor `tag` of flat `t` are among its own, and in its packed
    /// object.
    fn packed(&mut self, t: TypeId, tag: u32) -> Vec<(usize, Place, LayoutId)> {
        if self.shapes.is_list(t) {
            let place = |slot| Place { slot, shape: Shape { tag: 0, fields: 2, pointers: 1 }, sure: false };
            return vec![(0, place(0), self.ptr), (1, place(1), self.low.layouts.intern(Layout::Int))];
        }
        let flat = self.shapes.flat(t).expect("a flat type");
        let mut all = Vec::new();
        for (k, parts) in flat.ctors[tag as usize].iter().enumerate() {
            let places = self.places(t, tag, k);
            all.extend(parts.iter().zip(places).map(|(&i, (place, l))| (i, place, l)));
        }
        all.sort_by_key(|&(i, ..)| i);
        all
    }

    /// How one word holds a value of `t`: as it is if it is one part, packed otherwise.
    fn word(&mut self, t: TypeId, d: DefId, span: ByteRange) -> LayoutId {
        match self.layouts(t, d, span)[..] {
            [one] => one,
            _ => self.ptr,
        }
    }

    /// Makes definition `d` a function, a global, or an alias of a function or primitive (a
    /// definition whose body is one), its code still to be built. A forward reference
    /// inside a recursive group stays a global if its target is not known yet.
    fn declare(&mut self, d: DefId, recursive: bool) {
        let def = &self.core.defs[d];
        let (body, site) = (&def.body, def.site);
        let known = match body.exprs[body.root] {
            Expr::Lam { params, body: code } => {
                let params = self.params(d, body, body.ids(params), body.root);
                let ret = self.layouts(body.types[code], d, body.spans[code]);
                Known::Top(Top::Func(self.skeleton(site, 0, params, ret)))
            }
            Expr::Prim(p) => Known::Prim(p),
            Expr::Global(g, _)
                if matches!(self.defs[g], Some(Known::Prim(_) | Known::Top(Top::Func(_)))) =>
            {
                self.defs[g].expect("matched")
            }
            _ => {
                let layout = self.word(def.ty, d, def.site.span);
                let init = self.skeleton(site, 0, Vec::new(), vec![layout]);
                Known::Top(Top::Global(self.low.globals.push(Global { site, layout, init, recursive })))
            }
        };
        self.defs[d] = Some(known);
    }

    /// What root `r` is: an alias of a primitive is the primitive's function.
    fn root(&mut self, r: DefId) -> Top {
        match self.defs[r].expect("a root reaches itself") {
            Known::Top(top) => top,
            Known::Prim(p) => {
                let def = &self.core.defs[r];
                Top::Func(self.wrapper(p, def.ty, r, def.site.span))
            }
        }
    }

    /// Builds the code of definition `d` and of every function its body holds.
    fn define(&mut self, d: DefId) {
        let body = &self.core.defs[d].body;
        let (func, code, args, packed) = match (self.defs[d], body.exprs[body.root]) {
            (Some(Known::Top(Top::Func(f))), Expr::Lam { params, body: code }) => (f, code, params, false),
            (Some(Known::Top(Top::Global(g))), _) => {
                (self.low.globals[g].init, body.root, Range::default(), true)
            }
            _ => return, // An alias has no code of its own.
        };
        let mut env = Env { bindings: vec![Binding::Unset; body.vars.len()], groups: Vec::new() };
        let mut jobs = vec![Job { func, code, args, captured: Vec::new(), packed }];
        while let Some(job) = jobs.pop() {
            Builder::new(self, d, &mut env, &mut jobs, job.func).run(job);
        }
    }

    /// A function of entry parameters `params`, the first `captured` of them its captures,
    /// returning `ret`; its blocks still to be built.
    fn skeleton(
        &mut self,
        site: Site,
        captured: usize,
        params: Vec<Var>,
        ret: Vec<LayoutId>,
    ) -> FuncId {
        let vars: IndexVec<VarId, Var> = params.into_iter().collect();
        let entry = Block {
            params: Range::new(0, vars.len() as u32),
            stmts: Range::default(),
            end: End::Return(Range::default()),
            scope: None,
        };
        self.low.funcs.push(Func {
            site,
            captured: captured as u32,
            borrowed: Vec::new(),
            tokens: 0,
            ret,
            params: vars.iter_enumerated().map(|(v, _)| v).collect(),
            vars,
            blocks: [entry].into_iter().collect(),
            stmts: Vec::new(),
            atoms: Vec::new(),
            arms: Vec::new(),
        })
    }

    /// The variables of Core parameters `params` of `body`, in definition `d`, at `at`: one per
    /// part.
    fn params(
        &mut self,
        d: DefId,
        body: &Body,
        params: impl Iterator<Item = CoreVar>,
        at: ExprId,
    ) -> Vec<Var> {
        let mut vars = Vec::new();
        for p in params {
            let b = body.vars[p];
            let layouts = self.layouts(b.ty, d, body.spans[at]);
            vars.extend(layouts.into_iter().map(|layout| Var { name: b.name, layout }));
        }
        vars
    }

    /// The layouts of the parts of a value of `t`, needed in definition `d` at `span`; a limit,
    /// once per type, if its objects are past a header's widths.
    fn layouts(&mut self, t: TypeId, d: DefId, span: ByteRange) -> Vec<LayoutId> {
        if self.checked.insert(t)
            && let Err(error) = self.shapes.check(t)
        {
            let core = self.core;
            let union = |u: UnionId| core.unions[u].name.map(|n| self.names.resolve(n));
            let message = match error {
                LayoutError::Constructors(u) => format!(
                    "`{}` has more than {MAX_CTORS} constructors, more than a heap object's \
                     8-bit tag tells apart",
                    union(u).expect("a tuple has one constructor")
                ),
                LayoutError::Fields(..) | LayoutError::Record => {
                    let holder = match error {
                        LayoutError::Fields(u, _) => match union(u) {
                            None => format!("a tuple of {} parts", core.unions[u].params.len()),
                            Some(name) => format!("a constructor of `{name}`"),
                        },
                        _ => "a record".to_owned(),
                    };
                    format!(
                        "{holder} holds more than {MAX_POINTERS} values by pointer, more than a \
                         heap object's 8-bit count holds"
                    )
                }
            };
            self.limit(d, span, message);
        }
        self.shapes.parts(t).iter().map(|&l| self.low.layouts.intern(l)).collect()
    }

    /// Reports `message`, a header width's limit, at `span` of definition `d`.
    fn limit(&mut self, d: DefId, span: ByteRange, message: String) {
        let span = Span::new(self.core.defs[d].site.file, span.start, span.end);
        self.diagnostics.push(Diagnostic::limit(
            Phase::Backend,
            codes::HEADER_LIMIT,
            span,
            message,
        ));
    }

    /// The argument types of primitive `p` at type `ty`, as many as it takes, and its result
    /// type after them.
    fn prim_types(&self, p: Prim, ty: TypeId) -> (Vec<TypeId>, TypeId) {
        let mut args = Vec::new();
        let mut t = ty;
        for _ in p.info().params {
            let Type::Fn([a, r]) = self.core.types[t] else { unreachable!("a primitive's type") };
            args.push(a);
            t = r;
        }
        (args, t)
    }

    /// The function of primitive `p` at type `ty`, for its use as a value in definition `d`. Its
    /// result is one word, as a closure's is.
    fn wrapper(&mut self, p: Prim, ty: TypeId, d: DefId, span: ByteRange) -> FuncId {
        if let Some(&f) = self.wrappers.get(&(p, ty)) {
            return f;
        }
        let (types, result) = self.prim_types(p, ty);
        let args: Vec<Vec<LayoutId>> = types.iter().map(|&a| self.layouts(a, d, span)).collect();
        let ret = self.word(result, d, span);
        let site = Site { span, ..self.core.defs[d].site };
        let params = args.iter().flatten().map(|&layout| Var { name: NO_NAME, layout }).collect();
        let f = self.skeleton(site, 0, params, vec![ret]);
        let mut parts = self.low.funcs[f].params.clone().into_iter().map(Atom::Var);
        let values: Vec<Vec<Atom>> =
            args.iter().map(|arg| parts.by_ref().take(arg.len()).collect()).collect();
        if let Some(parts) = self.placed(f, p, &values, types[0]) {
            let Atom::Var(x) = self.pack(f, &parts, result) else { unreachable!("made of variables") };
            self.finish(f, x);
            self.wrappers.insert((p, ty), f);
            return f;
        }
        let atoms = self.operands(f, p, &values, &types);
        let int = self.low.layouts.intern(Layout::Int);
        let func = &mut self.low.funcs[f];
        let args = Range::push(&mut func.atoms, atoms);
        let op = Op::Prim(p, args);
        let mut x = func.bind(op, ret);
        if let (true, Atom::Var(first)) = (op.lists(), x) {
            let at = func.bind(Op::Result(first, 1), int);
            x = self.pack(f, &[x, at], result);
        }
        let Atom::Var(x) = x else { unreachable!("made of a variable") };
        self.finish(f, x);
        self.wrappers.insert((p, ty), f);
        f
    }

    /// The value, by its parts, of primitive `p` on `values`, made in `f` after its statements so
    /// far, if `p` reads or writes a place of its first operand, a list of `t`.
    fn placed(&mut self, f: FuncId, p: Prim, values: &[Vec<Atom>], t: TypeId) -> Option<Vec<Atom>> {
        if !matches!(p, Prim::ListGet | Prim::ListSet | Prim::ListHollow | Prim::ListPush | Prim::ListAppend) {
            return None;
        }
        let (object, cell) = (self.shapes.cell(t), self.cell(t));
        let layouts: Vec<LayoutId> = object.layouts.iter().map(|&l| self.low.layouts.intern(l)).collect();
        let int = self.low.layouts.intern(Layout::Int);
        let ptr = self.ptr;
        let func = &mut self.low.funcs[f];
        let mut args: Vec<Atom> = values[0].clone();
        let op = if p == Prim::ListGet {
            Op::Seek(args[0], args[1], values[1][0])
        } else if p == Prim::ListAppend {
            args.extend_from_slice(&values[1]);
            Op::Append(cell, Range::push(&mut func.atoms, args))
        } else {
            if p != Prim::ListPush {
                args.extend_from_slice(&values[1]);
            }
            if p == Prim::ListHollow {
                args.extend(object.layouts.iter().map(|&l| hole(l)));
            } else {
                args.extend(words(&object, values.last().expect("an element")));
            }
            let args = Range::push(&mut func.atoms, args);
            if p == Prim::ListPush { Op::Push(cell, args) } else { Op::Set(cell, args) }
        };
        let block = func.bind(op, ptr);
        let Atom::Var(first) = block else { unreachable!("a variable") };
        let at = func.bind(Op::Result(first, 1), int);
        if p != Prim::ListGet {
            return Some(vec![block, at]);
        }
        let item = |&slot: &u32| func.bind(Op::Item { block, at, slot, cell }, layouts[slot as usize]);
        Some(object.fields[0].iter().map(item).collect())
    }

    /// The operands of primitive `p` on `values`, arguments of `types`, made in `f`.
    fn operands(&mut self, f: FuncId, p: Prim, values: &[Vec<Atom>], types: &[TypeId]) -> Vec<Atom> {
        let mut atoms = Vec::new();
        for ((value, &t), param) in values.iter().zip(types).zip(p.info().params) {
            if param.is_list() {
                atoms.extend_from_slice(value);
            } else {
                atoms.push(self.pack(f, value, t));
            }
        }
        atoms
    }

    /// Function `f`, its result, a value of `t`, in one word: `f` itself if it is one part. For
    /// closures of `f`, which take what it does.
    fn packer(&mut self, f: FuncId, t: TypeId) -> FuncId {
        if self.low.funcs[f].ret.len() == 1 {
            return f;
        }
        if let Some(&g) = self.packers.get(&f) {
            return g;
        }
        let func = &self.low.funcs[f];
        let (site, captured, ret) = (func.site, func.captured as usize, func.ret.clone());
        let params = func.params(BlockId::ENTRY).iter().map(|&v| func.vars[v]).collect();
        let g = self.skeleton(site, captured, params, vec![self.ptr]);
        let func = &mut self.low.funcs[g];
        let args: Vec<Atom> = func.params.iter().map(|&v| Atom::Var(v)).collect();
        let args = Range::push(&mut func.atoms, args);
        let mut results = Vec::new();
        for (k, layout) in ret.into_iter().enumerate() {
            let var = func.vars.push(Var { name: NO_NAME, layout });
            let op = match results.first() {
                None => Op::Call(f, args),
                Some(&Atom::Var(call)) => Op::Result(call, k as u32),
                Some(_) => unreachable!("results are variables"),
            };
            func.stmts.push(Stmt::Let { var, op });
            results.push(Atom::Var(var));
        }
        let Atom::Var(x) = self.pack(g, &results, t) else { unreachable!("made of variables") };
        self.finish(g, x);
        self.packers.insert(f, g);
        g
    }

    /// Ends `f`, a function of one block whose statements are its last ones, returning `x`.
    fn finish(&mut self, f: FuncId, x: VarId) {
        let func = &mut self.low.funcs[f];
        let end = End::Return(Range::push(&mut func.atoms, [Atom::Var(x)]));
        let entry = &mut func.blocks[BlockId::ENTRY];
        entry.stmts = Range::since(0, &func.stmts);
        entry.end = end;
    }

    /// The parts `parts` of a value of `t` as one word, made in `f` after its statements so far.
    fn pack(&mut self, f: FuncId, parts: &[Atom], t: TypeId) -> Atom {
        if self.shapes.is_list(t) {
            return self.make(f, 0, parts.to_vec());
        }
        let Some(flat) = self.shapes.flat(t) else { return parts[0] };
        let tag = match parts[0] {
            _ if !flat.tagged => 0,
            Atom::Int(tag) => tag as u32,
            _ => {
                let g = self.sum(t, true);
                let ptr = self.ptr;
                let func = &mut self.low.funcs[f];
                let args = Range::push(&mut func.atoms, parts.iter().copied());
                return func.bind(Op::Call(g, args), ptr);
            }
        };
        if let ([one], false) = (parts, flat.tagged) {
            return *one;
        }
        self.boxed(f, parts, t, tag)
    }

    /// `parts`, of a value of flat `t` of constructor `tag`, as its packed object.
    fn boxed(&mut self, f: FuncId, parts: &[Atom], t: TypeId, tag: u32) -> Atom {
        let packed = self.packed(t, tag);
        if packed.is_empty() {
            return Atom::Imm(tag);
        }
        let mut fields = vec![Atom::Int(0); packed.len()];
        for (i, place, layout) in packed {
            fields[place.slot as usize] = self.held(f, parts[i], layout);
        }
        self.make(f, tag, fields)
    }

    /// `a`, a part of a sum or what goes there, as `layout`: a sum may hold a float by its bits. Made in `f`
    /// after its statements so far.
    fn held(&mut self, f: FuncId, a: Atom, layout: LayoutId) -> Atom {
        let p = match (self.low.atom_layout(&self.low.funcs[f], a), self.low.layouts[layout]) {
            (Layout::Float, Layout::Int) => Prim::FloatWord,
            (Layout::Int, Layout::Float) => Prim::WordFloat,
            _ => return a,
        };
        match a {
            Atom::Float(bits) => Atom::Int(bits.cast_signed()),
            Atom::Int(bits) => Atom::Float(bits.cast_unsigned()),
            _ => {
                let func = &mut self.low.funcs[f];
                let args = Range::push(&mut func.atoms, [a]);
                func.bind(Op::Prim(p, args), layout)
            }
        }
    }

    /// What the parts of flat sum `t` hold in a value of constructor `tag` that has no use for
    /// them.
    fn blank(&mut self, t: TypeId, tag: u32) -> Vec<Atom> {
        let flat = self.shapes.flat(t).expect("a flat type");
        let zero = |l: &Layout| match l {
            Layout::Ptr | Layout::Slot => Atom::Imm(0),
            Layout::Int => Atom::Int(0),
            Layout::Float => Atom::Float(0),
        };
        let mut parts: Vec<Atom> = flat.parts.iter().map(zero).collect();
        if flat.tagged {
            parts[0] = Atom::Int(tag.into());
        }
        parts
    }

    /// The function that packs the values of flat sum `t`, or unpacks them: a switch on the tag.
    fn sum(&mut self, t: TypeId, packs: bool) -> FuncId {
        if let Some(&f) = self.sums.get(&(t, packs)) {
            return f;
        }
        let flat = self.shapes.flat(t).expect("a flat sum");
        let parts: Vec<LayoutId> = flat.parts.iter().map(|&l| self.low.layouts.intern(l)).collect();
        let (takes, gives) = if packs { (parts, vec![self.ptr]) } else { (vec![self.ptr], parts) };
        let params = takes.into_iter().map(|layout| Var { name: NO_NAME, layout }).collect();
        let site = Site { name: NO_NAME, ..self.core.defs[DefId(0)].site };
        let f = self.skeleton(site, 0, params, gives);
        self.sums.insert((t, packs), f);
        let given: Vec<Atom> = self.low.funcs[f].params.iter().map(|&v| Atom::Var(v)).collect();
        let on = if packs {
            given[0]
        } else {
            let layout = self.low.layouts.intern(Layout::Int);
            let op = Op::Tag(given[0], self.lone(t));
            self.low.funcs[f].bind(op, layout)
        };
        let seen = self.low.funcs[f].stmts.len() as u32;
        self.low.funcs[f].blocks[BlockId::ENTRY].stmts = Range::new(0, seen);
        let mut arms = Vec::new();
        for tag in 0..flat.ctors.len() as u32 {
            let start = self.low.funcs[f].stmts.len();
            let results = if packs {
                vec![self.boxed(f, &given, t, tag)]
            } else {
                let mut results = self.blank(t, tag);
                for (i, place, layout) in self.packed(t, tag) {
                    let part = self.low.funcs[f].bind(Op::Field(given[0], place), layout);
                    let into = self.low.layouts.intern(flat.parts[i]);
                    results[i] = self.held(f, part, into);
                }
                results
            };
            let func = &mut self.low.funcs[f];
            let end = End::Return(Range::push(&mut func.atoms, results));
            let stmts = Range::since(start, &func.stmts);
            let scope = Some((BlockId::ENTRY, seen));
            arms.push((i64::from(tag), func.blocks.push(Block { params: Range::default(), stmts, end, scope })));
        }
        let func = &mut self.low.funcs[f];
        let arms = Range::push(&mut func.arms, arms);
        func.blocks[BlockId::ENTRY].end = End::Switch { on, arms, default: None };
        f
    }

    /// The object of constructor `tag` of `fields`, by slot, made in `f` after its statements so
    /// far: a constant if they all are.
    fn make(&mut self, f: FuncId, tag: u32, fields: Vec<Atom>) -> Atom {
        if fields.iter().all(|a| !matches!(a, Atom::Var(_))) {
            return Atom::Const(self.low.consts.push(Const { kind: ConstKind::Con(tag), fields }));
        }
        let ptr = self.ptr;
        let func = &mut self.low.funcs[f];
        let fields = Range::push(&mut func.atoms, fields);
        func.bind(Op::Con(tag, fields), ptr)
    }
}

/// What stands in a word of `layout` that is read by no one: no reference.
fn hole(layout: Layout) -> Atom {
    match layout {
        Layout::Float => Atom::Float(0),
        Layout::Ptr => Atom::Imm(0),
        Layout::Int | Layout::Slot => Atom::Int(0),
    }
}

/// The words of a list's element, `parts` being its parts and `cell` where each goes.
fn words(cell: &Object, parts: &[Atom]) -> Vec<Atom> {
    let mut words = vec![Atom::Int(0); cell.layouts.len()];
    for (&slot, &a) in cell.fields[0].iter().zip(parts) {
        words[slot as usize] = a;
    }
    words
}

/// What a reached definition is in Low.
#[derive(Clone, Copy, Debug)]
enum Known {
    /// A function or a global, or an alias of a function.
    Top(Top),
    /// An alias of a primitive.
    Prim(Prim),
}

/// What a Core variable of the definition being built stands for.
#[derive(Clone, Debug)]
enum Binding {
    /// Not bound yet.
    Unset,
    /// A value, by its parts: each a variable of the function being built, or a literal, which
    /// any function may use.
    Value(Vec<Atom>),
    /// Member `.1` of lifted group `.0`: a function, not a value.
    Lifted(usize, usize),
}

/// The Core variables of one definition's body, shared by the functions built from it: a
/// function sets the variables it captures as it starts, and binds its own as it goes, so
/// each reads only its own.
struct Env {
    bindings: Vec<Binding>,
    groups: Vec<Group>,
}

/// A part of a Core variable's value.
type Part = (CoreVar, u32);

/// A lambda-lifted recursive group: its members' functions and the parts of Core variables they
/// all capture.
struct Group {
    funcs: Vec<FuncId>,
    captured: Vec<Part>,
}

/// A function still to build: its code, the Core parameters its arguments bind, and the
/// parts of Core variables its captures bind.
struct Job {
    func: FuncId,
    code: ExprId,
    args: Range<CoreVar>,
    captured: Vec<Part>,
    /// Whether its value is returned in one word: a top-level value's.
    packed: bool,
}

/// Where an expression's value goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dest {
    /// Onto the operand stack, the block still open.
    Value,
    /// Returned from the function.
    Return,
    /// Returned from the function in one word.
    Pack,
    /// To a block's parameters, one per part.
    Jump(BlockId),
}

/// The builder's next step.
enum Task {
    /// Lower an expression, its value going to a destination.
    Eval(ExprId, Dest),
    /// Finish an expression whose operands are on the stack from the given height.
    Build(ExprId, Dest, usize),
    /// Bind a Core variable to the value on top of the stack.
    Bind(CoreVar),
    /// Start filling a block.
    Enter(BlockId),
    /// Start filling a join block, its parameters the value of what jumped to it.
    Resume(BlockId),
    /// End the block with a jump, its arguments on the stack from the given height.
    Jump(BlockId, usize),
}

/// A call's function, when known.
#[derive(Clone, Copy)]
enum Callee {
    Func(FuncId),
    Lifted(usize, usize),
    Prim(Prim),
}

/// The builder of one function from Core.
struct Builder<'l, 'c> {
    l: &'l mut Lowering<'c>,
    def: DefId,
    body: &'c Body,
    env: &'l mut Env,
    jobs: &'l mut Vec<Job>,
    id: FuncId,
    /// The block being filled, if any.
    cur: Option<BlockId>,
    tasks: Vec<Task>,
    stack: Vec<Atom>,
    /// The block of each Core join point.
    joins: HashMap<ExprId, BlockId>,
    /// The variables that are a field of one constructor of a flat sum of several: `r` in `Just r`
    /// is the same variable as in the `Maybe` it is from, and holds 0 or a field of another
    /// constructor where that is not `Just`.
    maybe: HashSet<VarId>,
}

impl<'l, 'c> Builder<'l, 'c> {
    fn new(
        l: &'l mut Lowering<'c>,
        def: DefId,
        env: &'l mut Env,
        jobs: &'l mut Vec<Job>,
        id: FuncId,
    ) -> Self {
        let body = &l.core.defs[def].body;
        Builder {
            l,
            def,
            body,
            env,
            jobs,
            id,
            cur: None,
            tasks: Vec::new(),
            stack: Vec::new(),
            joins: HashMap::default(),
            maybe: HashSet::default(),
        }
    }

    fn f(&mut self) -> &mut Func {
        &mut self.l.low.funcs[self.id]
    }

    /// Builds the function: its entry's parameters bind the captured variables, then the
    /// arguments, and its code's value is returned.
    fn run(mut self, job: Job) {
        let mut params = self.f().params(BlockId::ENTRY).to_vec().into_iter().map(Atom::Var);
        for &(v, i) in &job.captured {
            let Binding::Value(parts) = &mut self.env.bindings[v.0 as usize] else {
                unreachable!("a captured variable is a value")
            };
            parts[i as usize] = params.next().expect("a parameter per capture");
        }
        for v in self.body.ids(job.args) {
            let parts = params.by_ref().take(self.width(self.body.vars[v].ty)).collect();
            self.bind(v, parts);
        }
        self.start(BlockId::ENTRY);
        let dest = if job.packed { Dest::Pack } else { Dest::Return };
        self.tasks.push(Task::Eval(job.code, dest));
        while let Some(task) = self.tasks.pop() {
            match task {
                Task::Eval(e, dest) => self.eval(e, dest),
                Task::Build(e, dest, base) => self.build(e, dest, base),
                Task::Bind(v) => {
                    let var = self.body.vars[v];
                    let at = self.stack.len() - self.width(var.ty);
                    let value = self.stack.split_off(at);
                    for &a in &value {
                        if let Atom::Var(x) = a {
                            let x = &mut self.f().vars[x];
                            if x.name == NO_NAME {
                                x.name = var.name;
                            }
                        }
                    }
                    self.bind(v, value);
                }
                Task::Enter(b) => self.start(b),
                Task::Resume(b) => {
                    self.start(b);
                    let value = self.f().params(b).to_vec();
                    self.stack.extend(value.into_iter().map(Atom::Var));
                }
                Task::Jump(b, base) => {
                    let args = self.args(base);
                    self.end(End::Jump(b, args));
                }
            }
        }
        debug_assert!(self.cur.is_none() && self.stack.is_empty(), "every block is ended");
    }

    fn bind(&mut self, v: CoreVar, parts: Vec<Atom>) {
        self.env.bindings[v.0 as usize] = Binding::Value(parts);
    }

    /// The parts of Core variable `v`, a value.
    fn value(&self, v: CoreVar) -> &[Atom] {
        match &self.env.bindings[v.0 as usize] {
            Binding::Value(parts) => parts,
            b => unreachable!("a value variable, not {b:?}"),
        }
    }

    /// The one part of Core variable `v`: an integer's, a string's or a union's.
    fn atom(&self, v: CoreVar) -> Atom {
        match self.value(v) {
            &[a] => a,
            parts => unreachable!("one part, not {parts:?}"),
        }
    }

    /// How many parts a value of `t` is.
    fn width(&mut self, t: TypeId) -> usize {
        self.l.shapes.parts(t).len()
    }

    fn layouts(&mut self, t: TypeId, e: ExprId) -> Vec<LayoutId> {
        self.l.layouts(t, self.def, self.body.spans[e])
    }

    /// The layouts of expression `e`'s value.
    fn layouts_of(&mut self, e: ExprId) -> Vec<LayoutId> {
        self.layouts(self.body.types[e], e)
    }

    fn start(&mut self, b: BlockId) {
        debug_assert!(self.cur.is_none(), "one block is filled at a time");
        let start = self.f().stmts.len();
        self.f().blocks[b].stmts = Range::new(start as u32, 0);
        self.cur = Some(b);
    }

    fn end(&mut self, end: End) {
        let b = self.cur.take().expect("an open block");
        let f = self.f();
        let start = f.blocks[b].stmts.start as usize;
        let block = &mut f.blocks[b];
        block.stmts = Range::since(start, &f.stmts);
        block.end = end;
    }

    /// A block of parameters `params`, declared in the open block after its statements so
    /// far.
    fn declare(&mut self, params: &[Var]) -> BlockId {
        let cur = self.cur.expect("an open block");
        let f = self.f();
        let seen = f.stmts.len() - f.blocks[cur].stmts.start as usize;
        let start = f.params.len();
        for &p in params {
            let v = f.vars.push(p);
            f.params.push(v);
        }
        f.blocks.push(Block {
            params: Range::since(start, &f.params),
            stmts: Range::default(),
            end: End::Return(Range::default()),
            scope: Some((cur, seen as u32)),
        })
    }

    /// `let x = op`, `x` held as `layout`.
    fn emit(&mut self, op: Op, layout: LayoutId) -> Atom {
        Atom::Var(self.bound(op, layout))
    }

    fn bound(&mut self, op: Op, layout: LayoutId) -> VarId {
        debug_assert!(self.cur.is_some(), "an open block");
        let f = self.f();
        let var = f.vars.push(Var { name: NO_NAME, layout });
        f.stmts.push(Stmt::Let { var, op });
        var
    }

    /// The results of a call of `f` on `args`.
    fn emit_call(&mut self, f: FuncId, args: Range<Atom>) -> Vec<Atom> {
        let ret = self.l.low.funcs[f].ret.clone();
        let call = self.bound(Op::Call(f, args), ret[0]);
        let rest = ret.iter().zip(0..).skip(1);
        let rest: Vec<Atom> = rest.map(|(&l, k)| self.emit(Op::Result(call, k), l)).collect();
        [Atom::Var(call)].into_iter().chain(rest).collect()
    }

    /// The parts of a value of `t` one word, `a`, holds.
    fn unpack(&mut self, a: Atom, t: TypeId) -> Vec<Atom> {
        if self.width(t) == 1 {
            return vec![a];
        }
        if self.l.shapes.flat(t).is_some_and(|flat| flat.tagged) {
            let f = self.l.sum(t, false);
            let args = self.slice(&[a]);
            return self.emit_call(f, args);
        }
        let packed = self.l.packed(t, 0);
        packed.into_iter().map(|(_, place, l)| self.emit(Op::Field(a, place), l)).collect()
    }

    /// The parts of a value of `t` as one word.
    fn pack(&mut self, parts: &[Atom], t: TypeId) -> Atom {
        self.l.pack(self.id, parts, t)
    }

    /// `atoms`, stored.
    fn slice(&mut self, atoms: &[Atom]) -> Range<Atom> {
        Range::push(&mut self.f().atoms, atoms.iter().copied())
    }

    /// The stack's atoms from `base`, stored.
    fn args(&mut self, base: usize) -> Range<Atom> {
        Range::push(&mut self.l.low.funcs[self.id].atoms, self.stack.drain(base..))
    }

    /// Sends expression `e`'s value, `parts`, to `dest`.
    fn deliver(&mut self, e: ExprId, parts: &[Atom], dest: Dest) {
        match dest {
            Dest::Value => self.stack.extend_from_slice(parts),
            Dest::Return => {
                let results = self.slice(parts);
                self.end(End::Return(results));
            }
            Dest::Pack => {
                let word = self.pack(parts, self.body.types[e]);
                let results = self.slice(&[word]);
                self.end(End::Return(results));
            }
            Dest::Jump(b) => {
                let args = self.slice(parts);
                self.end(End::Jump(b, args));
            }
        }
    }

    /// Where a `case` or join point's branches send their values: a new join block taking
    /// them if the value is needed in the open block.
    fn branches(&mut self, e: ExprId, dest: Dest) -> Dest {
        if dest != Dest::Value {
            return dest;
        }
        let layouts = self.layouts_of(e).into_iter();
        let params: Vec<Var> = layouts.map(|layout| Var { name: NO_NAME, layout }).collect();
        let k = self.declare(&params);
        self.tasks.push(Task::Resume(k));
        Dest::Jump(k)
    }

    fn eval(&mut self, e: ExprId, dest: Dest) {
        let body = self.body;
        let value = match body.exprs[e] {
            Expr::Int(i) => vec![Atom::Int(i)],
            Expr::Float(bits) => vec![Atom::Float(bits)],
            Expr::Char(c) => vec![Atom::Int(c.into())],
            Expr::Str(s) => vec![Atom::Str(s)],
            Expr::Local(v, _) => match self.env.bindings[v.0 as usize] {
                Binding::Lifted(g, m) => vec![self.closure(Callee::Lifted(g, m), e)],
                _ => self.value(v).to_vec(),
            },
            Expr::Global(d, _) => match self.l.defs[d].expect("a reached definition") {
                Known::Top(Top::Func(f)) => vec![self.closure(Callee::Func(f), e)],
                Known::Top(Top::Global(g)) => {
                    let layout = self.l.low.globals[g].layout;
                    let word = self.emit(Op::Global(g), layout);
                    self.unpack(word, body.types[e])
                }
                Known::Prim(p) => vec![self.closure(Callee::Prim(p), e)],
            },
            Expr::Prim(p) => vec![self.closure(Callee::Prim(p), e)],
            Expr::Con { tag, args } if args.len == 0 && self.width(body.types[e]) > 1 => {
                self.object(e, tag, &[])
            }
            Expr::Con { tag, args } if args.len == 0 => {
                let layout = self.layouts_of(e)[0];
                vec![match self.l.low.layouts[layout] {
                    Layout::Int => Atom::Int(tag.into()),
                    Layout::Ptr => Atom::Imm(tag),
                    Layout::Float | Layout::Slot => {
                        unreachable!("a constructor is no float and no address")
                    }
                }]
            }
            // `{}`, a record of no fields, is unit-like.
            Expr::Record { args } if args.len == 0 => vec![Atom::Int(0)],
            Expr::Con { .. } if self.l.shapes.is_list(body.types[e]) => {
                return self.operands(e, dest, None, self.spine(e).into_iter());
            }
            Expr::Con { args, .. } | Expr::Record { args } => {
                return self.operands(e, dest, None, body.ids(args));
            }
            Expr::Update { fields, .. } => {
                return self.operands(e, dest, None, body.pairs(fields).map(|(_, value)| value));
            }
            Expr::App { func, args } => {
                let func = self.callee(func).is_none().then_some(func);
                return self.operands(e, dest, func, body.ids(args));
            }
            Expr::Field { of, tag, index } => self.read(of, tag, index as usize),
            Expr::Access { of, field } => {
                let t = body.vars[of].ty;
                let (k, _) = self.l.core.types.field(t, field).expect("a checked access");
                self.read(of, 0, k)
            }
            Expr::Lam { params, body: code } => vec![self.lambda(e, params, code)],
            Expr::Let { var, value, body } => {
                return self.tasks.extend([
                    Task::Eval(body, dest),
                    Task::Bind(var),
                    Task::Eval(value, Dest::Value),
                ]);
            }
            Expr::LetRec { binds, body } => {
                self.lift(binds);
                return self.tasks.push(Task::Eval(body, dest));
            }
            Expr::Switch { on, arms } => {
                let arms = body.arms(arms);
                if let Some(arm) = self.only(on, arms) {
                    return self.tasks.push(Task::Eval(arm, dest));
                }
                let dest = self.branches(e, dest);
                return if arms.iter().any(|a| matches!(a.test, Test::Str(_))) {
                    self.strings(e, on, arms, dest)
                } else {
                    self.switch(on, arms, dest)
                };
            }
            Expr::Join { params, rhs, body: code } => {
                let dest = self.branches(e, dest);
                let vars = self.l.params(self.def, body, body.ids(params), e);
                let b = self.declare(&vars);
                let vars = self.f().params(b).to_vec();
                let mut vars = vars.into_iter().map(Atom::Var);
                for v in body.ids(params) {
                    let parts = vars.by_ref().take(self.width(body.vars[v].ty)).collect();
                    self.bind(v, parts);
                }
                self.joins.insert(e, b);
                return self.tasks.extend([Task::Eval(rhs, dest), Task::Enter(b), Task::Eval(code, dest)]);
            }
            Expr::Jump { to, args } => {
                let b = self.joins[&to];
                self.tasks.push(Task::Jump(b, self.stack.len()));
                let args = body.ids(args).rev().map(|a| Task::Eval(a, Dest::Value));
                return self.tasks.extend(args);
            }
            Expr::Fail => self.fail(e),
            Expr::Method(..) | Expr::Primitive(_) | Expr::Unsupported(_) => {
                unreachable!("monomorphic Core has none of them (B-I2, nuni_core::reach)")
            }
        };
        self.deliver(e, &value, dest);
    }

    /// The incomplete-match trap where `e`'s value goes: a trap per part, the first of which
    /// ends the program.
    fn fail(&mut self, e: ExprId) -> Vec<Atom> {
        self.layouts_of(e).into_iter().map(|layout| self.emit(Op::Fail, layout)).collect()
    }

    /// The arm a `case` on `on` always takes, if `on`'s type has one constructor.
    fn only(&self, on: CoreVar, arms: &[Arm]) -> Option<ExprId> {
        let core = self.l.core;
        match core.types[self.body.vars[on].ty] {
            Type::Union(u, _) if core.unions[u].ctors.len() == 1 => {
                let first = arms.iter().find(|a| matches!(a.test, Test::Tag(0) | Test::Default));
                first.map(|a| a.body)
            }
            _ => None,
        }
    }

    /// Lowers `func`, if any, then `args`, as atoms, and finishes `e` from them.
    fn operands(
        &mut self,
        e: ExprId,
        dest: Dest,
        func: Option<ExprId>,
        args: impl DoubleEndedIterator<Item = ExprId>,
    ) {
        self.tasks.push(Task::Build(e, dest, self.stack.len()));
        self.tasks.extend(args.rev().map(|a| Task::Eval(a, Dest::Value)));
        self.tasks.extend(func.map(|f| Task::Eval(f, Dest::Value)));
    }

    /// Finishes a constructor, a record, an update or a call from its operands.
    fn build(&mut self, e: ExprId, dest: Dest, base: usize) {
        let atoms: Vec<Atom> = self.stack.drain(base..).collect();
        let body = self.body;
        let value = match body.exprs[e] {
            Expr::Con { .. } if self.l.shapes.is_list(body.types[e]) => self.list(e, &atoms),
            Expr::Con { tag, args } => {
                let args = self.split(body.ids(args), &atoms);
                self.object(e, tag, &args)
            }
            Expr::Record { args } => {
                let args = self.split(body.ids(args), &atoms);
                self.object(e, 0, &args)
            }
            Expr::Update { of, fields } => {
                let core = self.l.core;
                let t = body.types[e];
                let Type::Record(names, _) = &core.types[t] else {
                    unreachable!("a checked update")
                };
                let mut values = vec![Vec::new(); names.len()];
                let new = self.split(body.pairs(fields).map(|(_, value)| value), &atoms);
                for ((name, _), parts) in body.pairs(fields).zip(new) {
                    let (k, _) = core.types.field(t, name).expect("a checked update");
                    values[k] = parts;
                }
                // The fields kept are read in the order of their names, which no symbol decides.
                let mut kept: Vec<usize> = (0..names.len()).filter(|&k| values[k].is_empty()).collect();
                kept.sort_by_key(|&k| core.field_ranks[&names[k]]);
                for k in kept {
                    values[k] = self.read(of, 0, k);
                }
                self.object(e, 0, &values)
            }
            Expr::App { func, .. } => match self.call(e, func, &atoms, dest) {
                Some(value) => value,
                None => return,
            },
            _ => unreachable!("only constructors, records, updates and calls have operands"),
        };
        self.deliver(e, &value, dest);
    }

    /// The parts of each of `values`, all of whose are `atoms`.
    fn split(&mut self, values: impl Iterator<Item = ExprId>, mut atoms: &[Atom]) -> Vec<Vec<Atom>> {
        let mut parts = |e| {
            let (value, rest) = atoms.split_at(self.l.shapes.parts(self.body.types[e]).len());
            atoms = rest;
            value.to_vec()
        };
        values.map(&mut parts).collect()
    }

    /// The elements `e`, a list, is written with, `a :: b :: …`, then what they go before.
    fn spine(&self, mut e: ExprId) -> Vec<ExprId> {
        let mut spine = Vec::new();
        while let Expr::Con { args, .. } = self.body.exprs[e]
            && let [head, tail] = self.body.ids(args).collect::<Vec<_>>()[..]
        {
            spine.push(head);
            e = tail;
        }
        spine.push(e);
        spine
    }

    /// The value of `e`, a list written with the elements and the rest whose parts are `atoms`: a
    /// constant if they all are.
    fn list(&mut self, e: ExprId, atoms: &[Atom]) -> Vec<Atom> {
        let t = self.body.types[e];
        let mut values = self.split(self.spine(e).into_iter(), atoms);
        let rest = values.pop().expect("a list ends");
        let object = self.l.shapes.cell(t);
        let mut words: Vec<Atom> = values.iter().flat_map(|value| words(&object, value)).collect();
        let cell = self.l.cell(t);
        if words.iter().chain(&rest).all(|a| !matches!(a, Atom::Var(_))) {
            let kind = ConstKind::List(cell, rest[0]);
            return vec![Atom::Const(self.l.low.consts.push(Const { kind, fields: words })), Atom::Int(0)];
        }
        words.extend(rest);
        let words = self.slice(&words);
        self.emit_list(Op::Cons(cell, words))
    }

    /// The list `op` gives, by its parts.
    fn emit_list(&mut self, op: Op) -> Vec<Atom> {
        let int = self.l.low.layouts.intern(Layout::Int);
        let block = self.bound(op, self.l.ptr);
        vec![Atom::Var(block), self.emit(Op::Result(block, 1), int)]
    }

    /// The value of `e`, constructor `tag` of its type (a record is constructor 0) of `fields`,
    /// each by its parts: those, if its type is flat, or an object of them.
    fn object(&mut self, e: ExprId, tag: u32, fields: &[Vec<Atom>]) -> Vec<Atom> {
        let t = self.body.types[e];
        // Its layout first, constant or not: that is where its header's widths are checked.
        self.layouts_of(e);
        if self.l.shapes.is_list(t) {
            return vec![Atom::Imm(tag), Atom::Int(0)]; // `[]`
        }
        if let Some(flat) = self.l.shapes.flat(t) {
            let mut parts = self.l.blank(t, tag);
            for (places, field) in flat.ctors[tag as usize].iter().zip(fields) {
                for (&i, &a) in places.iter().zip(field) {
                    let into = self.l.low.layouts.intern(flat.parts[i]);
                    parts[i] = self.l.held(self.id, a, into);
                }
            }
            return parts;
        }
        let object = self.l.shapes.object(t, tag);
        let mut slots = vec![Atom::Int(0); object.layouts.len()];
        for (places, parts) in object.fields.iter().zip(fields) {
            for (&slot, &a) in places.iter().zip(parts) {
                slots[slot as usize] = a;
            }
        }
        vec![self.l.make(self.id, tag, slots)]
    }

    /// Field `k` of the value of Core variable `of`, of constructor `tag` if a union's.
    fn read(&mut self, of: CoreVar, tag: u32, k: usize) -> Vec<Atom> {
        let t = self.body.vars[of].ty;
        if let Some(flat) = self.l.shapes.flat(t) {
            let parts = self.value(of);
            let mut field: Vec<Atom> = flat.ctors[tag as usize][k].iter().map(|&i| parts[i]).collect();
            if flat.tagged && field.iter().any(|&a| self.l.low.atom_layout(&self.l.low.funcs[self.id], a) == Layout::Int) {
                for (a, (_, layout)) in field.iter_mut().zip(self.l.places(t, tag, k)) {
                    *a = self.l.held(self.id, *a, layout);
                }
            }
            if matches!(self.l.core.types[t], Type::Union(u, _) if self.l.core.unions[u].ctors.len() > 1) {
                self.maybe.extend(field.iter().filter_map(|a| if let Atom::Var(v) = a { Some(*v) } else { None }));
            }
            return field;
        }
        if self.l.shapes.is_list(t) {
            let [block, at] = self.value(of)[..] else { unreachable!("a list's parts") };
            let object = self.l.shapes.cell(t);
            let cell = self.l.cell(t);
            if k == 0 {
                let item = |&slot: &u32| {
                    let layout = self.l.low.layouts.intern(object.layouts[slot as usize]);
                    self.emit(Op::Item { block, at, slot, cell }, layout)
                };
                return object.fields[0].iter().map(item).collect();
            }
            let int = self.l.low.layouts.intern(Layout::Int);
            let next = self.emit(Op::Next(cell, block, at), self.l.ptr);
            return vec![next, self.emit(Op::After(block, at), int)];
        }
        let object = self.atom(of);
        let places = self.l.places(t, tag, k);
        let maybe = matches!(object, Atom::Var(v) if self.maybe.contains(&v));
        let read = |(place, l): (Place, _)| {
            self.emit(Op::Field(object, Place { sure: place.sure && !maybe, ..place }), l)
        };
        places.into_iter().map(read).collect()
    }

    /// Call `e` of `func` on `atoms`, the parts of its arguments (the function first if it is not
    /// known): its value, or none if it was a self tail call, which ended the block.
    fn call(&mut self, e: ExprId, func: ExprId, atoms: &[Atom], dest: Dest) -> Option<Vec<Atom>> {
        let Some(callee) = self.callee(func) else {
            let (f, args) = atoms.split_first().expect("an applied function");
            return Some(self.apply(*f, args, e));
        };
        let prim = match callee {
            Callee::Prim(p) => Some((p, self.l.prim_types(p, self.body.types[func]))),
            _ => None,
        };
        let k = match &prim {
            Some((_, (types, _))) => types.iter().map(|&t| self.width(t)).sum(),
            None => self.l.low.funcs[self.target(callee)].arity(),
        };
        if atoms.len() < k {
            let c = self.closure(callee, func);
            return Some(self.apply(c, atoms, e));
        }
        let (args, rest) = atoms.split_at(k);
        let value = match prim {
            Some((p, (types, result))) => self.prim(p, args, &types, result, func),
            None => {
                let f = self.target(callee);
                let mut all = self.captures(callee);
                all.extend_from_slice(args);
                let all = self.slice(&all);
                if f == self.id && rest.is_empty() && dest == Dest::Return {
                    self.end(End::Jump(BlockId::ENTRY, all));
                    return None;
                }
                self.emit_call(f, all)
            }
        };
        Some(if rest.is_empty() { value } else { self.apply(value[0], rest, e) })
    }

    /// Primitive `p` on `atoms`, the parts of arguments of `types`: its value, of type `result`.
    /// An operand or result of any type is one word.
    fn prim(&mut self, p: Prim, mut atoms: &[Atom], types: &[TypeId], result: TypeId, at: ExprId) -> Vec<Atom> {
        let mut values = Vec::new();
        for &t in types {
            let (parts, rest) = atoms.split_at(self.width(t));
            values.push(parts.to_vec());
            atoms = rest;
        }
        if let Some(parts) = self.l.placed(self.id, p, &values, types[0]) {
            return parts;
        }
        let args = self.l.operands(self.id, p, &values, types);
        let args = self.slice(&args);
        if Op::Prim(p, args).lists() {
            return self.emit_list(Op::Prim(p, args));
        }
        let ret = self.l.word(result, self.def, self.body.spans[at]);
        let word = self.emit(Op::Prim(p, args), ret);
        debug_assert!(self.width(result) == 1 || matches!(p.info().result, PrimType::Any | PrimType::Maybe(_)));
        self.unpack(word, result)
    }

    /// `f` applied to `args`, the value of call `e`.
    fn apply(&mut self, f: Atom, args: &[Atom], e: ExprId) -> Vec<Atom> {
        if args.is_empty() {
            return vec![f];
        }
        let args = self.slice(args);
        let t = self.body.types[e];
        let layout = self.l.word(t, self.def, self.body.spans[e]);
        let word = self.emit(Op::Apply(f, args), layout);
        self.unpack(word, t)
    }

    /// The known function `func` is, if it is one.
    fn callee(&self, func: ExprId) -> Option<Callee> {
        match self.body.exprs[func] {
            Expr::Global(d, _) => match self.l.defs[d] {
                Some(Known::Top(Top::Func(f))) => Some(Callee::Func(f)),
                Some(Known::Prim(p)) => Some(Callee::Prim(p)),
                _ => None,
            },
            Expr::Local(v, _) => match self.env.bindings[v.0 as usize] {
                Binding::Lifted(g, m) => Some(Callee::Lifted(g, m)),
                _ => None,
            },
            Expr::Prim(p) => Some(Callee::Prim(p)),
            _ => None,
        }
    }

    /// The function a known callee calls.
    fn target(&self, callee: Callee) -> FuncId {
        match callee {
            Callee::Func(f) => f,
            Callee::Lifted(g, m) => self.env.groups[g].funcs[m],
            Callee::Prim(_) => unreachable!("a primitive is applied, not called"),
        }
    }

    /// The captures a known callee takes before its arguments.
    fn captures(&self, callee: Callee) -> Vec<Atom> {
        match callee {
            Callee::Lifted(g, _) => {
                self.parts(&self.env.groups[g].captured)
            }
            _ => Vec::new(),
        }
    }

    /// The atoms of parts `parts`.
    fn parts(&self, parts: &[Part]) -> Vec<Atom> {
        parts.iter().map(|&(v, i)| self.value(v)[i as usize]).collect()
    }

    /// The result type of a call of a function of `params` parts, of type `t`.
    fn result(&mut self, mut t: TypeId, mut params: usize) -> TypeId {
        while params > 0 {
            let Type::Fn([a, r]) = self.l.core.types[t] else { unreachable!("a function's type") };
            params -= self.width(a);
            t = r;
        }
        t
    }

    /// A closure of a known callee, used as a value at `e`.
    fn closure(&mut self, callee: Callee, e: ExprId) -> Atom {
        let f = match callee {
            Callee::Prim(p) => {
                let span = self.body.spans[e];
                self.l.wrapper(p, self.body.types[e], self.def, span)
            }
            _ => {
                let f = self.target(callee);
                let arity = self.l.low.funcs[f].arity();
                let result = self.result(self.body.types[e], arity);
                self.l.packer(f, result)
            }
        };
        let captures = self.captures(callee);
        let captures = self.slice(&captures);
        let ptr = self.l.ptr;
        self.emit(Op::Closure(f, captures), ptr)
    }

    /// Closure conversion of lambda `e`: a function taking its captures, then `params`, and
    /// the closure holding them.
    fn lambda(&mut self, e: ExprId, params: Range<CoreVar>, code: ExprId) -> Atom {
        let captured = self.captured(self.body.free_vars(e), e);
        let f = self.function(e, self.l.core.defs[self.def].site.name, &captured, params, code);
        let f = self.l.packer(f, self.body.types[code]);
        let captures = self.parts(&captured);
        let captures = self.slice(&captures);
        let ptr = self.l.ptr;
        self.emit(Op::Closure(f, captures), ptr)
    }

    /// Lambda-lifts recursive group `binds`: each member a function taking the variables the
    /// group captures, then its parameters.
    fn lift(&mut self, binds: Range<(CoreVar, ExprId)>) {
        let body = self.body;
        let members: Vec<(CoreVar, ExprId)> = body.pairs(binds).collect();
        let own: HashSet<CoreVar> = members.iter().map(|&(v, _)| v).collect();
        let mut free: Vec<CoreVar> =
            members.iter().flat_map(|&(_, lam)| body.free_vars(lam)).collect();
        free.retain(|v| !own.contains(v));
        let at = members[0].1;
        let captured = self.captured(free, at);
        let g = self.env.groups.len();
        for (m, &(v, _)) in members.iter().enumerate() {
            self.env.bindings[v.0 as usize] = Binding::Lifted(g, m);
        }
        self.env.groups.push(Group { funcs: Vec::new(), captured: captured.clone() });
        for &(v, lam) in &members {
            let Expr::Lam { params, body: code } = body.exprs[lam] else {
                unreachable!("a recursive group binds lambdas")
            };
            let f = self.function(lam, body.vars[v].name, &captured, params, code);
            self.env.groups[g].funcs.push(f);
        }
    }

    /// A function named `name` for lambda `lam`: its captures `captured`, then `params`;
    /// built later.
    fn function(
        &mut self,
        lam: ExprId,
        name: Symbol,
        captured: &[Part],
        params: Range<CoreVar>,
        code: ExprId,
    ) -> FuncId {
        let body = self.body;
        let mut vars = Vec::new();
        for &(v, i) in captured {
            let b = body.vars[v];
            vars.push(Var { name: b.name, layout: self.layouts(b.ty, lam)[i as usize] });
        }
        vars.extend(self.l.params(self.def, body, body.ids(params), lam));
        let ret = self.layouts_of(code);
        let span = body.spans[lam];
        let site = Site { name, span, ..self.l.core.defs[self.def].site };
        let f = self.l.skeleton(site, captured.len(), vars, ret);
        self.jobs.push(Job { func: f, code, args: params, captured: captured.to_vec(), packed: false });
        f
    }

    /// The parts of Core variables a function whose free variables are `free` captures: those bound
    /// to variables, and for a lifted function those its group captures, pointer-like first (each
    /// group in `VarId` order); past the header's count, a diagnostic at `e`.
    fn captured(&mut self, free: Vec<CoreVar>, e: ExprId) -> Vec<Part> {
        let mut out: Vec<Part> = Vec::new();
        for v in free {
            match &self.env.bindings[v.0 as usize] {
                Binding::Value(parts) => {
                    let vars = parts.iter().zip(0..).filter(|(a, _)| matches!(a, Atom::Var(_)));
                    out.extend(vars.map(|(_, i)| (v, i)));
                }
                Binding::Lifted(g, _) => out.extend_from_slice(&self.env.groups[*g].captured),
                Binding::Unset => unreachable!("a free variable is bound outside"),
            }
        }
        out.sort_unstable();
        out.dedup();
        let body = self.body;
        let mut keyed: Vec<(bool, Part)> = Vec::with_capacity(out.len());
        for (v, i) in out {
            let layout = self.layouts(body.vars[v].ty, e)[i as usize];
            keyed.push((self.l.low.layouts[layout] != Layout::Ptr, (v, i)));
        }
        keyed.sort_unstable();
        let pointers = keyed.iter().filter(|&&(scalar, _)| !scalar).count();
        if pointers > MAX_POINTERS {
            let message = format!(
                "this function captures {pointers} values held by pointer, more than the \
                 {MAX_POINTERS} a closure's 8-bit count holds"
            );
            self.l.limit(self.def, body.spans[e], message);
        }
        keyed.into_iter().map(|(_, part)| part).collect()
    }

    /// A `case` on `on` by tag or integer: a switch on its integer, a block per arm.
    fn switch(&mut self, on: CoreVar, arms: &[Arm], dest: Dest) {
        // A flat sum's first part is its tag.
        let a = self.value(on)[0];
        let layout = self.l.shapes.parts(self.body.vars[on].ty)[0];
        let tags = matches!(arms.first().map(|a| a.test), Some(Test::Tag(_)));
        let on = if tags && layout == Layout::Ptr {
            let int = self.l.low.layouts.intern(Layout::Int);
            let lone = self.l.lone(self.body.vars[on].ty);
            self.emit(Op::Tag(a, lone), int)
        } else {
            a
        };
        let mut out = Vec::new();
        let mut default = None;
        let mut pending = Vec::new();
        for arm in arms {
            let b = self.declare(&[]);
            match arm.test {
                Test::Tag(k) => out.push((i64::from(k), b)),
                Test::Int(i) => out.push((i, b)),
                Test::Char(c) => out.push((i64::from(c), b)),
                Test::Default => default = Some(b),
                Test::Str(_) => unreachable!("strings are tested one by one"),
            }
            pending.extend([Task::Enter(b), Task::Eval(arm.body, dest)]);
        }
        let arms = Range::push(&mut self.f().arms, out);
        self.end(End::Switch { on, arms, default });
        self.tasks.extend(pending.into_iter().rev());
    }

    /// A `case` on string `on`: a chain of tests for equality, each failing to the next, the
    /// last to the default arm (or the incomplete-match trap).
    fn strings(&mut self, e: ExprId, on: CoreVar, arms: &[Arm], dest: Dest) {
        let a = self.atom(on);
        let int = self.l.low.layouts.intern(Layout::Int);
        let mut pending = Vec::new();
        let mut default = None;
        for arm in arms {
            let Test::Str(s) = arm.test else {
                default = Some(arm.body);
                continue;
            };
            let args = self.slice(&[a, Atom::Str(s)]);
            let equal = self.emit(Op::Prim(Prim::StrEq, args), int);
            let (hit, next) = (self.declare(&[]), self.declare(&[]));
            let arms = Range::push(&mut self.f().arms, [(i64::from(TRUE), hit)]);
            self.end(End::Switch { on: equal, arms, default: Some(next) });
            self.start(next);
            pending.extend([Task::Enter(hit), Task::Eval(arm.body, dest)]);
        }
        self.tasks.extend(pending.into_iter().rev());
        match default {
            Some(body) => self.tasks.push(Task::Eval(body, dest)),
            None => {
                let fail = self.fail(e);
                self.deliver(e, &fail, dest);
            }
        }
    }
}
