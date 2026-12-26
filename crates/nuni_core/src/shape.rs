//! Shapes: how a value of a monomorphic type is held, as one or more *parts*, and where an
//! object's fields are.
//!
//! A *product* (a record, a tuple, a union of one constructor) of at most [`FLAT`] parts is held
//! as the parts of its fields, one after another, with no object of its own: in variables, as
//! parameters and results, and inside the objects that have it as a field.
//! A *sum* (a union of several constructors, some with fields) of at most
//! [`SUM`] parts is held as its tag and then room for the parts of any one constructor, pointers
//! first; what a value does not use holds an immediate or zero. So `Just 3` is two integers.
//! A sum of integers and floats too wide with room for each has room for either: a float is then held by
//! its bits, in a part that is an integer.
//! Every other value is one part, of its type's [`Layout`]: a wider product is an object, whose
//! fields may themselves be flat. Whether a type is flat depends on the type alone, so any two
//! places agree on it. A sum that holds itself in any way, as a tree does, is an object, and so
//! is a product that holds itself with no such sum or list between.
//!
//! A list is two parts, a block and the position of its first element in it, whatever its elements
//! are, so a type may hold a list of itself. Its elements are side by side in the block, each as
//! its parts, so a `List Point` of two numbers is one block of numbers ([`Shapes::cell`]).
//!
//! An object stores its pointer-like parts first, so its header's count is a prefix. Within each
//! kind the parts go by field, a constructor's in its order and a record's by name, never by
//! symbol (I12), and a field's parts stay in order. Where a value must fit in a single word,
//! as for a closure's result, its parts are *packed* into its constructor's object or immediate.

use std::rc::Rc;

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use crate::ir::Core;
use crate::layout::{Layout, LayoutError, MAX_CTORS, MAX_POINTERS};
use crate::types::{Type, TypeId, Types, UnionId};

/// The most parts a product is held as.
pub const FLAT: usize = 8;
/// The most parts a sum is held as, its tag among them.
pub const SUM: usize = 4;

/// An object's parts and its fields' places among them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Object {
    /// Per field, in its type's order, the slots of its parts.
    pub fields: Vec<Vec<u32>>,
    /// Per slot, its layout: pointer-like first.
    pub layouts: Vec<Layout>,
    /// How many slots are pointer-like.
    pub pointers: u32,
}

/// How a value held as its parts is.
#[derive(PartialEq, Eq, Debug)]
pub struct Flat {
    /// The layouts of its parts.
    pub parts: Rc<[Layout]>,
    /// Whether the first part is the tag: a sum's.
    pub tagged: bool,
    /// Per constructor (a record has one), per field in its type's order, the places of its
    /// parts.
    pub ctors: Vec<Vec<Vec<usize>>>,
}

/// The shapes of a program's types, each found once.
pub struct Shapes<'c> {
    core: &'c Core,
    /// The program's types and those of fields, their unions' parameters replaced.
    types: Types,
    flat: HashMap<TypeId, Option<Rc<Flat>>>,
    objects: HashMap<(TypeId, u32), Rc<Object>>,
    /// Whether a union holds itself: a sum in any way, a product with no such sum between.
    endless: HashMap<UnionId, bool>,
}

impl<'c> Shapes<'c> {
    /// The shapes of the types of monomorphic `core`.
    pub fn new(core: &'c Core) -> Self {
        Shapes {
            core,
            types: core.types.clone(),
            flat: HashMap::default(),
            objects: HashMap::default(),
            endless: HashMap::default(),
        }
    }

    /// The layouts of the parts a value of `t` is held as: at least one.
    pub fn parts(&mut self, t: TypeId) -> Rc<[Layout]> {
        match self.flat(t) {
            Some(flat) => Rc::clone(&flat.parts),
            None if self.is_list(t) => [Layout::Ptr, Layout::Int].into(),
            None => [self.head(t)].into(),
        }
    }

    /// Whether `t` is a list.
    pub fn is_list(&self, t: TypeId) -> bool {
        self.union(t) == Some(UnionId::LIST)
    }

