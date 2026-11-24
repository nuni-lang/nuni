//! Semantic analysis of one module: canonicalization, type inference and interface
//! extraction. Pure: no IO, and other modules are seen only through their interfaces.
//!
//! [`analyze`] always produces an interface and a typed IR, even for a broken module:
//! erroneous parts carry the poison type, so dependents can keep checking (I6).

pub mod canon;
pub mod infer;

use std::sync::Arc;

use nuni_base::{Diagnostic, FileId, Interner, ModuleId};
use nuni_ir::{
    DefIndex, IValue, Interface, ItemKind, ItemRef, TypeId, TypeNode, TypeTable, TypedIr,
};
use nuni_syntax::SyntaxTree;

/// What [`analyze`] reads.
pub struct ModuleInput<'a> {
    /// The module's session ID.
    pub module: ModuleId,
    /// Its file, for spans.
    pub file: FileId,
    /// The parsed tree, with name symbols remapped to session IDs.
    pub tree: &'a SyntaxTree,
    /// The session interner (read-only).
    pub interner: &'a Interner,
    /// The module's canonical name (an application's package is `author/project`, as Elm's).
    pub canonical: nuni_ir::ModuleName,
    /// The last phase to run: through `Names`, inference is skipped and every type is the
    /// poison type (the driver's `Options::through`, plan M3-D1).
    pub through: nuni_base::Phase,
}

/// What [`analyze`] produces.
#[derive(Debug)]
pub struct ModuleOutput {
    /// The interface importers see.
    pub interface: Arc<Interface>,
    /// The typed IR.
    pub typed: TypedIr,
    /// Names and Types diagnostics (and Syntax ones Elm reports late, such as annotation
    /// name mismatches).
    pub diagnostics: Vec<Diagnostic>,
}

/// An import Elm adds to every module outside elm/core (`Elm/Compiler/Imports.hs`), before
/// the module's own imports.
#[derive(Clone, Copy, Debug)]
pub struct ImportSpec {
    /// The imported module.
    pub module: &'static str,
    /// Its alias.
    pub alias: Option<&'static str>,
    /// `exposing (..)`.
    pub open: bool,
    /// Exposed types, each with whether its constructors come too (`Maybe(..)`).
    pub types: &'static [(&'static str, bool)],
    /// Exposed operators.
    pub operators: &'static [&'static str],
}

const fn spec(
    module: &'static str,
    alias: Option<&'static str>,
    types: &'static [(&'static str, bool)],
) -> ImportSpec {
    ImportSpec { module, alias, open: false, types, operators: &[] }
}

const DEFAULT_IMPORTS: [ImportSpec; 11] = [
    ImportSpec { open: true, ..spec("Basics", None, &[]) },
    spec("Debug", None, &[]),
    ImportSpec { operators: &["::"], ..spec("List", None, &[]) },
    spec("Maybe", None, &[("Maybe", true)]),
    spec("Result", None, &[("Result", true)]),
    spec("String", None, &[("String", false)]),
    spec("Char", None, &[("Char", false)]),
    spec("Tuple", None, &[]),
    spec("Platform", None, &[("Program", false)]),
    spec("Platform.Cmd", Some("Cmd"), &[("Cmd", false)]),
    spec("Platform.Sub", Some("Sub"), &[("Sub", false)]),
];

/// The imports every module of `package` gets implicitly: none in elm/core
/// (`Parse/Module.hs:80`), Elm's eleven defaults elsewhere. The driver builds the import graph
/// from them and canonicalization resolves names with them, so the two agree.
pub fn default_imports(package: &str) -> &'static [ImportSpec] {
    if package == "elm/core" { &[] } else { &DEFAULT_IMPORTS }
}

/// Canonicalizes, infers and extracts the interface of one module.
pub fn analyze(input: &ModuleInput<'_>) -> ModuleOutput {
    let (hir, mut diagnostics) = canon::canonicalize(input);
    let typed = if input.through >= nuni_base::Phase::Types {
        let (typed, type_diags) = infer::infer(hir, input.file, input.interner);
        diagnostics.extend(type_diags);
        typed
    } else {
        infer::untyped(hir)
    };
    let interface = interface(input, &typed);
    ModuleOutput { interface: Arc::new(interface), typed, diagnostics }
}

