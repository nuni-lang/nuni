//! Core types: alias-free and hash-consed (Filliâtre and Conchon, "Type-Safe Modular Hash-Consing",
//! ML Workshop 2006), so two types are equal exactly when their IDs are. Every algebraic type is a
//! [`Union`]: the frontend's unions, and the built-in list, unit and tuples, so constructors,
//! patterns and layouts treat them alike. `Int`, `Float`, `Char` and `String` are primitive.
//!
//! Types are DAGs and may be deep (a frontend table bounds each conversion at 10,000 levels, and
//! sharing can double that), so every walk here is iterative and memoized by type ID.

use std::ops::Index;

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{IndexVec, Interner, Symbol, newtype_index};

/// How much of a type a diagnostic prints, in bytes.
const SHOWN: usize = 120;

newtype_index!(
    /// A type in the program's [`Types`].
    pub struct TypeId;
);
newtype_index!(
    /// A union type of the program: [`crate::Core::unions`].
    pub struct UnionId;
);

impl UnionId {
    /// `List a`: `[]` is tag 0, `::` tag 1 with the head and the tail, so `[]` orders
    /// first.
    pub const LIST: UnionId = UnionId(0);
    /// `()`: one constructor with no fields.
    pub const UNIT: UnionId = UnionId(1);
}

/// A node of the type table.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    /// A type variable, unique in the program.
    Var {
        /// The identity.
        id: u32,
    },
    /// `Int`: 64 bits.
    Int,
    /// `Float`.
    Float,
    /// `Char`.
    Char,
    /// `String`.
    String,
    /// `a -> b`, as `[a, b]`.
    Fn([TypeId; 2]),
    /// A union applied to arguments, one per parameter, or fewer: a partial application,
    /// which stands only for a variable applied to arguments (a constructor class's
    /// instantiation, `Result e` for `f`).
    Union(UnionId, Box<[TypeId]>),
    /// A type variable applied to arguments: the variable, then one argument or more. Until
    /// monomorphization closes it; substituting a union's partial application for the
    /// variable makes the union's application ([`Types::intern`]).
    VarApp(Box<[TypeId]>),
    /// A record: its field names, sorted by symbol, and their types, followed by the
    /// extension variable's when the record is extensible.
    Record(Box<[Symbol]>, Box<[TypeId]>),
    /// The poison type of a trusted dependency's erroneous parts: it agrees with any type.
    Error,
}

impl Type {
    /// The node's children, in order.
    pub fn children(&self) -> &[TypeId] {
        match self {
            Type::Fn(ab) => ab,
            Type::Union(_, args) | Type::Record(_, args) | Type::VarApp(args) => args,
            _ => &[],
        }
    }

    /// The node with each child replaced by `f` of it.
    fn map(&self, f: impl FnMut(&TypeId) -> TypeId) -> Type {
        match self {
            Type::Fn(ab) => Type::Fn(ab.each_ref().map(f)),
            Type::Union(u, args) => Type::Union(*u, args.iter().map(f).collect()),
            Type::VarApp(xs) => Type::VarApp(xs.iter().map(f).collect()),
            Type::Record(names, types) => {
                Type::Record(names.clone(), types.iter().map(f).collect())
            }
            leaf => leaf.clone(),
        }
    }
}

/// A union type: its parameters (variables of the table) and, per constructor tag, its
/// fields' types over those parameters, in source order.
#[derive(Clone, Debug)]
pub struct Union {
    /// Its name; `None` for the built-in unit and tuples, which print as `()` and `( a, b )`.
    pub name: Option<Symbol>,
    /// The parameters.
    pub params: Vec<TypeId>,
    /// Per tag, the fields' types.
    pub ctors: Vec<Vec<TypeId>>,
}

impl Union {
    /// The tuple of `params.len()` parts, `params` its parameters: one constructor, whose fields
    /// are the parameters.
    pub fn tuple(params: Vec<TypeId>) -> Union {
        Union { name: None, ctors: vec![params.clone()], params }
    }

    /// Whether it is a tuple (`()` included, the tuple of no parts).
    pub fn is_tuple(&self) -> bool {
        self.name.is_none()
    }
}

/// What [`Types::show`] reads besides the table.
struct Show<'a> {
    unions: &'a IndexVec<UnionId, Union>,
    names: &'a Interner,
    /// Variables written as letters, `a` for the first.
    lettered: &'a [TypeId],
}

/// The hash-consed type table: a node's children precede it.
#[derive(Clone, Debug, Default)]
pub struct Types {
    nodes: IndexVec<TypeId, Type>,
    /// Per node: whether [`Type::Error`] is in it.
    poisoned: IndexVec<TypeId, bool>,
    /// Per node: whether a [`Type::Var`] is in it.
    open: IndexVec<TypeId, bool>,
    dedup: HashMap<Type, TypeId>,
}