    /// What the elements of list `t` are like in its blocks: an object of one field.
    pub fn cell(&mut self, t: TypeId) -> Rc<Object> {
        let Type::Union(UnionId::LIST, args) = &self.types[t] else { unreachable!("a list") };
        let element = args[0];
        if let Some(cell) = self.objects.get(&(t, 0)) {
            return Rc::clone(cell);
        }
        let cell = Rc::new(self.laid(&[element], &[0]));
        self.objects.insert((t, 0), Rc::clone(&cell));
        cell
    }

    /// How a value of `t` is held as its parts; none if it is not.
    pub fn flat(&mut self, t: TypeId) -> Option<Rc<Flat>> {
        if let Some(flat) = self.flat.get(&t) {
            return flat.clone();
        }
        let ctors = match self.union(t) {
            Some(UnionId::LIST) => 0,
            Some(u) => {
                let ctors = &self.core.unions[u].ctors;
                let n = ctors.len();
                let held = ctors.iter().any(|fields| !fields.is_empty());
                if held && n <= MAX_CTORS && !self.endless(u) { n } else { 0 }
            }
            None => usize::from(matches!(&self.types[t], Type::Record(names, _) if !names.is_empty())),
        };
        let flat = match ctors {
            0 => None,
            1 => self.product(t),
            n => self.sum(t, n as u32),
        };
        let flat = flat.map(Rc::new);
        self.flat.insert(t, flat.clone());
        flat
    }

    /// The object of constructor `tag` of union `t`, or of record `t`; of flat `t`, the packed
    /// one.
    pub fn object(&mut self, t: TypeId, tag: u32) -> Rc<Object> {
        if let Some(object) = self.objects.get(&(t, tag)) {
            return Rc::clone(object);
        }
        let types = self.fields(t, tag);
        let object = Rc::new(self.laid(&types, &self.order_of(t, types.len())));
        self.objects.insert((t, tag), Rc::clone(&object));
        object
    }

    /// The parts of fields of `types`, held in `order` within each kind.
    fn laid(&mut self, types: &[TypeId], order: &[usize]) -> Object {
        let mut slots: Vec<(Layout, usize, usize)> = Vec::new();
        for &k in order {
            slots.extend(self.parts(types[k]).iter().enumerate().map(|(i, &l)| (l, k, i)));
        }
        // Stable: within each kind, the order above.
        slots.sort_by_key(|&(l, ..)| l != Layout::Ptr);
        let mut fields: Vec<Vec<u32>> =
            types.iter().map(|&ty| vec![0; self.parts(ty).len()]).collect();
        for (slot, &(_, k, i)) in slots.iter().enumerate() {
            fields[k][i] = slot as u32;
        }
        let layouts: Vec<Layout> = slots.into_iter().map(|(l, ..)| l).collect();
        let pointers = layouts.iter().filter(|&&l| l == Layout::Ptr).count() as u32;
        Object { fields, layouts, pointers }
    }

    /// Whether the objects values of `t` are fit their headers.
    pub fn check(&mut self, t: TypeId) -> Result<(), LayoutError> {
        if self.head(t) != Layout::Ptr || self.parts(t).len() > 1 {
            return Ok(());
        }
        match self.union(t) {
            Some(u) => {
                let ctors = self.core.unions[u].ctors.len();
                if ctors > MAX_CTORS {
                    return Err(LayoutError::Constructors(u));
                }
                let wide = |s: &mut Self, tag| s.object(t, tag).pointers as usize > MAX_POINTERS;
                match (0..ctors as u32).find(|&tag| wide(self, tag)) {
                    Some(tag) => Err(LayoutError::Fields(u, tag)),
                    None => Ok(()),
                }
            }
            None if !matches!(self.types[t], Type::Record(..)) => Ok(()),
            None if self.object(t, 0).pointers as usize > MAX_POINTERS => Err(LayoutError::Record),
            None => Ok(()),
        }
    }

