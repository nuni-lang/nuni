//! Class predicates, as qualified types (Jones, *Qualified Types: Theory and Practice*, 1994;
//! Jones, "Typing Haskell in Haskell", 1999), over types and over type constructors (Jones, "A
//! System of Constructor Classes", FPCA 1993): an instance's head may apply its constructor to
//! fewer arguments than it takes (`Functor (Result e)`), and is found by class and constructor
//! all the same.
//!
//! A use of a scheme with a context adds its predicates, pending, on the use's fresh variables
//! (`need`). They are reduced (`reduce`, THIH's `byInst`) where the types around them are
//! settled: those of a group's unannotated members when these are generalized, an annotated
//! body's at its end (`group`). One on a constructor-headed type is replaced by its instance's
//! context on the arguments, or is an error naming the class and the type; one of a core class
//! on a record, a tuple or `()` by its parts' (structural instances), a record's row variable
//! taking one too (Gaster and Jones, "A Polymorphic Type System for Extensible Records and
//! Variants", 1996); one on an annotation's variable must be entailed, through superclasses, by the contexts of the
//! annotated definitions being checked (THIH's `bySuper`: an annotation states its full
//! context); one on any other variable is kept, and joins the context of each member that
//! generalizes the variable, with parameters or without: a value is made once per type it is
//! used at, whatever its context, so nothing is computed again (as Haskell's monomorphism
//! restriction prevents). A destructuring names parts of one value, so it generalizes no
//! constrained variable (`restrict`). A kept predicate on a variable of the enclosing group
//! passes to it, and one nothing fixes is ambiguous (`pass_out`), but for a number's: it
//! defaults to `Int`, if `Int` has the instances.
//!
//! A custom type's deriving clause gives it an instance whose context is inferred, and `Eq` is
//! every type's that can have it (`derive`).
//!
//! Methods are generalized binders of no group: a method's scheme is its annotation's, with the
//! class's variable first and the class on it first in its context (`declare_methods`). A default
//! method is checked against that scheme; an instance's method against it at the instance's head,
//! the instance's context given. An instance, written or derived, needs an instance of each
//! superclass of its class at its head, whose context its own entails (`check_superclasses`).

use nuni_base::Fix;
use nuni_base::hash::FxHashSet as HashSet;

use super::*;

/// A predicate the walk added: `class` on the type `var` stands for, needed at `at`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pending {
    pub(super) class: GlobalRef,
    pub(super) var: Var,
    pub(super) at: ByteRange,
}

/// What gives a top-level definition its type besides its own annotation.
#[derive(Clone, Copy, Debug)]
pub(super) enum Signature {
    /// Its annotation.
    Annotation(AnnId),
    /// A default method's: its method's annotation `.0` in class `.1` (an index into
    /// [`Hir::classes`]), the class on its variable given.
    Default(AnnId, u32),
    /// An instance method's: method `.1` of instance `.0` (an index into [`Hir::instances`]) at
    /// the instance's head, the instance's context given.
    Instance(u32, GlobalRef),
}

/// The type a signature gives a definition, before it is generalized.
pub(super) struct Signed {
    pub(super) ty: Var,
    /// Its context, on its rigid variables.
    pub(super) context: Vec<(GlobalRef, Var)>,
    /// A method's definition's variables in its scheme's order; an annotation's are its type's
    /// generic variables in the order they occur.
    pub(super) order: Option<Vec<(Symbol, Var)>>,
}

/// Class `k` of module `iface`.
fn class_ref(iface: &Interface, k: usize) -> GlobalRef {
    GlobalRef { module: iface.module, item: nuni_ir::ItemRef::new(ItemKind::Class, k as u32) }
}

/// The core class `class`, if one of `ifaces` declares it.
pub(crate) fn core_class(ifaces: &HashMap<ModuleId, &Interface>, class: CoreClass) -> Option<GlobalRef> {
    ifaces.values().find_map(|iface| {
        let k = iface.classes.iter().position(|c| CoreClass::of(iface.canonical, c.name) == Some(class))?;
        Some(class_ref(iface, k))
    })
}