impl Index<TypeId> for Types {
    type Output = Type;

    fn index(&self, t: TypeId) -> &Type {
        &self.nodes[t]
    }
}

impl Types {
    /// The ID of `node`, added if new.
    pub fn intern(&mut self, node: Type) -> TypeId {
        let node = self.normal(node);
        if let Some(&t) = self.dedup.get(&node) {
            return t;
        }
        let poisoned = node == Type::Error || node.children().iter().any(|&c| self.poisoned[c]);
        let open =
            matches!(node, Type::Var { .. }) || node.children().iter().any(|&c| self.open[c]);
        let t = self.nodes.push(node.clone());
        self.poisoned.extend_one(poisoned);
        self.open.extend_one(open);
        self.dedup.insert(node, t);
        t
    }

    /// `node` in the one form a substitution's types must meet their instances' in: a record
    /// extending a record written as one record, and an applied variable's image applied (a
    /// union's or variable's application extended, the poison type kept). An extension nothing
    /// fixed defaults to `()` ([`Types::close`]), which adds no field: the record is closed;
    /// an applied variable nothing fixed is `()` too, whatever its arguments.
    fn normal(&self, node: Type) -> Type {
        if let Type::VarApp(xs) = &node {
            let (head, args) = (xs[0], &xs[1..]);
            return match &self[head] {
                Type::Union(UnionId::UNIT, _) | Type::Error => self[head].clone(),
                Type::Union(u, pre) => Type::Union(*u, [pre, args].concat().into()),
                Type::VarApp(pre) => Type::VarApp([pre, args].concat().into()),
                _ => node,
            };
        }
        let Type::Record(names, types) = &node else { return node };
        let (more_names, more_types) = match types.get(names.len()).map(|&e| &self[e]) {
            Some(Type::Record(more_names, more_types)) => (more_names, more_types),
            Some(Type::Union(UnionId::UNIT, _)) => {
                return Type::Record(names.clone(), types[..names.len()].into());
            }
            _ => return node,
        };
        let mut fields: Vec<(Symbol, TypeId)> = names
            .iter()
            .zip(types.iter())
            .chain(more_names.iter().zip(more_types.iter()))
            .map(|(&n, &t)| (n, t))
            .collect();
        fields.sort_unstable_by_key(|&(name, _)| name);
        let ext = more_types.get(more_names.len()).copied();
        Type::Record(
            fields.iter().map(|&(name, _)| name).collect(),
            fields.iter().map(|&(_, t)| t).chain(ext).collect(),
        )
    }

    /// A fresh variable.
    pub fn var(&mut self) -> TypeId {
        let id = self.nodes.len() as u32;
        self.intern(Type::Var { id })
    }

    /// `params[0] -> … -> result`.
    pub fn arrows(&mut self, params: &[TypeId], result: TypeId) -> TypeId {
        params.iter().rev().fold(result, |r, &p| self.intern(Type::Fn([p, r])))
    }

    /// Every node, in ID order.
    pub fn iter(&self) -> impl Iterator<Item = &Type> {
        self.nodes.iter()
    }

    /// Field `name` of record type `t`: its position among the fields, and its type.
    pub fn field(&self, t: TypeId, name: Symbol) -> Option<(usize, TypeId)> {
        let Type::Record(names, types) = &self[t] else { return None };
        let k = names.binary_search(&name).ok()?;
        Some((k, types[k]))
    }

    /// Whether `t` holds the poison type.
    pub fn poisoned(&self, t: TypeId) -> bool {
        self.poisoned[t]
    }

    /// Whether `t` holds a type variable.
    pub fn open(&self, t: TypeId) -> bool {
        self.open[t]
    }

    /// Whether `t` holds one of `vars`.
    pub fn holds(&self, t: TypeId, vars: &HashSet<TypeId>) -> bool {
        let mut seen = HashSet::default();
        let mut stack = vec![t];
        while let Some(t) = stack.pop() {
            if vars.contains(&t) {
                return true;
            }
            if self.open[t] && seen.insert(t) {
                stack.extend(self[t].children());
            }
        }
        false
    }

    /// `t` with each variable `from` of `map` replaced by its `to`.
    pub fn subst(&mut self, t: TypeId, map: &[(TypeId, TypeId)]) -> TypeId {
        if map.is_empty() {
            return t;
        }
        let mut memo = map.iter().copied().collect();
        self.rewrite(t, &mut memo, |_, v| v)
    }

    /// `t` with each variable replaced by its image in `memo`, and every other variable by
    /// [`Types::default_of`]: a type with no variables. `memo` keeps every
    /// image it computes, so one memo serves every type of one substitution.
    pub fn close(&mut self, t: TypeId, memo: &mut HashMap<TypeId, TypeId>) -> TypeId {
        self.rewrite(t, memo, Types::default_of)
    }