    /// Product `t` as the parts of its fields, unless they are too many.
    fn product(&mut self, t: TypeId) -> Option<Flat> {
        let types = self.fields(t, 0);
        let mut parts = Vec::new();
        let mut fields = vec![Vec::new(); types.len()];
        for k in self.order_of(t, types.len()) {
            let start = parts.len();
            parts.extend_from_slice(&self.parts(types[k]));
            fields[k] = (start..parts.len()).collect();
            if parts.len() > FLAT {
                return None;
            }
        }
        Some(Flat { parts: parts.into(), tagged: false, ctors: vec![fields] })
    }

    /// Sum `t`, of `n` constructors, as its tag and the parts of one, unless they are too many.
    fn sum(&mut self, t: TypeId, n: u32) -> Option<Flat> {
        self.sum_with(t, n, false).or_else(|| self.sum_with(t, n, true))
    }

    /// The same, with the floats held where integers are if `shared`.
    fn sum_with(&mut self, t: TypeId, n: u32, shared: bool) -> Option<Flat> {
        const KINDS: [Layout; 3] = [Layout::Ptr, Layout::Int, Layout::Float];
        let kind = |l| if shared && l == Layout::Float { Layout::Int } else { l };
        let kind = |l| KINDS.iter().position(|&k| k == kind(l)).expect("a value's layout");
        // Each field's parts by their kind and their place within it, then those of any one.
        let mut most = [0; KINDS.len()];
        let mut ctors = Vec::new();
        for tag in 0..n {
            let mut used = [0; KINDS.len()];
            let mut fields = Vec::new();
            for ty in self.fields(t, tag) {
                let place = |&l: &Layout| {
                    let k = kind(l);
                    used[k] += 1;
                    (k, used[k] - 1)
                };
                fields.push(self.parts(ty).iter().map(place).collect::<Vec<(usize, usize)>>());
            }
            for (most, used) in most.iter_mut().zip(used) {
                *most = used.max(*most);
            }
            if 1 + most.iter().sum::<usize>() > SUM {
                return None;
            }
            ctors.push(fields);
        }
        let start = [1, 1 + most[0], 1 + most[0] + most[1]];
        let place = |field: Vec<(usize, usize)>| field.into_iter().map(|(k, i)| start[k] + i).collect();
        let ctors = ctors.into_iter().map(|c| c.into_iter().map(place).collect()).collect();
        let kinds = KINDS.iter().zip(most).flat_map(|(&l, n)| std::iter::repeat_n(l, n));
        let parts = [Layout::Int].into_iter().chain(kinds).collect();
        Some(Flat { parts, tagged: true, ctors })
    }

    /// The union `t` is of, if it is one.
    fn union(&self, t: TypeId) -> Option<UnionId> {
        match self.types[t] {
            Type::Union(u, _) => Some(u),
            _ => None,
        }
    }

    /// The `n` fields of a constructor of union `t` or of record `t`, in the order they are held.
    fn order_of(&self, t: TypeId, n: usize) -> Vec<usize> {
        let mut order: Vec<usize> = (0..n).collect();
        if let Type::Record(names, _) = &self.types[t] {
            order.sort_by_key(|&k| self.core.field_ranks[&names[k]]);
        }
        order
    }

    /// The types of the fields of constructor `tag` of union `t`, or of record `t`.
    fn fields(&mut self, t: TypeId, tag: u32) -> Vec<TypeId> {
        match &self.types[t] {
            Type::Record(_, types) => types.to_vec(),
            Type::Union(u, args) => {
                let union = &self.core.unions[*u];
                let map: Vec<(TypeId, TypeId)> =
                    union.params.iter().copied().zip(args.iter().copied()).collect();
                let fields = union.ctors[tag as usize].iter();
                fields.map(|&f| self.types.subst(f, &map)).collect()
            }
            _ => unreachable!("a record or a union has fields"),
        }
    }

