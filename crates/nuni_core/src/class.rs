//! Classes in Core: the program's methods, its classes' default definitions and its instances,
//! as data, and [`Core::resolve`], which finds the definition a method is at a closed type
//! (`language.md`, *Monomorphization and class resolution*). Core carries types, never evidence:
//! a method's use names its method and its instantiation ([`crate::Expr::Method`]), and both
//! users of resolution, monomorphization and the interpreter, close the instantiation first
//! (Jones, "Dictionary-Free Overloading by Partial Evaluation", PEPM 1994).

use nuni_base::hash::FxHashSet as HashSet;
use nuni_base::{Symbol, newtype_index};

use crate::ir::{Core, DefId, Expr, PrimitiveRef};
use crate::types::{Type, TypeId, Types, UnionId};

newtype_index!(
    /// A method of the program: [`Core::methods`].
    pub struct MethodId;
);
newtype_index!(
    /// A class of the program: [`Core::classes`].
    pub struct ClassId;
);

/// A method: a value whose definition is its class's instance's at the type of the class's
/// variable.
#[derive(Clone, Debug)]
pub struct Method {
    /// Its name.
    pub name: Symbol,
    /// Its class.
    pub class: ClassId,
    /// Its position among its class's methods.
    pub index: u32,
    /// Its scheme's quantifiers, the class's variable first.
    pub quant: Vec<TypeId>,
    /// Its scheme's type.
    pub ty: TypeId,
}

/// A class: its methods' default definitions.
#[derive(Clone, Debug)]
pub struct Class {
    /// Its name.
    pub name: Symbol,
    /// Per method, in order, its default definition, quantified as the method is.
    pub defaults: Vec<Option<DefId>>,
}

/// The type constructor an instance is for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Head {
    /// `Int`.
    Int,
    /// `Float`.
    Float,
    /// `Char`.
    Char,
    /// `String`.
    String,
    /// A union (the list included).
    Union(UnionId),
}

impl Head {
    /// The head of type `t` and the arguments it is applied to, if `t` has one.
    pub fn of(t: &Type) -> Option<(Head, &[TypeId])> {
        Some(match t {
            Type::Int => (Head::Int, &[]),
            Type::Float => (Head::Float, &[]),
            Type::Char => (Head::Char, &[]),
            Type::String => (Head::String, &[]),
            Type::Union(u, args) => (Head::Union(*u), args),
            Type::Var { .. } | Type::VarApp(_) | Type::Fn(_) | Type::Record(..) | Type::Error => {
                return None;
            }
        })
    }
}

/// An instance: per method of its class, in order, its definition, quantified over the head's
/// arguments then the method's other quantifiers; `None` where the class's default serves.
#[derive(Clone, Debug)]
pub struct Instance {
    /// The definitions.
    pub methods: Vec<Option<DefId>>,
}

/// A comparison the backend makes from a type's structure: one of `Basics`' two classes'.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Base {
    /// `==`.
    Equal,
    /// `compare`.
    Order,
}

impl Base {
    /// The comparison primitive `name` is made of, if it is one.
    pub fn of_primitive(name: &str) -> Option<Base> {
        Some(match name {
            "Basics.eq" | "Basics.neq" => Base::Equal,
            "Basics.compare" | "Basics.lt" | "Basics.le" | "Basics.gt" | "Basics.ge" => Base::Order,
            _ => return None,
        })
    }

    /// Its primitive.
    pub fn primitive(self) -> &'static str {
        match self {
            Base::Equal => "Basics.eq",
            Base::Order => "Basics.compare",
        }
    }
}

impl Core {
    /// The class of comparison `base`, if the program has it.
    pub fn class_of(&self, base: Base) -> Option<ClassId> {
        match base {
            Base::Equal => self.known.eq,
            Base::Order => self.known.ord,
        }
    }