/// The interface's own type table: only the types its values' schemes reach, copied once
/// each (sharing preserved) from the module's table, with the schemes rewritten to the new
/// IDs (architecture: Types, "Interfaces"). Linear in the interface's types.
fn interface_types(module: &TypeTable, values: &mut [IValue]) -> TypeTable {
    fn copy(
        src: &TypeTable,
        out: &mut Vec<TypeNode>,
        map: &mut [Option<TypeId>],
        id: TypeId,
    ) -> TypeId {
        if let Some(t) = map[id.0 as usize] {
            return t;
        }
        let node = match src.get(id).clone() {
            TypeNode::App(c, args) => {
                TypeNode::App(c, args.into_iter().map(|a| copy(src, out, map, a)).collect())
            }
            TypeNode::Tuple(xs) => {
                TypeNode::Tuple(xs.iter().map(|&a| copy(src, out, map, a)).collect())
            }
            TypeNode::Record(r) => TypeNode::Record(Box::new(nuni_ir::RecordType {
                fields: r.fields.iter().map(|&(f, t)| (f, copy(src, out, map, t))).collect(),
                ext: r.ext.map(|e| copy(src, out, map, e)),
            })),
            TypeNode::Alias(a) => TypeNode::Alias(Box::new(nuni_ir::AliasType {
                con: a.con,
                args: a.args.iter().map(|&x| copy(src, out, map, x)).collect(),
                actual: copy(src, out, map, a.actual),
            })),
            TypeNode::Fn(a, b) => {
                let a = copy(src, out, map, a);
                TypeNode::Fn(a, copy(src, out, map, b))
            }
            leaf @ (TypeNode::Var { .. } | TypeNode::Unit | TypeNode::Error) => leaf,
        };
        // Distinct source nodes map to distinct copies, so no dedup is needed.
        let t = TypeId(out.len() as u32);
        out.push(node);
        map[id.0 as usize] = Some(t);
        t
    }
    let mut out = Vec::new();
    let mut map = vec![None; module.len()];
    for v in values {
        v.scheme.ty = copy(module, &mut out, &mut map, v.scheme.ty);
        for var in &mut v.scheme.vars {
            *var = copy(module, &mut out, &mut map, *var);
        }
    }
    TypeTable::frozen(out)
}

fn interface(input: &ModuleInput<'_>, typed: &TypedIr) -> Interface {
    let values: Vec<IValue> = typed
        .hir
        .defs
        .iter_enumerated()
        .map(|(i, d): (DefIndex, _)| IValue {
            name: d.name,
            scheme: typed.def_scheme[i].clone(),
            exposed: d.exposed,
        })
        .collect();
    // Only what importers may name (an exposed value); `values` keeps every definition, so
    // item indices are the same in the home module and in importers.
    let mut by_name: Vec<_> = values
        .iter()
        .enumerate()
        .filter(|(_, v)| v.exposed)
        .map(|(i, v)| (v.name, ItemRef::new(ItemKind::Value, i as u32)))
        .collect();
    by_name.sort_by_key(|(s, r)| (*s, r.index()));
    let mut values = values;
    let types = interface_types(&typed.types, &mut values);
    Interface {
        module: input.module,
        canonical: input.canonical,
        values,
        ctors: Vec::new(),
        unions: Vec::new(),
        aliases: Vec::new(),
        binops: Vec::new(),
        by_name,
        types: Arc::new(types),
    }
}

#[cfg(test)]
mod tests {
    //! Inference through the whole module pipeline. Expected values come from Elm 0.19.1's
    //! `compiler/src/Type/Unify.hs` (`unifyFlexSuper`, `combineRigidSupers`,
    //! `atomMatchesSuper`), not from this crate.

    use nuni_base::{DiagKind, FileId, Interner, ModuleId, Phase, codes};