    /// The type a variable with nothing to stand for becomes:
    /// `()`.
    fn default_of(&mut self, _: TypeId) -> TypeId {
        self.intern(Type::Union(UnionId::UNIT, [].into()))
    }

    /// `t` with each variable `v` replaced by its image in `memo`, or by `unmapped(v)`; the
    /// walk keeps its own stack and records every image in `memo`.
    fn rewrite(
        &mut self,
        t: TypeId,
        memo: &mut HashMap<TypeId, TypeId>,
        unmapped: fn(&mut Types, TypeId) -> TypeId,
    ) -> TypeId {
        let mut stack = vec![t];
        while let Some(&top) = stack.last() {
            if memo.contains_key(&top) {
                stack.pop();
                continue;
            }
            if !self.open[top] || matches!(self[top], Type::Var { .. }) {
                stack.pop();
                let image = if self.open[top] { unmapped(self, top) } else { top };
                memo.insert(top, image);
                continue;
            }
            let pending = stack.len();
            stack.extend(self[top].children().iter().filter(|c| !memo.contains_key(c)));
            if stack.len() == pending {
                stack.pop();
                let node = self[top].map(|c| memo[c]);
                memo.insert(top, self.intern(node));
            }
        }
        memo[&t]
    }

    /// `t` as a diagnostic writes it, cut with `…` after about 120 bytes: types
    /// are DAGs whose text can be exponential in their size. Each level writes before it
    /// recurses, so the recursion is no deeper than that.
    pub fn show(&self, t: TypeId, unions: &IndexVec<UnionId, Union>, names: &Interner) -> String {
        self.show_lettered(t, unions, names, &[])
    }

    /// [`Types::show`], the variables of `lettered` written `a`, `b`, … in its order.
    pub fn show_lettered(
        &self,
        t: TypeId,
        unions: &IndexVec<UnionId, Union>,
        names: &Interner,
        lettered: &[TypeId],
    ) -> String {
        let mut out = String::new();
        self.write(t, &mut out, &Show { unions, names, lettered }, false);
        out
    }

    /// Writes `t` to `out`, nothing once `out` is cut.
    fn write(&self, t: TypeId, out: &mut String, cx: &Show<'_>, nested: bool) {
        if out.ends_with('…') {
            return;
        }
        if out.len() >= SHOWN {
            out.push('…');
            return;
        }
        let put = |out: &mut String, s: &str| {
            if !out.ends_with('…') {
                out.push_str(s);
            }
        };
        match &self[t] {
            Type::Var { id } => match cx.lettered.iter().position(|&v| v == t) {
                Some(k) if k < 26 => put(out, &char::from(b'a' + k as u8).to_string()),
                _ => put(out, &format!("t{id}")),
            },
            Type::VarApp(xs) => {
                put(out, if nested { "(" } else { "" });
                for (k, &x) in xs.iter().enumerate() {
                    put(out, if k == 0 { "" } else { " " });
                    self.write(x, out, cx, true);
                }
                put(out, if nested { ")" } else { "" });
            }
            Type::Int => put(out, "Int"),
            Type::Float => put(out, "Float"),
            Type::Char => put(out, "Char"),
            Type::String => put(out, "String"),
            Type::Error => put(out, "?"),
            Type::Fn([a, b]) => {
                put(out, if nested { "(" } else { "" });
                self.write(*a, out, cx, true);
                put(out, " -> ");
                self.write(*b, out, cx, false);
                put(out, if nested { ")" } else { "" });
            }
            Type::Union(UnionId::UNIT, _) => put(out, "()"),
            Type::Union(u, args) => {
                let Some(name) = cx.unions[*u].name else {
                    for (k, &x) in args.iter().enumerate() {
                        put(out, if k == 0 { "( " } else { ", " });
                        self.write(x, out, cx, false);
                    }
                    put(out, " )");
                    return;
                };
                let paren = nested && !args.is_empty();
                put(out, if paren { "(" } else { "" });
                put(out, cx.names.resolve(name));
                for &a in args.iter() {
                    put(out, " ");
                    self.write(a, out, cx, true);
                }
                put(out, if paren { ")" } else { "" });
            }
            Type::Record(fields, types) => {
                for (k, (&f, &x)) in fields.iter().zip(types.iter()).enumerate() {
                    put(out, if k == 0 { "{ " } else { ", " });
                    put(out, cx.names.resolve(f));
                    put(out, " : ");
                    self.write(x, out, cx, false);
                }
                put(out, if fields.is_empty() { "{}" } else { " }" });
            }
        }
    }