    /// The comparison method `m` is where no written instance covers the type: every record,
    /// tuple and type with an instance of the compiler's compares by its structure.
    pub fn structural(&self, m: MethodId) -> Option<Base> {
        let class = Some(self.methods[m].class);
        [Base::Equal, Base::Order].into_iter().find(|&b| self.class_of(b) == class)
    }

    /// The primitive definition `d` is, if that is all it is.
    pub fn alias(&self, d: DefId) -> Option<PrimitiveRef> {
        let body = &self.defs[d].body;
        match body.exprs[body.root] {
            Expr::Primitive(k) => Some(k),
            _ => None,
        }
    }

    /// The definition of a written instance's `base` at a type of head `head`, unless it is
    /// the comparison of the structure itself.
    pub fn written(&self, base: Base, head: Head) -> Option<DefId> {
        let instance = self.instances.get(&(self.class_of(base)?, head))?;
        instance.methods.first().copied().flatten().filter(|&d| self.alias(d).is_none())
    }

    /// Whether a dictionary finds keys of type `of` by a hash of their structure: if no part has an
    /// instance someone wrote, by which others than those that look the same may be equal.
    pub fn hashed(&self, types: &Types, of: TypeId) -> bool {
        let (mut stack, mut seen) = (vec![of], HashSet::default());
        while let Some(t) = stack.pop() {
            let written = |base| Head::of(&types[t]).is_some_and(|(head, _)| self.written(base, head).is_some());
            if !seen.insert(t) {
                continue;
            }
            if written(Base::Equal) || written(Base::Order) {
                return false;
            }
            match &types[t] {
                Type::Fn(_) => return false,
                Type::Union(u, args) => {
                    stack.extend(args.iter());
                    stack.extend(self.unions[*u].ctors.iter().flatten());
                }
                Type::Record(_, fields) => stack.extend(fields.iter()),
                _ => {}
            }
        }
        true
    }

    /// Every definition method `m` may resolve to: each instance's, and its class's default.
    pub fn candidates(&self, m: MethodId) -> impl Iterator<Item = DefId> + '_ {
        let method = &self.methods[m];
        let index = method.index as usize;
        let instances = self.instances.iter().map(|((c, _), i)| (*c, i));
        let records = self.record_instances.iter().map(|((c, _), i)| (*c, i));
        let of_class = instances.chain(records).filter(move |(c, _)| *c == method.class);
        let defs = of_class.filter_map(move |(_, i)| i.methods[index]);
        defs.chain(self.classes[method.class].defaults[index])
    }

    /// Every instance's and class's definition of a method: definitions that run only where a
    /// method's use resolves to them.
    pub fn method_definitions(&self) -> impl Iterator<Item = DefId> + '_ {
        let instances = self.instances.values().chain(self.record_instances.values());
        let instances = instances.flat_map(|i| &i.methods);
        instances.chain(self.classes.iter().flat_map(|c| &c.defaults)).flatten().copied()
    }

    /// The definition method `m` is at instantiation `inst` (types of `types`, a table that
    /// extends the program's, the class's variable's closed at least in its head), and that
    /// definition's instantiation: the instance's own definition at the head's arguments then
    /// the method's other quantifiers, or the class's default at `inst`. `None` if no instance
    /// covers the type.
    pub fn resolve(
        &self,
        types: &Types,
        m: MethodId,
        inst: &[TypeId],
    ) -> Option<(DefId, Vec<TypeId>)> {
        let method = &self.methods[m];
        let of = &types[*inst.first()?];
        let (instance, args) = if let Type::Record(names, args) = of {
            (self.record_instances.get(&(method.class, names.clone()))?, &args[..])
        } else {
            let (head, args) = Head::of(of)?;
            (self.instances.get(&(method.class, head))?, args)
        };
        match instance.methods.get(method.index as usize).copied().flatten() {
            Some(d) => Some((d, args.iter().chain(&inst[1..]).copied().collect())),
            None => {
                let default = self.classes[method.class].defaults[method.index as usize]?;
                Some((default, inst.to_vec()))
            }
        }
    }
}