    /// Every definition's displayed type, and the diagnostics.
    fn infer(src: &str) -> (Vec<String>, Vec<nuni_base::Diagnostic>) {
        let text = nuni_syntax::SourceText::new(src.as_bytes().to_vec()).unwrap();
        let (mut tree, local) = nuni_syntax::parse(
            nuni_syntax::lex(&text, FileId(0)),
            FileId(0),
            nuni_syntax::ParseOptions::default(),
        );
        let mut interner = Interner::new();
        tree.name_syms.remap(&interner.merge(&local));
        let canonical = nuni_ir::ModuleName {
            author: interner.intern("author"),
            project: interner.intern("project"),
            module: interner.intern("Main"),
        };
        let input = crate::ModuleInput {
            module: ModuleId(0),
            file: FileId(0),
            tree: &tree,
            interner: &interner,
            canonical,
            through: nuni_base::Phase::Main,
        };
        let out = crate::analyze(&input);
        let mut diags = tree.diagnostics.clone();
        diags.extend(out.diagnostics);
        let t = &out.typed;
        let types = t
            .hir
            .defs
            .iter_enumerated()
            .map(|(i, d)| {
                format!(
                    "{} : {}",
                    interner.resolve(d.name),
                    nuni_ir::display_type(&t.types, t.def_scheme[i].ty, &interner)
                )
            })
            .collect();
        (types, diags)
    }

    fn type_errors(d: &[nuni_base::Diagnostic]) -> usize {
        d.iter().filter(|d| d.phase == Phase::Types && d.kind == DiagKind::Error).count()
    }

    use nuni_base::on_big_stack;

    #[test]
    fn by_name_lists_only_exposed_values() {
        let src = "module M exposing (shown)\n\n\nshown =\n    1\n\n\nhidden =\n    2\n";
        let text = nuni_syntax::SourceText::new(src.as_bytes().to_vec()).unwrap();
        let (mut tree, local) = nuni_syntax::parse(
            nuni_syntax::lex(&text, FileId(0)),
            FileId(0),
            nuni_syntax::ParseOptions::default(),
        );
        let mut interner = Interner::new();
        tree.name_syms.remap(&interner.merge(&local));
        let canonical = nuni_ir::ModuleName {
            author: interner.intern("author"),
            project: interner.intern("project"),
            module: interner.intern("M"),
        };
        let input = crate::ModuleInput {
            module: ModuleId(0),
            file: FileId(0),
            tree: &tree,
            interner: &interner,
            canonical,
            through: nuni_base::Phase::Main,
        };
        let iface = crate::analyze(&input).interface;
        let names: Vec<&str> = iface.by_name.iter().map(|(s, _)| interner.resolve(*s)).collect();
        assert_eq!(names, ["shown"]);
        assert_eq!(iface.values.len(), 2, "every definition keeps its value index");
        assert_eq!(iface.by_name[0].1, nuni_ir::ItemRef::new(nuni_ir::ItemKind::Value, 0));
    }

    #[test]
    fn the_interface_table_holds_only_the_schemes_types() {
        let src = "id x =\n    x\n\na =\n    id 1\n\nb =\n    (\\p q -> q) \"s\" 1.5\n";
        let text = nuni_syntax::SourceText::new(src.as_bytes().to_vec()).unwrap();
        let (mut tree, local) = nuni_syntax::parse(
            nuni_syntax::lex(&text, FileId(0)),
            FileId(0),
            nuni_syntax::ParseOptions::default(),
        );
        let mut interner = Interner::new();
        tree.name_syms.remap(&interner.merge(&local));
        let canonical = nuni_ir::ModuleName {
            author: interner.intern("author"),
            project: interner.intern("project"),
            module: interner.intern("Main"),
        };
        let input = crate::ModuleInput {
            module: ModuleId(0),
            file: FileId(0),
            tree: &tree,
            interner: &interner,
            canonical,
            through: nuni_base::Phase::Main,
        };
        let out = crate::analyze(&input);
        let (iface, typed) = (&out.interface, &out.typed);
        assert!(
            iface.types.len() < typed.types.len(),
            "{} vs {}",
            iface.types.len(),
            typed.types.len()
        );
        for (i, v) in iface.values.iter().enumerate() {
            let module_ty = nuni_ir::display_type(
                &typed.types,
                typed.def_scheme[nuni_ir::DefIndex(i as u32)].ty,
                &interner,
            );
            assert_eq!(nuni_ir::display_type(&iface.types, v.scheme.ty, &interner), module_ty);
            assert_eq!(
                v.scheme.vars.len(),
                typed.def_scheme[nuni_ir::DefIndex(i as u32)].vars.len()
            );
        }
    }

