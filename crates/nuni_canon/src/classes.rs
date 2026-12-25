//! Classes: their declarations and methods (`names.class`), contexts (`names.context`), and the
//! classes a union derives (`names.deriving`). A class's name lives in the module's class
//! namespace, apart from its types but never named like one of them; its methods are values of
//! the module.

use nuni_base::{ByteRange, Symbol, codes, graph};
use nuni_ir::{
    ClassDecl, Constraint, GlobalRef, ItemKind, ItemRef, MethodDecl, Owner, Visibility, inside,
};
use nuni_syntax::NodeId;
use nuni_syntax::ast::{self, Type};

use super::messages::{self, Constrained, Subject};
use super::{Lower, NO_NAME, env};

/// One method of a class as written: its annotation, and its `ValueDecl` when it has a default
/// definition.
struct MethodNode<'t> {
    annotation: Option<ast::Annotation<'t>>,
    default: Option<ast::ValueDecl<'t>>,
}

impl MethodNode<'_> {
    /// The method's name token: the annotation's, else (in recovery) the definition's.
    fn name_token(&self) -> Option<u32> {
        self.annotation.and_then(|a| a.name()).or_else(|| self.default?.name())
    }
}

impl<'a> Lower<'a> {
    /// A class's methods as written, in order; one the parser could not name (in recovery)
    /// is left out.
    fn method_nodes(&self, c: ast::ClassDecl<'a>) -> Vec<MethodNode<'a>> {
        let t = self.c.tree;
        let mut nodes = Vec::new();
        c.methods_into(&mut nodes);
        nodes
            .into_iter()
            .filter_map(|n| match ast::ValueDecl::cast(t, n) {
                Some(d) => Some(MethodNode { annotation: d.annotation(), default: Some(d) }),
                None => Some(MethodNode {
                    annotation: Some(ast::Annotation::cast(t, n)?),
                    default: None,
                }),
            })
            .filter(|m| m.name_token().and_then(|k| self.sym_of(k)).is_some())
            .collect()
    }

    /// Registers the module's classes: a class named like another class or a type is a clash
    /// (`names.decl.clash`).
    pub(super) fn declare_classes(&mut self, classes: &[ast::ClassDecl<'_>]) {
        for c in classes {
            let (name, name_span) = self.name_at(c.name(), c.syntax().id());
            let var = c.var().and_then(|k| self.sym_of(k)).map_or(NO_NAME, |s| s.1);
            let item = ItemRef::new(ItemKind::Class, self.hir.classes.len() as u32);
            self.hir.classes.push(ClassDecl {
                name,
                name_span,
                var,
                supers: Vec::new(),
                methods: Vec::new(),
                visibility: Visibility::Private,
            });
            let clash = self.declare(|l| &mut l.top_classes, item, name, name_span);
            let type_clash = name != NO_NAME
                && !inside(&self.hir.flagged, name_span)
                && self.top_types.get(&name).is_some_and(|t| !self.poisoned.contains(t));
            if clash || type_clash {
                let msg = messages::duplicate_class(self.text(name));
                self.names(codes::DUPLICATE_TYPE, name_span, msg);
            }
        }
    }

    /// Registers the classes' methods among the module's values, after its own definitions (a
    /// method named like one is a clash), and their default definitions.
    pub(super) fn declare_methods(&mut self, classes: &[ast::ClassDecl<'a>]) {
        let mut k = 0;
        for (i, &c) in classes.iter().enumerate() {
            for m in self.method_nodes(c) {
                let (name, name_span) = self.name_at(m.name_token(), c.syntax().id());
                let default = m.default.map(|d| {
                    let idx = self.push_def(name, name_span, Owner::Class);
                    self.members.push((idx, d.syntax().id()));
                    idx
                });
                // The annotation is lowered once the module's types are known.
                let annotation = self.push_ann(nuni_ir::AnnKind::Error, name_span);
                let method = MethodDecl { name, name_span, annotation, default };
                self.hir.classes[i].methods.push(method);
                self.declare_value(ItemRef::new(ItemKind::Method, k), name, name_span);
                k += 1;
            }
        }
    }

    /// Resolves the classes' superclasses and methods' annotations: a superclass constrains
    /// the class's variable, which every method's type mentions and no method's context
    /// constrains, and no class is its own superclass, directly or not (`names.class`).
    pub(super) fn define_classes(&mut self, classes: &[ast::ClassDecl<'a>]) {
        for (i, &c) in classes.iter().enumerate() {
            let var = self.hir.classes[i].var;
            if let Some(context) = c.context() {
                let supers = self.context(context, |v| v == var, Constrained::Class);
                self.hir.classes[i].supers = supers;
            }
        }
        self.superclass_cycles();
        for (i, &c) in classes.iter().enumerate() {
            let var = self.hir.classes[i].var;
            for (k, m) in self.method_nodes(c).into_iter().enumerate() {
                let Some(a) = m.annotation else { continue };
                let Some(ann) = self.annotation(a) else { continue };
                let method = &mut self.hir.classes[i].methods[k];
                method.annotation = ann;
                let (name, name_span, default) = (method.name, method.name_span, method.default);
                if let Some(d) = default {
                    self.hir.defs[d].annotation = Some(ann);
                }
                let mut vars = Vec::new();
                if let Some(tipe) = a.tipe() {
                    self.type_vars(tipe, &mut vars);
                }
                if var != NO_NAME && !vars.iter().any(|&(v, _)| v == var) {
                    let msg = messages::method_without_class_var(self.text(name), self.text(var));
                    self.names(codes::CLASS_VARIABLE, name_span, msg);
                }
                let constrained = self.hir.context(ann).iter().find(|c| c.var == var);
                if let Some(&Constraint { span, .. }) = constrained {
                    let msg = messages::method_constrains_class_var(self.text(var));
                    self.names(codes::CLASS_VARIABLE, span, msg);
                }
            }
        }
    }

    /// Reports each cycle of the module's classes through their superclasses (a class's
    /// superclasses are its module's or its imports', so a cycle is one module's), at its first
    /// class, and drops the superclasses that close it.
    fn superclass_cycles(&mut self) {
        let module = self.hir.module;
        let local = |g: GlobalRef| {
            (g.module == module && g.item.kind() == ItemKind::Class).then(|| g.item.index())
        };
        let edges: Vec<Vec<u32>> = (self.hir.classes.iter())
            .map(|c| c.supers.iter().filter_map(|s| local(s.class)).collect())
            .collect();
        for scc in graph::sccs(&edges).cycles() {
            let mut scc = scc.to_vec();
            scc.sort_unstable();
            let first = &self.hir.classes[scc[0] as usize];
            let name = self.text(first.name).to_owned();
            let others: Vec<&str> =
                scc[1..].iter().map(|&k| self.text(self.hir.classes[k as usize].name)).collect();
            let msg = messages::superclass_cycle(&name, &others);
            self.names(codes::SUPERCLASS_CYCLE, first.name_span, msg);
            for &k in &scc {
                let supers = &mut self.hir.classes[k as usize].supers;
                supers.retain(|s| local(s.class).is_none_or(|j| !scc.contains(&j)));
            }
        }
    }

    /// The classes each union's deriving clause names (`names.deriving`), each once
    /// (`names.instance.duplicate`).
    pub(super) fn deriving(&mut self, unions: &[ast::CustomType<'_>]) {
        let mut tokens = Vec::new();
        for (u, d) in unions.iter().enumerate() {
            let Some(clause) = d.deriving() else { continue };
            clause.classes_into(&mut tokens);
            for &k in &tokens {
                let Some(class) = self.class_ref(k) else { continue };
                let at = self.token_bytes(k);
                let union = &self.hir.unions[u];
                if union.deriving.iter().any(|c| c.0 == class) {
                    let class_name = self.sym_of(k).map_or(NO_NAME, |s| s.1);
                    let msg = messages::duplicate_instance(
                        self.text(class_name),
                        self.text(union.name),
                        self.text(self.c.canonical.module),
                    );
                    self.names(codes::DUPLICATE_INSTANCE, at, msg);
                } else {
                    self.hir.unions[u].deriving.push((class, at));
                }
            }
        }
    }

    /// A class by name token: the module's own, else an imported one, in the class namespace.
    pub(super) fn class_ref(&mut self, tok: u32) -> Option<GlobalRef> {
        let (qual, name) = self.sym_of(tok)?;
        let at = self.token_bytes(tok);
        self.find_named(|l| &l.top_classes, env::Ns::Classes, Subject::Class, qual, name, at)
    }

    /// A context's constraints, each a class on a type variable that `within` accepts
    /// (`names.context`); `what` says whose context it is, for the messages.
    pub(super) fn context(
        &mut self,
        context: ast::Context<'_>,
        within: impl Fn(Symbol) -> bool,
        what: Constrained,
    ) -> Vec<Constraint> {
        let t = self.c.tree;
        let mut nodes = Vec::new();
        context.constraints_into(&mut nodes);
        let mut out = Vec::new();
        for c in nodes.into_iter().filter_map(|n| ast::Constraint::cast(t, n)) {
            let (Some(tok), Some(arg)) = (c.class(), c.arg()) else { continue };
            let Some(class) = self.class_ref(tok) else { continue };
            match self.bare_var(arg) {
                Some((var, _)) if within(var) => {
                    out.push(Constraint { class, var, span: t.extent(c.syntax().id()) });
                }
                Some((var, at)) => {
                    let msg = messages::context_variable(what, self.text(var));
                    self.names(codes::CONTEXT_VARIABLE, at, msg);
                }
                None => {
                    let at = t.extent(arg);
                    self.names(codes::CONTEXT_VARIABLE, at, messages::CONSTRAINT_NOT_VARIABLE);
                }
            }
        }
        out
    }

    /// Type `id` if it is a type variable, maybe in parentheses: its name and byte range.
    pub(super) fn bare_var(&self, id: NodeId) -> Option<(Symbol, ByteRange)> {
        match Type::of(self.c.tree, id) {
            Type::Var(v) => {
                let k = v.name()?;
                Some((self.sym_of(k)?.1, self.token_bytes(k)))
            }
            Type::Paren(p) => self.bare_var(p.inner()?),
            _ => None,
        }
    }
}