    /// Whether `a` and `b` are the same type, the poison type standing for any.
    pub fn agree(&self, a: TypeId, b: TypeId) -> bool {
        if a == b {
            return true;
        }
        if !self.poisoned[a] && !self.poisoned[b] {
            return false;
        }
        let mut seen: HashSet<(TypeId, TypeId)> = HashSet::default();
        let mut stack = vec![(a, b)];
        while let Some((a, b)) = stack.pop() {
            if a == b || !seen.insert((a, b)) {
                continue;
            }
            let same_shape = match (&self[a], &self[b]) {
                (Type::Error, _) | (_, Type::Error) => continue,
                (Type::Fn(_), Type::Fn(_)) => true,
                (Type::Union(u, xs), Type::Union(v, ys)) => u == v && xs.len() == ys.len(),
                (Type::VarApp(xs), Type::VarApp(ys)) => xs.len() == ys.len(),
                (Type::Record(fs, xs), Type::Record(gs, ys)) => fs == gs && xs.len() == ys.len(),
                _ => false,
            };
            if !same_shape {
                return false;
            }
            stack
                .extend(self[a].children().iter().copied().zip(self[b].children().iter().copied()));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_types_have_equal_ids() {
        let mut t = Types::default();
        let int = t.intern(Type::Int);
        let f = t.arrows(&[int, int], int);
        assert_eq!(t.arrows(&[int, int], int), f);
        assert_ne!(t.var(), t.var(), "each variable is its own type");
    }

    #[test]
    fn subst_replaces_variables_and_keeps_sharing() {
        let mut t = Types::default();
        let (a, b, int, string) =
            (t.var(), t.var(), t.intern(Type::Int), t.intern(Type::String));
        let pair = t.intern(Type::Union(UnionId(2), [a, b].into()));
        let both = t.intern(Type::Fn([pair, pair]));
        let want_pair = t.intern(Type::Union(UnionId(2), [int, string].into()));
        let want = t.intern(Type::Fn([want_pair, want_pair]));
        assert_eq!(t.subst(both, &[(a, int), (b, string)]), want);
        assert_eq!(t.subst(both, &[]), both);
    }

    #[test]
    fn an_extension_by_a_record_is_one_record() {
        let mut names = nuni_base::Interner::new();
        let (mut a, mut b) = (names.intern("a"), names.intern("b"));
        if b < a {
            (a, b) = (b, a);
        }
        let mut t = Types::default();
        let (int, string, ext) = (t.intern(Type::Int), t.intern(Type::String), t.var());
        let open_b = t.intern(Type::Record([b].into(), [string, ext].into()));
        let r = t.var();
        let open_a = t.intern(Type::Record([a].into(), [int, r].into()));
        let want = t.intern(Type::Record([a, b].into(), [int, string, ext].into()));
        assert_eq!(t.subst(open_a, &[(r, open_b)]), want);
    }

    #[test]
    fn an_extension_nothing_fixes_closes_its_record() {
        let mut t = Types::default();
        let (int, ext) = (t.intern(Type::Int), t.var());
        let open = t.intern(Type::Record([Symbol::LIST].into(), [int, ext].into()));
        let closed = t.intern(Type::Record([Symbol::LIST].into(), [int].into()));
        assert_eq!(t.close(open, &mut HashMap::default()), closed);
        assert_eq!(t.field(closed, Symbol::LIST), Some((0, int)));
        assert_eq!(t.field(closed, Symbol::BASICS), None);
    }

    #[test]
    fn a_deep_type_substitutes_without_recursion() {
        let mut t = Types::default();
        let (a, int) = (t.var(), t.intern(Type::Int));
        let (mut deep, mut want) = (a, int);
        for _ in 0..1_000_000 {
            deep = t.intern(Type::Union(UnionId::LIST, [deep].into()));
            want = t.intern(Type::Union(UnionId::LIST, [want].into()));
        }
        assert_eq!(t.subst(deep, &[(a, int)]), want);
    }

    #[test]
    fn poison_agrees_with_any_type_and_nothing_else_does() {
        let mut t = Types::default();
        let (int, string, error) =
            (t.intern(Type::Int), t.intern(Type::String), t.intern(Type::Error));
        let list = |t: &mut Types, x| t.intern(Type::Union(UnionId::LIST, [x].into()));
        let (list_int, list_string, list_error) =
            (list(&mut t, int), list(&mut t, string), list(&mut t, error));
        let f = t.intern(Type::Fn([list_error, int]));
        let g = t.intern(Type::Fn([list_string, int]));
        let h = t.intern(Type::Fn([list_string, string]));
        assert!(t.agree(list_error, list_int) && t.agree(f, g));
        assert!(!t.agree(f, h), "the poison stands for one part only");
        assert!(!t.agree(list_int, list_string) && !t.agree(int, list_int));
        assert!(t.poisoned(f) && !t.poisoned(g));
    }
}