    #[test]
    fn number_meets_comparable_as_number() {
        let (t, d) = infer("f : comparable -> comparable\nf x =\n    x\n\ng =\n    f 1\n");
        assert_eq!(t, ["f : comparable -> comparable", "g : number"]);
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn appendable_admits_string() {
        let (t, d) = infer("f : appendable -> appendable\nf x =\n    x\n\ng =\n    f \"s\"\n");
        assert_eq!(t[1], "g : String");
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn comparable_meets_appendable_as_compappend() {
        let src = "f : comparable -> comparable\nf x =\n    x\n\nh : appendable -> appendable\nh x =\n    x\n\nk x =\n    f (h x)\n";
        let (t, d) = infer(src);
        assert_eq!(t[2], "k : compappend -> compappend");
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn number_and_appendable_do_not_meet() {
        let src = "f : number -> number\nf x =\n    x\n\nh : appendable -> appendable\nh x =\n    x\n\nk x =\n    f (h x)\n";
        let (_, d) = infer(src);
        assert_eq!(type_errors(&d), 1, "{d:?}");
        assert!(d.iter().any(|d| d.code == codes::TYPE_MISMATCH));
    }

    #[test]
    fn a_rigid_compappend_satisfies_comparable() {
        let src = "g : comparable -> comparable\ng x =\n    x\n\nf : compappend -> compappend\nf x =\n    g x\n";
        let (t, d) = infer(src);
        assert_eq!(t[1], "f : compappend -> compappend");
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn a_rigid_number_does_not_satisfy_appendable() {
        let src =
            "h : appendable -> appendable\nh x =\n    x\n\nf : number -> number\nf x =\n    h x\n";
        assert_eq!(type_errors(&infer(src).1), 1);
    }

    #[test]
    fn a_rigid_variable_does_not_accept_a_literal() {
        assert_eq!(type_errors(&infer("x : a\nx =\n    1\n").1), 1);
    }

    #[test]
    fn errors_do_not_cascade_into_types() {
        // The unbound name is a Names error; its poison type unifies silently.
        let (_, d) = infer("f =\n    nowhere 1\n\ng =\n    f \"s\" 2\n");
        assert_eq!(type_errors(&d), 0, "{d:?}");
        assert!(d.iter().any(|d| d.code == codes::UNBOUND_VARIABLE));
    }

    #[test]
    fn an_annotation_permits_polymorphic_recursion() {
        let (t, d) = infer("f : a -> a\nf x =\n    (\\_ -> x) (f 1)\n");
        assert_eq!(t, ["f : a -> a"]);
        assert!(d.is_empty(), "{d:?}");
        // Without the annotation, the recursive use fixes the parameter's type.
        let (t, d) = infer("g x =\n    (\\_ -> x) (g 1)\n");
        assert_eq!(t, ["g : number -> number"]);
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn a_very_deep_type_hits_the_depth_limit() {
        on_big_stack(|| {
            let params: Vec<String> = (0..20_000).map(|i| format!("a{i}")).collect();
            let src = format!("x =\n    \\{} -> a0\n", params.join(" "));
            let (_, d) = infer(&src);
            assert!(
                d.iter().any(|d| d.kind == DiagKind::Limit && d.code == codes::TYPE_DEPTH_LIMIT),
                "{:?}",
                d.first()
            );
        });
    }
}
