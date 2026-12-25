//! Instances: the head (`names.instance.head`), the context, the methods resolved through the
//! class (`names.instance.methods`), and coherence as far as names decide it: the orphan rule
//! (`names.instance.orphan`) and one instance per class and type constructor
//! (`names.instance.duplicate`).
//!
//! By the orphan rule two instances of one class and type can only live in the class's module
//! and the type's home, and the module declaring the second imports the other: so each module
//! checks its own instances against its own and against the other home's interface, if it
//! imports that module.

use nuni_base::hash::FxHashSet as HashSet;
use nuni_base::{ByteRange, Symbol, codes};
use nuni_ir::{inside, DefIndex, GlobalRef, InstanceDecl, ItemKind, ItemRef, ModuleName, Owner};
use nuni_syntax::NodeId;
use nuni_syntax::ast::{self, Type};

use super::Lower;
use super::messages::{self, Constrained};

/// A method of a class as an instance sees it.
struct ClassMethod {
    name: Symbol,
    method: GlobalRef,
    has_default: bool,
}

impl<'a> Lower<'a> {
    /// Resolves the module's instances; their methods' bodies are lowered with the module's
    /// other definitions.
    pub(super) fn instances(&mut self, instances: &[ast::InstanceDecl<'a>]) {
        let t = self.c.tree;
        for &i in instances {
            let Some(head) = i.head() else { continue };
            let span = t.extent(head.syntax().id());
            let (Some(class_tok), Some(arg)) = (head.class(), head.arg()) else { continue };
            let Some(class) = self.class_ref(class_tok) else { continue };
            let (class_name, of_class) = self.class_methods(class);
            let methods = self.instance_methods(i, class_name, &of_class, span);
            let Some((head, vars)) = self.instance_head(arg) else { continue };
            let context = match i.context() {
                Some(c) => self.context(c, |v| vars.contains(&v), Constrained::Instance),
                None => Vec::new(),
            };
            self.coherent(class, class_name, head, span);
            self.hir.instances.push(InstanceDecl { class, head, vars, context, methods, span });
        }
    }

    /// The instance's method definitions, each a method of its class (`class_name`, with
    /// methods `of_class`) defined once (`NOT_A_METHOD`, `DUPLICATE_METHOD`), and every method
    /// without a default defined (`MISSING_METHOD`, at the head, `span`).
    fn instance_methods(
        &mut self,
        i: ast::InstanceDecl<'a>,
        class_name: Symbol,
        of_class: &[ClassMethod],
        span: ByteRange,
    ) -> Vec<(GlobalRef, DefIndex)> {
        let t = self.c.tree;
        let mut nodes = Vec::new();
        i.methods_into(&mut nodes);
        let mut out: Vec<(GlobalRef, DefIndex)> = Vec::new();
        for d in nodes.into_iter().filter_map(|n| ast::ValueDecl::cast(t, n)) {
            let (name, at) = self.name_at(d.name_token(), d.syntax().id());
            let Some(m) = of_class.iter().find(|m| m.name == name) else {
                if name != super::NO_NAME {
                    let msg = messages::not_a_method(self.text(name), self.text(class_name));
                    self.names(codes::NOT_A_METHOD, at, msg);
                }
                continue;
            };
            if out.iter().any(|&(g, _)| g == m.method) {
                let msg = messages::duplicate_method(self.text(name));
                self.names(codes::DUPLICATE_METHOD, at, msg);
                continue;
            }
            let idx = self.push_def(name, at, Owner::Instance);
            self.members.push((idx, d.syntax().id()));
            out.push((m.method, idx));
        }
        let missing: Vec<&str> = of_class
            .iter()
            .filter(|m| !m.has_default && out.iter().all(|&(g, _)| g != m.method))
            .map(|m| self.text(m.name))
            .collect();
        if !missing.is_empty() {
            let msg = messages::missing_methods(self.text(class_name), &missing);
            self.names(codes::MISSING_METHOD, span, msg);
        }
        out
    }

    /// A class's name and its methods, the module's own or an imported one's.
    fn class_methods(&self, class: GlobalRef) -> (Symbol, Vec<ClassMethod>) {
        let i = class.item.index() as usize;
        let method = |k: usize| GlobalRef {
            module: class.module,
            item: ItemRef::new(ItemKind::Method, k as u32),
        };
        if class.module == self.c.module {
            let first: usize = self.hir.classes[..i].iter().map(|c| c.methods.len()).sum();
            let c = &self.hir.classes[i];
            let methods = c.methods.iter().enumerate().map(|(k, m)| ClassMethod {
                name: m.name,
                method: method(first + k),
                has_default: m.default.is_some(),
            });
            (c.name, methods.collect())
        } else {
            let iface = self.foreign.interfaces[&class.module];
            let c = &iface.classes[i];
            let methods = c.methods.iter().map(|&k| ClassMethod {
                name: iface.methods[k as usize].name,
                method: method(k as usize),
                has_default: iface.methods[k as usize].default.is_some(),
            });
            (c.name, methods.collect())
        }
    }

    /// An instance's head: a union or primitive type, maybe in parentheses, applied to
    /// distinct type variables, maybe fewer than its parameters (`names.instance.head`).
    fn instance_head(&mut self, id: NodeId) -> Option<(GlobalRef, Vec<Symbol>)> {
        let t = self.c.tree;
        let at = t.extent(id);
        let bad = |l: &mut Self, msg| {
            l.names(codes::INSTANCE_HEAD, at, msg);
            None
        };
        let c = match Type::of(t, id) {
            Type::Paren(p) => return self.instance_head(p.inner()?),
            Type::Con(c) => c,
            _ => return bad(self, messages::INSTANCE_HEAD),
        };
        let tok = c.name()?;
        let (head, arity) = self.type_head(tok, self.token_bytes(tok))?;
        if head.item.kind() == ItemKind::Alias {
            return bad(self, messages::INSTANCE_HEAD_ALIAS);
        }
        let mut args = Vec::new();
        c.args_into(&mut args);
        if args.len() > arity {
            let name = self.tycon_of(head).name;
            let msg = messages::type_arity(self.text(name), arity, args.len());
            self.names(codes::TYPE_ARITY, at, msg);
            return None;
        }
        let mut seen = HashSet::default();
        let vars: Option<Vec<Symbol>> = args
            .iter()
            .map(|&a| self.bare_var(a).map(|v| v.0).filter(|&v| seen.insert(v)))
            .collect();
        match vars {
            Some(vars) => Some((head, vars)),
            None => bad(self, messages::INSTANCE_HEAD),
        }
    }

    /// The orphan rule and one instance per class and type constructor, for an instance of
    /// `class` (named `class_name`) for `head` at `span`.
    fn coherent(&mut self, class: GlobalRef, class_name: Symbol, head: GlobalRef, span: ByteRange) {
        let tycon = self.tycon_of(head);
        let class_home = self.canonical_of(class);
        let type_home = tycon.home();
        let here = self.c.canonical;
        let type_name = tycon.name;
        if here != class_home && here != type_home {
            let msg = messages::orphan_instance(
                self.text(class_name),
                self.text(class_home.module),
                self.text(type_name),
                self.text(type_home.module),
            );
            self.names(codes::ORPHAN_INSTANCE, span, msg);
            return;
        }
        let derived = head.module == self.c.module
            && head.item.kind() == ItemKind::Union
            && (self.hir.unions[head.item.index() as usize].deriving.iter()).any(|c| c.0 == class);
        // One with an error in its text gives way to the next.
        let whole = |i: &InstanceDecl| !inside(&self.hir.flagged, i.span);
        let own = derived
            || (self.hir.instances.iter())
                .any(|i| i.class == class && i.head == head && whole(i));
        let other = if here == class_home { type_home } else { class_home };
        let elsewhere = self.foreign.interfaces.values().any(|iface| {
            iface.canonical == other
                && iface.instances.iter().any(|i| i.class == class && i.head == tycon)
        });
        if own || elsewhere {
            let home = if own { here } else { other };
            let msg = messages::duplicate_instance(
                self.text(class_name),
                self.text(type_name),
                self.text(home.module),
            );
            self.names(codes::DUPLICATE_INSTANCE, span, msg);
        }
    }

    /// The canonical name of the module defining `g`.
    fn canonical_of(&self, g: GlobalRef) -> ModuleName {
        if g.module == self.c.module {
            self.c.canonical
        } else {
            self.foreign.interfaces[&g.module].canonical
        }
    }
}
