//! Hand-built Core for unit tests: the built-in unions, `Bool`, and definitions written node
//! by node.

use nuni_base::{ByteRange, FileId, Interner, Symbol};
use nuni_ir::ModuleName;

use crate::ir::{Body, Core, Def, DefId, ExprId, Site};
use crate::types::{Type, TypeId, Union, UnionId};

pub(crate) struct Fixture {
    pub(crate) core: Core,
    pub(crate) int: TypeId,
    pub(crate) string: TypeId,
    pub(crate) bool: TypeId,
    /// A name for every binder: the checker and the interpreter never read names.
    pub(crate) name: Symbol,
    home: ModuleName,
}

impl Fixture {
    pub(crate) fn new() -> Self {
        let mut names = Interner::new();
        let name = names.intern("x");
        let mut core = Core::with_builtins();
        let int = core.types.intern(Type::Int);
        let string = core.types.intern(Type::String);
        let u = core.unions.push(Union {
            name: Some(name),
            params: vec![],
            ctors: vec![vec![], vec![]],
        });
        let bool = core.types.intern(Type::Union(u, [].into()));
        core.known.bool = Some(u);
        let home = ModuleName { author: name, project: name, module: name };
        Fixture { core, int, string, bool, name, home }
    }

    /// `ty`'s list type.
    pub(crate) fn list(&mut self, ty: TypeId) -> TypeId {
        self.core.types.intern(Type::Union(UnionId::LIST, [ty].into()))
    }

    /// `a -> b`.
    pub(crate) fn arrow(&mut self, a: TypeId, b: TypeId) -> TypeId {
        self.core.types.intern(Type::Fn([a, b]))
    }

    /// Adds a definition of type `ty` whose body `build` writes, returning its root.
    pub(crate) fn def(
        &mut self,
        ty: TypeId,
        build: impl FnOnce(&mut Body, &Self) -> ExprId,
    ) -> DefId {
        let mut body = Body::default();
        body.root = build(&mut body, self);
        self.core.defs.push(Def {
            site: Site {
                name: self.name,
                home: self.home,
                file: FileId(0),
                span: ByteRange::default(),
            },
            rank: self.core.defs.len() as u32,
            quant: Vec::new(),
            constrained: false,
            ty,
            body,
        })
    }
}

/// Adds `expr` of type `ty` at no span.
pub(crate) fn node(body: &mut Body, expr: crate::ir::Expr, ty: TypeId) -> ExprId {
    body.push(expr, ty, ByteRange::default())
}