impl Infer<'_> {
    /// The classes and instances, before any group: the core classes, every instance the
    /// module sees, the signatures of its methods' definitions, its methods' schemes, the
    /// instances its types derive, and its instances' superclasses.
    pub(super) fn classes(&mut self) {
        let hir = self.hir;
        let ifaces = self.ifaces;
        for iface in ifaces.values() {
            for i in &iface.instances {
                self.instances.insert((i.class, i.head), i.context.clone());
            }
            for (k, c) in iface.classes.iter().enumerate() {
                let class = class_ref(iface, k);
                self.note_core_class(class, iface.canonical, c.name);
            }
        }
        for (k, c) in hir.classes.iter().enumerate() {
            self.note_core_class(self.local_class(k as u32), self.canonical, c.name);
        }
        for (i, d) in hir.instances.iter().enumerate() {
            let position = |v: Symbol| d.vars.iter().position(|&x| x == v).unwrap_or(0) as u32;
            let context = d.context.iter().map(|c| (c.class, position(c.var))).collect();
            self.instances.insert((d.class, (self.tycon)(hir, d.head)), context);
            for &(m, def) in &d.methods {
                self.signature.insert(def, Signature::Instance(i as u32, m));
            }
        }
        for (c, class) in hir.classes.iter().enumerate() {
            for m in &class.methods {
                if let Some(d) = m.default {
                    self.signature.insert(d, Signature::Default(m.annotation, c as u32));
                }
            }
        }
        self.declare_methods();
        self.derive();
        self.check_superclasses();
    }

    /// Records `class`, named `name` in `module`, if it is a core class.
    fn note_core_class(&mut self, class: GlobalRef, module: ModuleName, name: Symbol) {
        if let Some(c) = CoreClass::of(module, name) {
            self.core_class.insert(class, c);
            self.core_ref.insert(c, class);
        }
    }

    /// Whether records, tuples and `()` have instances of `class` (`CoreClass::structural`).
    pub(super) fn structural(&self, class: GlobalRef) -> bool {
        self.core_class.get(&class).is_some_and(|c| c.structural())
    }

    /// Each method's scheme: its annotation generalized, the class's variable first and the
    /// class on it first in its context.
    fn declare_methods(&mut self) {
        let hir = self.hir;
        let outer = self.cur_level;
        self.cur_level = outer.inner();
        for (c, class) in hir.classes.iter().enumerate() {
            for m in &class.methods {
                let s = self.default_type(m.annotation, c as u32);
                self.generalize_binder(s.ty, outer, m.name_span);
                let vars = self.generic_roots(s.order.as_deref().unwrap_or_default());
                let context = self.positions(&s.context, &vars);
                let root = self.find(s.ty);
                let known = !matches!(self.content_of(root), Content::Error);
                let own = (self.local_class(c as u32), 0);
                if known && context.first().is_none_or(|p| (p.class, p.var) != own) {
                    self.report(codes::CLASS_VARIABLE, m.name_span, messages::PHANTOM_CLASS_VARIABLE);
                }
                self.method_context.push(context);
                self.method_gen.push(VarRange::append(&mut self.gen_pool, &vars));
                self.method_var.push(s.ty);
            }
        }
        self.cur_level = outer;
    }

    /// The type and the context a default method's definition has: its method's annotation
    /// `ann` in class `class`, the class's variable first and the class on it first.
    fn default_type(&mut self, ann: AnnId, class: u32) -> Signed {
        let var = self.hir.classes[class as usize].var;
        let mut names = HashMap::default();
        let kind = self.kinds.class(class as usize);
        let (ty, mut context) = self.whole_annotation(ann, &mut names, Some((var, kind)));
        context.splice(0..0, names.get(&var).map(|&v| (self.local_class(class), v)));
        let mut order: Vec<(Symbol, Var)> = names.into_iter().collect();
        order.sort_by_key(|&(name, v)| (name != var, v));
        Signed { ty, context, order: Some(order) }
    }

    /// The type and the context `signature` gives a top-level definition.
    pub(super) fn signed(&mut self, signature: Signature) -> Signed {
        match signature {
            Signature::Annotation(ann) => {
                let mut names = HashMap::default();
                let (ty, context) = self.whole_annotation(ann, &mut names, None);
                Signed { ty, context, order: None }
            }
            Signature::Default(ann, class) => self.default_type(ann, class),
            Signature::Instance(i, method) => self.instance_method(i, method),
        }
    }

    /// The roots of `own`'s variables that are generic, in order.
    pub(super) fn generic_roots(&mut self, own: &[(Symbol, Var)]) -> Vec<Var> {
        let roots = own.iter().map(|&(_, v)| self.find(v)).collect::<Vec<_>>();
        roots.into_iter().filter(|&r| self.level[r] == Level::GENERIC).collect()
    }

    /// `context` over the positions of its variables in `vars`; a predicate on a variable
    /// not among them is left out.
    pub(super) fn positions(&mut self, context: &[(GlobalRef, Var)], vars: &[Var]) -> Vec<Pred> {
        let mut out: Vec<Pred> = Vec::new();
        for &(class, v) in context {
            let r = self.find(v);
            let Some(k) = vars.iter().position(|&x| x == r) else { continue };
            let p = Pred { class, var: k as u32 };
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }

    /// `context` over the positions of its variables in `range` of the generalized binders'
    /// variables ([`Infer::positions`]).
    pub(super) fn context_on(&mut self, context: &[(GlobalRef, Var)], range: VarRange) -> Vec<Pred> {
        if context.is_empty() {
            return Vec::new();
        }
        let vars = self.gen_vars(range);
        self.positions(context, &vars)
    }

    /// Every superclass of an instance's class, written or derived, has an instance at its
    /// head, whose context the instance's own entails (`Ord a => Ord (List a)` needs
    /// `Eq (List a)`, whose `Eq a` `Ord a` entails).
    fn check_superclasses(&mut self) {
        let hir = self.hir;
        // Each instance: its class, its head, its head's variables, and where it is written.
        let written = hir.instances.iter().map(|d| (d.class, d.head, &d.vars[..], d.span));
        let derived = self.derived.iter().map(|d| {
            let item = nuni_ir::ItemRef::new(ItemKind::Union, d.union);
            let union = &hir.unions[d.union as usize];
            let at =
                union.deriving.iter().find(|c| c.0 == d.class).map_or(union.name_span, |c| c.1);
            (d.class, GlobalRef { module: hir.module, item }, &union.params[..], at)
        });
        let all: Vec<_> = written.chain(derived).collect();
        for (class, head, vars, at) in all {
            // A type that cannot derive the class says so already.
            let place = self.span(at);
            if self.diags.iter().any(|d| d.primary == place) {
                continue;
            }
            let con = (self.tycon)(hir, head);
            let Some(own) = self.instances.get(&(class, con)).cloned() else { continue };
            for sup in self.supers(class) {
                let msg = match self.instances.get(&(sup, con)) {
                    None => Some(messages::superclass_instance(
                        self.class_name(class),
                        self.class_name(sup),
                        self.interner.resolve(con.name),
                    )),
                    Some(context) => context.iter().find_map(|&(needed, k)| {
                        let var = vars.get(k as usize)?;
                        let given: Vec<GlobalRef> =
                            own.iter().filter(|c| c.1 == k).map(|c| c.0).collect();
                        (!self.entails(&given, needed)).then(|| {
                            messages::superclass_context(
                                self.class_name(sup),
                                self.interner.resolve(con.name),
                                self.class_name(needed),
                                self.interner.resolve(*var),
                            )
                        })
                    }),
                };
                if let Some(msg) = msg {
                    self.report(codes::SUPERCLASS_INSTANCE, at, &msg);
                }
            }
        }
    }

    /// Class `c` of this module.
    pub(super) fn local_class(&self, c: u32) -> GlobalRef {
        GlobalRef { module: self.hir.module, item: nuni_ir::ItemRef::new(ItemKind::Class, c) }
    }

    /// The direct superclasses of `class`.
    fn supers(&self, class: GlobalRef) -> Vec<GlobalRef> {
        let i = class.item.index() as usize;
        if class.module == self.hir.module {
            return self
                .hir
                .classes
                .get(i)
                .map_or(Vec::new(), |c| c.supers.iter().map(|s| s.class).collect());
        }
        let class = self.ifaces.get(&class.module).and_then(|f| f.classes.get(i));
        class.map_or(Vec::new(), |c| c.supers.clone())
    }

    /// The name of `class`, for messages.
    pub(super) fn class_name(&self, class: GlobalRef) -> &str {
        let i = class.item.index() as usize;
        let name = if class.module == self.hir.module {
            self.hir.classes.get(i).map(|c| c.name)
        } else {
            self.ifaces.get(&class.module).and_then(|f| f.classes.get(i)).map(|c| c.name)
        };
        name.map_or("?", |n| self.interner.resolve(n))
    }

    /// Whether `given`, classes on one type, entail `wanted` on it: one of them is `wanted` or
    /// has it among its superclasses, directly or not.
    fn entails(&self, given: &[GlobalRef], wanted: GlobalRef) -> bool {
        let mut seen: Vec<GlobalRef> = Vec::new();
        let mut stack = given.to_vec();
        while let Some(c) = stack.pop() {
            if c == wanted {
                return true;
            }
            if !seen.contains(&c) {
                seen.push(c);
                stack.extend(self.supers(c));
            }
        }
        false
    }

    /// The context written on annotation `ann`, its variables as `names` maps them.
    pub(super) fn written_context(
        &self,
        ann: AnnId,
        names: &HashMap<Symbol, Var>,
    ) -> Vec<(GlobalRef, Var)> {
        let context = self.hir.context(ann).iter();
        context.filter_map(|c| Some((c.class, *names.get(&c.var)?))).collect()
    }

    /// The type and the context of instance `i`'s definition of `method`: the method's scheme
    /// with the class's variable the instance's head, over the head's variables, then the
    /// method's others; the instance's context, then the method's own.
    fn instance_method(&mut self, i: u32, method: GlobalRef) -> Signed {
        let hir = self.hir;
        let d = &hir.instances[i as usize];
        let mut order: Vec<(Symbol, Var)> =
            d.vars.iter().map(|&name| (name, self.fresh(Content::Rigid(name)))).collect();
        let head_vars: Vec<Var> = order.iter().map(|&(_, v)| v).collect();
        let con = (self.tycon)(hir, d.head);
        for (k, &kind) in self.higher.get(&con).into_iter().flatten().enumerate() {
            if let Some(&v) = head_vars.get(k) {
                self.rigid_kind.insert(v, kind);
            }
        }
        let head = self.app(con, &head_vars);
        let mut context: Vec<(GlobalRef, Var)> = d
            .context
            .iter()
            .filter_map(|c| Some((c.class, order.iter().find(|o| o.0 == c.var)?.1)))
            .collect();
        let k = method.item.index() as usize;
        let local = method.module == hir.module;
        // Each quantifier's name, the class's variable first.
        let (quants, own): (Vec<Symbol>, Vec<Pred>) = if local {
            let quants = self.gen_vars(self.method_gen[k]).into_iter().map(|g| {
                match self.content[g] {
                    Content::Rigid(name) => name,
                    _ => nuni_base::NO_NAME,
                }
            });
            (quants.collect(), self.method_context[k].clone())
        } else {
            let iface = self.ifaces[&method.module];
            let scheme = iface.methods[k].scheme;
            let quants = iface.quantifiers(scheme).iter().map(|&q| match iface.types.view(q) {
                TypeView::Var { name, .. } => name.unwrap_or(nuni_base::NO_NAME),
                _ => nuni_base::NO_NAME,
            });
            (quants.collect(), iface.context(scheme).to_vec())
        };
        let mut images = vec![head];
        for &name in quants.iter().skip(1) {
            let v = self.fresh(Content::Rigid(name));
            images.push(v);
            order.push((name, v));
        }
        let ty = if local {
            let vars = self.gen_vars(self.method_gen[k]);
            self.copy_with(self.method_var[k], &vars, &images)
        } else {
            let scheme = self.ifaces[&method.module].methods[k].scheme;
            self.import_scheme(method.module, scheme, &images)
        };
        context.extend(
            own.iter()
                .filter(|p| p.var != 0)
                .filter_map(|p| Some((p.class, *images.get(p.var as usize)?))),
        );
        Signed { ty, context, order: Some(order) }
    }

    /// The type of a whole literal or a negation at `at`: a fresh variable of class `Num`, or
    /// `Int` where the module does not see the class (a program without the core library).
    pub(super) fn number(&mut self, at: ByteRange) -> Var {
        let Some(&num) = self.core_ref.get(&CoreClass::Num) else {
            return self.app(TyCon::INT, &[]);
        };
        let v = self.flex();
        self.need(num, v, at);
        v
    }

    /// Adds the predicate `class` on `var`, needed at `at`.
    pub(super) fn need(&mut self, class: GlobalRef, var: Var, at: ByteRange) {
        if self.core_ref.get(&CoreClass::Num) == Some(&class) {
            let r = self.find(var);
            if self.content[r] == Content::Flex {
                self.numeric.insert(r);
            }
        }
        self.pending.push(Pending { class, var, at });
    }

    /// Adds `context`, over `vars`, needed at `at`.
    pub(super) fn need_all(&mut self, context: &[Pred], vars: &[Var], at: ByteRange) {
        for p in context {
            if let Some(&v) = vars.get(p.var as usize) {
                self.need(p.class, v, at);
            }
        }
    }

    /// Reduces the predicates added since `mark` to predicates on flexible variables, each
    /// once: one on a constructor-headed type by its instance, one on an annotation's variable
    /// checked against the given contexts. What cannot hold is reported where it was needed.
    pub(super) fn reduce(&mut self, mark: usize) -> Vec<Pending> {
        let mut work = self.pending.split_off(mark);
        let mut atoms: Vec<Pending> = Vec::new();
        // Each predicate once: a type's parts may share types (`( x, x )`), and reducing the
        // shared ones again would take time exponential in the type's depth.
        let mut seen = HashSet::default();
        let mut failed = HashSet::default();
        let mut k = 0;
        while k < work.len() {
            let p = work[k];
            k += 1;
            self.work += 1;
            let r = self.find(p.var);
            if !seen.insert((p.class, r)) {
                continue;
            }
            match self.resolved(r) {
                Content::Error => {}
                Content::Flex => {
                    if !atoms.iter().any(|a| a.class == p.class && a.var == r) {
                        atoms.push(Pending { var: r, ..p });
                    }
                }
                Content::Rigid(..) => {
                    if !self.entailed(p.class, r) {
                        let shown = self.show_types(&[r]).remove(0);
                        let msg = messages::missing_context(self.class_name(p.class), &shown);
                        let said =
                            messages::missing_context_at_length(self.class_name(p.class), &shown);
                        let fix = self.add_constraint(p.class, r, &shown);
                        self.report_at_length(codes::MISSING_CONTEXT, p.at, &msg, said);
                        self.diags.last_mut().expect("just reported").fixes.extend(fix);
                    }
                }
                Content::App(c, args) => {
                    match self.instances.get(&(p.class, self.cons[c as usize])) {
                        Some(context) if context.iter().all(|&(_, k)| k < args.len()) => {
                            for &(class, k) in &context.clone() {
                                work.push(Pending { class, var: self.pool[args.at(k)], ..p });
                            }
                        }
                        _ => self.unsatisfied(p, r, &mut failed, messages::no_instance),
                    }
                }
                // An applied variable an enclosing definition fixes may still become a
                // constructor's application there; any other never has an instance (a context
                // constrains variables only).
                Content::VarApp(f, _) => {
                    let h = self.find(f);
                    let outer = self.cur_level;
                    if outer != Level::TOP
                        && self.content[h] == Content::Flex
                        && self.level[h] <= outer
                    {
                        self.pending.push(Pending { var: r, ..p });
                    } else {
                        self.unsatisfied(p, r, &mut failed, messages::applied_variable);
                    }
                }
                Content::Fn(..) => {
                    self.unsatisfied(p, r, &mut failed, messages::no_function_instance)
                }
                // A core class's structural instance: the parts', and a record's row's.
                Content::Tuple(parts) if self.structural(p.class) => {
                    work.extend(self.members(parts).into_iter().map(|var| Pending { var, ..p }));
                }
                Content::Record(fields, ext) if self.structural(p.class) => {
                    let parts: Vec<Var> =
                        self.fields(fields).iter().map(|&(_, v)| v).chain([ext]).collect();
                    work.extend(parts.into_iter().map(|var| Pending { var, ..p }));
                }
                Content::EmptyRecord | Content::Unit if self.structural(p.class) => {}
                Content::Tuple(..) | Content::Record(..) | Content::EmptyRecord | Content::Unit => {
                    self.unsatisfied(p, r, &mut failed, messages::no_structural_instance)
                }
            }
        }
        atoms
    }

    /// Reports predicate `p` on `r`, which no instance satisfies, worded by `message` (the
    /// class and the type), a literal's in its own words; unless a predicate on `r` was
    /// reported already (`failed`).
    fn unsatisfied(
        &mut self,
        p: Pending,
        r: Var,
        failed: &mut HashSet<Var>,
        message: fn(&str, &str) -> String,
    ) {
        if !failed.insert(r) {
            return;
        }
        let shown = self.show_types(&[r]).remove(0);
        let class = self.class_name(p.class);
        let msg = match self.core_class.get(&p.class) {
            Some(CoreClass::Num) => messages::not_a_number(&shown),
            Some(CoreClass::Eq) => messages::not_comparable(&shown),
            Some(CoreClass::Ord) => messages::not_ordered(&shown),
            _ => message(class, &shown),
        };
        // The lines of a `do` need the same of one type at one place, its `do`.
        let at = self.span(p.at);
        if self.diags.iter().any(|d| d.primary == at && d.message == msg) {
            return;
        }
        let core = self.core_class.get(&p.class).copied();
        let said = messages::no_instance_at_length(core, class, &shown);
        self.report_at_length(codes::NO_INSTANCE, p.at, &msg, said);
    }

    /// Adds `class` on the rigid variable `r`, called `var`, to its annotation's context.
    fn add_constraint(&self, class: GlobalRef, r: Var, var: &str) -> Option<Fix> {
        let ann = *self.annotated.get(&r)?;
        let new = messages::constraint(self.class_name(class), var);
        let at = |k: u32, text: String| (self.span(ByteRange { start: k, end: k }), text);
        let written = &self.hir.written_contexts;
        let written = &written[written.binary_search_by_key(&ann, |t| t.0).ok()?].1;
        let edits = match &written.constraints[..] {
            [] => vec![at(written.tipe, messages::context_of(&new))],
            [only] => {
                vec![
                    at(only.start, "(".into()),
                    at(only.end, messages::next_in_context(&new) + ")"),
                ]
            }
            [.., last] => vec![at(last.end, messages::next_in_context(&new))],
        };
        Some(Fix { title: messages::add_constraint(&new), edits })
    }

    /// Whether `class` on the rigid variable `r` follows from the given contexts.
    fn entailed(&mut self, class: GlobalRef, r: Var) -> bool {
        let givens = self.givens.clone();
        let on_r: Vec<GlobalRef> =
            givens.into_iter().filter(|&(_, v)| self.find(v) == r).map(|(c, _)| c).collect();
        self.entails(&on_r, class)
    }

    /// No constrained variable of `atoms` is generalized by the group being closed: it stays
    /// at the enclosing level, the current one, its predicates passed out.
    pub(super) fn restrict(&mut self, atoms: &[Pending]) {
        for a in atoms {
            let r = self.find(a.var);
            if self.content[r] == Content::Flex && self.level[r] > self.cur_level {
                self.level[r] = self.cur_level;
            }
        }
    }

    /// What is left of `atoms` once their group is generalized (or their annotated body
    /// checked), the current level the enclosing one: a predicate on a variable a member
    /// generalized is in that member's context; one on a variable of the enclosing level
    /// passes to the enclosing group; at the top level, or on a variable no member's type has,
    /// a number's variable becomes `Int` if that meets its predicates, and any other is
    /// ambiguous, reported unless the group is `quiet` (it met an error, which may be the
    /// cause).
    pub(super) fn pass_out(&mut self, atoms: Vec<Pending>, quiet: bool) {
        for i in 0..atoms.len() {
            let a = atoms[i];
            let r = self.find(a.var);
            if self.content[r] != Content::Flex || self.level[r] == Level::GENERIC {
                continue;
            }
            if self.level[r] <= self.cur_level && self.cur_level != Level::TOP {
                self.pending.push(a);
                continue;
            }
            let on_r: Vec<GlobalRef> =
                atoms.iter().filter(|b| self.find(b.var) == r).map(|b| b.class).collect();
            if let Some(t) = self.default(&on_r) {
                let _ = self.unify(r, t, 0);
                continue;
            }
            if !quiet {
                let shown = self.show_types(&[r]).remove(0);
                let msg = messages::ambiguous(self.class_name(a.class), &shown);
                let said = messages::ambiguous_at_length(self.class_name(a.class));
                self.report_at_length(codes::AMBIGUOUS_TYPE, a.at, &msg, said);
            }
            // Reported once: its other predicates fall silent on the poisoned variable.
            let error = self.fresh(Content::Error);
            let _ = self.unify(r, error, 0);
        }
    }

    /// The type a variable with the classes `on` defaults to: `Int` if it is a number's and
    /// `Int` has an instance of each, or `()` if it is only compared or written (`[] == []`),
    /// but not read: what is read should be a type somebody chose.
    fn default(&mut self, on: &[GlobalRef]) -> Option<Var> {
        let number = self.core_ref.get(&CoreClass::Num).is_some_and(|r| on.contains(r));
        if number && on.iter().all(|&c| self.instances.contains_key(&(c, TyCon::INT))) {
            return Some(self.app(TyCon::INT, &[]));
        }
        let read = self.core_ref.get(&CoreClass::Decode).is_some_and(|r| on.contains(r));
        (!read && on.iter().all(|&c| self.structural(c))).then(|| self.node(Content::Unit))
    }
}
