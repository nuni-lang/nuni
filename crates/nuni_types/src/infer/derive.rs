//! Deriving (`types.deriving`): a custom type's deriving clause gives it an instance of each
//! class it names, which must be a core class (`CoreClass`). The instance's context is
//! inferred: the class on every constructor field, reduced by the instances the module sees
//! (`reduce`), leaves predicates on the type's parameters, and those are the context. A field the
//! class cannot hold on (a function, a type without the instance) is an error at the clause, and
//! so is a predicate left on anything but a parameter (`Eq (f a)` for a parameter `f` applied).
//!
//! `Eq` needs no clause: every custom type without an instance of its own has it if its fields
//! allow it, and is left without where they do not. A type of the core library that only names
//! what the runtime holds (`type Cell a = Cell`) has an instance only if one is written.
//!
//! A type's fields may mention the type itself, or other types of the module that derive, so
//! the contexts are solved together: each starts empty and is recomputed with the others' until
//! none changes. Contexts only grow, each within its classes on its parameters, and instances
//! that cannot be only go, so this ends.

use super::*;

/// An instance a type of the module may have: its union, its class, and where the class is
/// written, unless it is an `Eq` nothing asks for.
type Wanted = (u32, GlobalRef, Option<ByteRange>);

impl Infer<'_> {
    /// The instances the module's types derive, with their contexts: in [`Infer::instances`]
    /// for the module's inference, and in `derived` for its interface.
    pub(super) fn derive(&mut self) {
        let hir = self.hir;
        let head = |u: u32| {
            let item = nuni_ir::ItemRef::new(ItemKind::Union, u);
            (self.tycon)(hir, GlobalRef { module: hir.module, item })
        };
        let eq = self.core_class.iter().find(|c| *c.1 == CoreClass::Eq).map(|c| *c.0);
        let mut wanted: Vec<Wanted> = Vec::new();
        for (u, union) in hir.unions.iter().enumerate() {
            for &(class, at) in &union.deriving {
                if self.structural(class) {
                    wanted.push((u as u32, class, Some(at)));
                } else {
                    let msg = messages::not_derivable(self.class_name(class));
                    self.report(codes::BAD_DERIVING, at, &msg);
                }
            }
            let u = u as u32;
            if let Some(eq) = eq
                && !self.instances.contains_key(&(eq, head(u)))
                && !union.deriving.iter().any(|d| d.0 == eq)
                && !self.runtimes_own(union)
            {
                wanted.push((u, eq, None));
            }
        }
        // Types of one name, which is reported, are one to those that use it: the first has the
        // instance.
        let mut seen = HashSet::default();
        wanted.retain(|&(u, class, _)| seen.insert((class, head(u))));
        for &(u, class, _) in &wanted {
            self.instances.insert((class, head(u)), Vec::new());
        }
        loop {
            let reported = self.diags.len();
            let mut changed = false;
            wanted.retain(|&(u, class, at)| {
                let before = self.diags.len();
                let context = self.derived_context(u, class, at.unwrap_or_default());
                if at.is_none() && self.diags.len() > before {
                    self.diags.truncate(before);
                    self.instances.remove(&(class, head(u)));
                    changed = true;
                    return false;
                }
                let slot = self.instances.get_mut(&(class, head(u))).expect("registered above");
                if *slot != context {
                    *slot = context;
                    changed = true;
                }
                true
            });
            if !changed {
                break;
            }
            // Only the last round's verdicts stand.
            self.diags.truncate(reported);
        }
        self.derived = wanted
            .iter()
            .map(|&(union, class, _)| {
                let context = self.instances[&(class, head(union))].clone();
                Derived { union, class, context }
            })
            .collect();
    }

    /// Whether `union` is a type of the core library that only names what the runtime holds.
    fn runtimes_own(&self, union: &nuni_ir::UnionDecl) -> bool {
        (self.canonical.author, self.canonical.project) == (Symbol::NUNI, Symbol::CORE)
            && matches!(&union.ctors[..], [only] if only.name == union.name && only.args.len == 0)
    }

    /// The context union `u`'s derived instance of `class` needs under the derived contexts so
    /// far, each predicate a class on a parameter by position, in a fixed order. What cannot
    /// hold is reported at `at`, the class in the clause.
    fn derived_context(
        &mut self,
        u: u32,
        class: GlobalRef,
        at: ByteRange,
    ) -> Vec<(GlobalRef, u32)> {
        let hir = self.hir;
        let union = &hir.unions[u as usize];
        // One level in, so a predicate on an applied parameter is passed out, not reported.
        let outer = self.cur_level;
        self.cur_level = outer.inner();
        let params = self.flexes(union.params.len());
        let mut names: HashMap<Symbol, Var> =
            union.params.iter().copied().zip(params.iter().copied()).collect();
        let mark = self.pending.len();
        for ctor in &union.ctors {
            for a in hir.ids(ctor.args) {
                let field = self.annotation_type(a, &mut names, 0);
                self.need(class, field, at);
            }
        }
        self.report_cut(at);
        let atoms = self.reduce(mark);
        for p in self.pending.split_off(mark) {
            let shown = self.show_types(&[p.var]).remove(0);
            let msg = messages::derived_context(self.class_name(class), &shown);
            self.report(codes::BAD_DERIVING, at, &msg);
        }
        self.cur_level = outer;
        let params: Vec<Var> = params.into_iter().map(|p| self.find(p)).collect();
        let mut context: Vec<(GlobalRef, u32)> = Vec::new();
        for a in atoms {
            let r = self.find(a.var);
            if let Some(k) = params.iter().position(|&p| p == r) {
                context.push((a.class, k as u32));
            }
        }
        context.sort_by_key(|&(c, k)| (c.module, c.item.index(), c.item.kind() as u8, k));
        context.dedup();
        context
    }
}