    /// The layout of a value of `t` held as one part.
    fn head(&self, t: TypeId) -> Layout {
        match &self.types[t] {
            Type::Int | Type::Char => Layout::Int,
            Type::Float => Layout::Float,
            Type::String | Type::Fn(_) => Layout::Ptr,
            Type::Union(u, _) if self.core.unions[*u].ctors.iter().all(Vec::is_empty) => Layout::Int,
            Type::Record(names, _) if names.is_empty() => Layout::Int,
            Type::Union(..) | Type::Record(..) => Layout::Ptr,
            Type::Var { .. } | Type::VarApp(_) | Type::Error => {
                unreachable!("monomorphic Core holds no type variable (B-I2) and no poison")
            }
        }
    }

    /// Whether `u` holds itself: a sum in any way, a product with no such sum, always an object,
    /// between. A property of the union, whatever its arguments, so an argument counts as held.
    /// Any cycle of types that hold each other has a union this is true of, which ends it.
    fn endless(&mut self, u: UnionId) -> bool {
        if let Some(&known) = self.endless.get(&u) {
            return known;
        }
        let core = self.core;
        let product = |v: UnionId| core.unions[v].ctors.len() == 1;
        let mut seen: HashSet<UnionId> = HashSet::default();
        let mut stack: Vec<TypeId> = core.unions[u].ctors.iter().flatten().copied().collect();
        let mut found = false;
        while let Some(t) = stack.pop() {
            match &core.types[t] {
                Type::Record(_, types) | Type::VarApp(types) => stack.extend(types.iter()),
                &Type::Union(v, _) if v == u => {
                    found = true;
                    break;
                }
                Type::Union(v, args) => {
                    if *v == UnionId::LIST || product(u) && !product(*v) && self.endless(*v) {
                        continue;
                    }
                    stack.extend(args.iter());
                    if seen.insert(*v) {
                        stack.extend(core.unions[*v].ctors.iter().flatten());
                    }
                }
                _ => {}
            }
        }
        self.endless.insert(u, found);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;
    use crate::types::Union;

    use Layout::{Float, Int, Ptr};

    /// A union of `params` and `ctors`, each with the given fields.
    fn union(f: &mut Fixture, params: Vec<TypeId>, ctors: Vec<Vec<TypeId>>) -> UnionId {
        f.core.unions.push(Union { name: Some(f.name), params, ctors })
    }

    fn of(f: &mut Fixture, u: UnionId, args: &[TypeId]) -> TypeId {
        f.core.types.intern(Type::Union(u, args.into()))
    }

    /// A record of a field per type of `fields`, named `f0`, `f1`…, ranked in that order.
    fn record(f: &mut Fixture, fields: &[TypeId]) -> TypeId {
        let mut names = nuni_base::Interner::new();
        let mut named: Vec<_> =
            fields.iter().enumerate().map(|(k, &t)| (names.intern(&format!("f{k}")), t)).collect();
        for (k, &(name, _)) in named.iter().enumerate() {
            f.core.field_ranks.insert(name, k as u32);
        }
        named.sort_by_key(|&(name, _)| name);
        let (names, types): (Vec<_>, Vec<_>) = named.into_iter().unzip();
        f.core.types.intern(Type::Record(names.into(), types.into()))
    }

    #[test]
    fn scalars_and_unions_of_nullary_constructors_are_integers() {
        let mut f = Fixture::new();
        let (int, bool, string) = (f.int, f.bool, f.string);
        let list = f.list(int);
        let u = union(&mut f, vec![], vec![vec![]; 1000]);
        let many = of(&mut f, u, &[]);
        let float = f.core.types.intern(Type::Float);
        let unit = record(&mut f, &[]);
        let mut s = Shapes::new(&f.core);
        for (t, want) in
            [(int, Int), (bool, Int), (many, Int), (unit, Int), (float, Float), (string, Ptr)]
        {
            assert_eq!(*s.parts(t), [want]);
        }
        assert_eq!(*s.parts(list), [Ptr, Int]);
    }

    #[test]
    fn a_small_product_is_its_fields_wherever_it_is() {
        let mut f = Fixture::new();
        let (int, string) = (f.int, f.string);
        let inner = record(&mut f, &[int, string]);
        let v = f.core.types.var();
        let pair = union(&mut f, vec![v], vec![vec![v, int]]);
        let pair = of(&mut f, pair, &[inner]);
        let list = f.list(pair);
        let mut s = Shapes::new(&f.core);
        assert_eq!(*s.parts(pair), [Int, Ptr, Int]);
        assert_eq!(s.flat(pair).unwrap().ctors, [[vec![0, 1], vec![2]]]);
        assert_eq!((&*s.parts(list), s.flat(list)), (&[Ptr, Int][..], None));
        let cell = s.cell(list);
        assert_eq!(cell.fields, [vec![1, 0, 2]]);
        assert_eq!((&cell.layouts[..], cell.pointers), (&[Ptr, Int, Int][..], 1));
        assert_eq!(s.object(pair, 0).fields, [vec![1, 0], vec![2]], "packed");
    }

    #[test]
    fn a_wide_or_endless_product_is_an_object() {
        let mut f = Fixture::new();
        let int = f.int;
        let widest = record(&mut f, &[int; FLAT]);
        let wide = record(&mut f, &[int; FLAT + 1]);
        let holds = record(&mut f, &[wide, int]);
        // `type Never = JustOneMore Never`, and one through a list, which has values.
        let u = union(&mut f, vec![], vec![vec![]]);
        let never = of(&mut f, u, &[]);
        f.core.unions[u].ctors = vec![vec![never]];
        let u = union(&mut f, vec![], vec![vec![]]);
        let rose = of(&mut f, u, &[]);
        let children = f.list(rose);
        f.core.unions[u].ctors = vec![vec![int, children]];
        let mut s = Shapes::new(&f.core);
        assert_eq!(*s.parts(widest), [Int; FLAT]);
        assert_eq!(*s.parts(wide), [Ptr]);
        assert_eq!(*s.parts(holds), [Ptr, Int]);
        assert_eq!((&*s.parts(never), s.flat(never)), (&[Ptr][..], None));
        assert_eq!(*s.parts(rose), [Int, Ptr, Int]);
    }

    #[test]
    fn a_small_sum_is_its_tag_and_room_for_one_constructor() {
        let mut f = Fixture::new();
        let (int, string) = (f.int, f.string);
        let float = f.core.types.intern(Type::Float);
        let v = f.core.types.var();
        let maybe = union(&mut f, vec![v], vec![vec![v], vec![]]);
        let some = of(&mut f, maybe, &[int]);
        let nested = of(&mut f, maybe, &[some]);
        let mixed = union(&mut f, vec![], vec![vec![int, string], vec![float], vec![string]]);
        let mixed = of(&mut f, mixed, &[]);
        let wide = union(&mut f, vec![], vec![vec![int; SUM - 1], vec![string]]);
        let wide = of(&mut f, wide, &[]);
        let mut s = Shapes::new(&f.core);
        assert_eq!(*s.parts(some), [Int, Int]);
        assert_eq!(*s.parts(nested), [Int, Int, Int]);
        let flat = s.flat(mixed).unwrap();
        assert_eq!((&*flat.parts, flat.tagged), (&[Int, Ptr, Int, Float][..], true));
        assert_eq!(flat.ctors, [vec![vec![2], vec![1]], vec![vec![3]], vec![vec![1]]]);
        assert_eq!(s.object(mixed, 0).fields, [[1], [0]], "packed");
        assert_eq!((&*s.parts(wide), s.flat(wide)), (&[Ptr][..], None));
    }

    #[test]
    fn a_sum_too_wide_for_both_holds_a_float_where_an_integer_goes() {
        let mut f = Fixture::new();
        let (int, string) = (f.int, f.string);
        let float = f.core.types.intern(Type::Float);
        let list = f.list(int);
        // With room for each it would be five parts.
        let u = union(&mut f, vec![], vec![vec![float], vec![string], vec![int, list]]);
        let value = of(&mut f, u, &[]);
        // Room for each is no more than the most here.
        let u = union(&mut f, vec![], vec![vec![float], vec![int]]);
        let number = of(&mut f, u, &[]);
        let mut s = Shapes::new(&f.core);
        assert_eq!(*s.parts(value), [Int, Ptr, Int, Int]);
        let flat = s.flat(value).expect("flat");
        assert_eq!(flat.ctors, [vec![vec![2]], vec![vec![1]], vec![vec![2], vec![1, 3]]]);
        // Its own object holds it as it is.
        assert_eq!(s.object(value, 0).layouts, [Float]);
        assert_eq!(*s.parts(number), [Int, Int, Float]);
    }

    #[test]
    fn a_sum_that_holds_itself_is_an_object() {
        let mut f = Fixture::new();
        let int = f.int;
        let v = f.core.types.var();
        let maybe = union(&mut f, vec![v], vec![vec![v], vec![]]);
        // `type Chain = Link Int (Maybe Chain)`: the product ends the cycle.
        let u = union(&mut f, vec![], vec![vec![]]);
        let chain = of(&mut f, u, &[]);
        let next = of(&mut f, maybe, &[chain]);
        f.core.unions[u].ctors = vec![vec![int, next]];
        // A sum with a direct recursive edge still needs an object.
        let u = union(&mut f, vec![], vec![vec![], vec![]]);
        let recursive = of(&mut f, u, &[]);
        f.core.unions[u].ctors = vec![vec![], vec![recursive]];
        // `type Json = Null | Many (List Json)`.
        let u = union(&mut f, vec![], vec![vec![], vec![]]);
        let json = of(&mut f, u, &[]);
        let many = f.list(json);
        f.core.unions[u].ctors = vec![vec![], vec![many]];
        let mut s = Shapes::new(&f.core);
        assert_eq!(*s.parts(chain), [Ptr]);
        assert_eq!(*s.parts(next), [Int, Ptr]);
        assert_eq!(*s.parts(recursive), [Ptr]);
        // A list breaks the cycle. Many holds its block and position inline.
        assert_eq!(*s.parts(json), [Int, Ptr, Int]);
        assert_eq!(s.cell(many).layouts, [Ptr, Int, Int]);
    }

    #[test]
    fn a_record_is_ordered_by_name_within_each_kind() {
        let mut f = Fixture::new();
        let (int, string) = (f.int, f.string);
        let r = record(&mut f, &[int, string, int]);
        let mut s = Shapes::new(&f.core);
        assert_eq!(*s.parts(r), [Int, Ptr, Int]);
        let Type::Record(names, _) = &f.core.types[r] else { unreachable!("a record") };
        let ranks = names.iter().map(|n| f.core.field_ranks[n]);
        let slots: Vec<(u32, u32)> =
            ranks.zip(s.object(r, 0).fields.iter().map(|slots| slots[0])).collect();
        for (rank, slot) in slots {
            assert_eq!(slot, [1, 0, 2][rank as usize]);
        }
    }

    #[test]
    fn a_type_past_the_headers_widths_does_not_fit() {
        let mut f = Fixture::new();
        let (int, string) = (f.int, f.string);
        let mut ctors = vec![vec![]; MAX_CTORS - 1];
        ctors.push(vec![int]);
        let widest = union(&mut f, vec![], ctors.clone());
        let widest = of(&mut f, widest, &[]);
        ctors.push(vec![]);
        let many = union(&mut f, vec![], ctors);
        let too_many = of(&mut f, many, &[]);

        // Scalar fields do not count against the pointers.
        let mut fields = vec![string; MAX_POINTERS];
        fields.push(int);
        let full = union(&mut f, vec![], vec![vec![], fields.clone()]);
        let full = of(&mut f, full, &[]);
        let full_record = record(&mut f, &fields);
        fields.push(string);
        let over = union(&mut f, vec![], vec![vec![], fields.clone()]);
        let too_wide = of(&mut f, over, &[]);
        let wide_record = record(&mut f, &fields);
        let mut s = Shapes::new(&f.core);
        for t in [widest, full, full_record] {
            assert_eq!(s.check(t), Ok(()));
        }
        assert_eq!(s.check(too_many), Err(LayoutError::Constructors(many)));
        assert_eq!(s.check(too_wide), Err(LayoutError::Fields(over, 1)));
        assert_eq!(s.check(wide_record), Err(LayoutError::Record));
    }
}
