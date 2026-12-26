//! The interpreter's values and heap: a value is a small `Copy` word (an `Int`, a `Float`, a
//! `Char`, a constructor with no fields as its tag, or an object's index), and objects live in a
//! per-run arena dropped at once, so freeing never recurses (a single region in the
//! sense of Tofte and Talpin, "Region-Based Memory Management", Information and Computation
//! 1997). Constructors' and records' fields, closures' captures and partial applications'
//! arguments are ranges of one flat value array, strings ranges of one byte array, records'
//! field names ranges of one name array (an update shares its record's).
//!
//! The reserve bounds the arena's arrays: they grow by doubling, and a growth that
//! would take their allocated bytes past it is the `out-of-memory` trap, the binary's for its
//! own reserve. The machine's stacks (its value slots, frames and operands) are bounded by
//! the depth limit instead, and its per-lambda captures by the program's size.
//!
//! Equality, comparison and append walk from explicit stacks, since lists are as long as the
//! program makes them.

use std::cmp::Ordering;

use nuni_base::{Range, Symbol};

use crate::class::Base;
use crate::types::{TypeId, UnionId};
use crate::eval::primitive::Primitive;
use crate::ir::{Core, DefId, ExprId};
use crate::lower::{CONS, EQ, FALSE, GT, LT, TRUE};
use crate::trap::Trap;

/// A value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Value {
    Int(i64),
    /// A `Float`: its bits.
    Float(u64),
    Char(u32),
    /// The union distinguishes tags shared by e.g. True, LT and [].
    Imm(UnionId, u32),
    /// An object of the heap.
    Obj(u32),
}

impl Value {
    /// The number `self` is as a `Float`: a `Float`'s value, or an `Int`'s nearest. Lowered
    /// Core types an integer literal in code polymorphic over `number` by a variable, so it is
    /// an `Int` even where that code runs at `Float`, and a `Float` operation meeting it takes
    /// the `Float` it denotes; code computing on such literals alone runs at `Int` there.
    pub(crate) fn float(self) -> Option<f64> {
        match self {
            Value::Float(bits) => Some(f64::from_bits(bits)),
            Value::Int(n) => Some(n as f64),
            _ => None,
        }
    }
}

/// As in native code, what `compare` says where neither comes first (NaN) is GT.
pub(crate) fn float_order(x: f64, y: f64) -> Ordering {
    x.partial_cmp(&y).unwrap_or(Ordering::Greater)
}

/// The order of two values that are no objects (numbers, characters, tags); none if they are
/// not of one kind.
fn scalar_order(a: Value, b: Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(&y)),
        (Value::Char(x), Value::Char(y)) => Some(x.cmp(&y)),
        (Value::Imm(_, x), Value::Imm(_, y)) => Some(x.cmp(&y)),
        _ => Some(float_order(a.float()?, b.float()?)),
    }
}

/// What a closure runs.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Code {
    /// A lambda of a definition's body, made under type substitution `tenv` (the machine's).
    Lam { def: DefId, lam: ExprId, tenv: u32 },
    /// A primitive.
    Primitive(Primitive),
    /// A comparison of values of a type a part of which has an instance written for it.
    Compare { by: Primitive, of: TypeId },
    /// `Dict.hash` or `Dict.isHashed` for keys of a type.
    Key { hash: bool, of: TypeId },
}

/// A heap object.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Obj {
    /// A constructor with fields.
    Con { union: UnionId, tag: u32, fields: Range<Value> },
    /// A record with fields: their names, in the order of their text, and their values.
    Record { names: Range<Symbol>, fields: Range<Value> },
    /// A string's bytes.
    Str(Range<u8>),
    /// A function of `arity` parameters: a lambda with the values of the variables it
    /// captures ([`crate::eval`]), or a primitive.
    Closure { code: Code, arity: u32, env: Range<Value> },
    /// A function applied to fewer arguments than it takes.
    Pap { func: Value, args: Range<Value> },
}

/// The entries of a library `Dict` that are left, the next one last.
struct Cursor(Vec<(Value, Value)>);

impl Cursor {
    /// A few entries, a table's index and entries, a number and parts, a tree's node
    /// (color, key, value, left, right), or a number and a tree.
    fn new(dict: Value, heap: &Heap) -> Self {
        let (mut entries, mut steps) = (Vec::new(), vec![(dict, false)]);
        while let Some((dict, own)) = steps.pop() {
            match heap.tag(dict) {
                3 if own => entries.push((heap.field(dict, 1), heap.field(dict, 2))),
                3 => steps.extend([(heap.field(dict, 3), false), (dict, true), (heap.field(dict, 4), false)]),
                4 => steps.push((heap.field(dict, 1), false)),
                2 => steps.extend(heap.items(heap.field(dict, 1)).into_iter().map(|part| (part, false))),
                k => {
                    let list = heap.items(heap.field(dict, k));
                    entries.extend(list.iter().rev().map(|&e| (heap.field(e, 0), heap.field(e, 1))));
                }
            }
        }
        Self(entries)
    }

    fn next(&mut self) -> Option<(Value, Value)> {
        self.0.pop()
    }

    /// The entries in the order of their keys, for a comparison: a hash gives them none.
    fn sorted(mut self, heap: &Heap) -> Self {
        self.0.sort_by(|a, b| heap.compare(b.0, a.0));
        self
    }
}

/// The arena.
pub(crate) struct Heap<'c> {
    pub(crate) core: &'c Core,
    objs: Vec<Obj>,
    values: Vec<Value>,
    bytes: Vec<u8>,
    names: Vec<Symbol>,
    /// The last list read by index. Cells in this arena are immutable and never move between ids.
    indexed: Option<Value>,
    cells: Vec<u32>,
    /// The most bytes the arrays may hold allocated.
    reserve: usize,
}

impl<'c> Heap<'c> {
    pub(crate) fn new(core: &'c Core, reserve: usize) -> Self {
        Heap {
            core,
            indexed: None,
            cells: Vec::new(),
            objs: Vec::new(),
            values: Vec::new(),
            bytes: Vec::new(),
            names: Vec::new(),
            reserve,
        }
    }

    /// The bytes the arrays hold allocated.
    fn footprint(&self) -> usize {
        self.objs.capacity() * size_of::<Obj>()
            + self.values.capacity() * size_of::<Value>()
            + self.bytes.capacity()
            + self.cells.capacity() * size_of::<u32>()
            + self.names.capacity() * size_of::<Symbol>()
    }

    fn alloc(&mut self, obj: Obj) -> Result<Value, Trap> {
        let footprint = self.footprint();
        make_room(&mut self.objs, 1, footprint, self.reserve)?;
        self.objs.push(obj);
        Ok(Value::Obj(self.objs.len() as u32 - 1))
    }

    fn store(&mut self, values: &[Value]) -> Result<Range<Value>, Trap> {
        let footprint = self.footprint();
        make_room(&mut self.values, values.len(), footprint, self.reserve)?;
        Ok(Range::push(&mut self.values, values.iter().copied()))
    }

    /// Constructor `tag` with `fields`: its tag alone if it has none.
    pub(crate) fn con(
        &mut self,
        union: UnionId,
        tag: u32,
        fields: &[Value],
    ) -> Result<Value, Trap> {
        if fields.is_empty() {
            return Ok(Value::Imm(union, tag));
        }
        let fields = self.store(fields)?;
        self.alloc(Obj::Con { union, tag, fields })
    }

    /// A record of `fields`, named, in the order of their names' text: a field-less one is
    /// unit-like.
    pub(crate) fn record(&mut self, fields: &[(Symbol, Value)]) -> Result<Value, Trap> {
        let footprint = self.footprint();
        make_room(&mut self.names, fields.len(), footprint, self.reserve)?;
        let names = Range::push(&mut self.names, fields.iter().map(|&(n, _)| n));
        let values: Vec<Value> = fields.iter().map(|&(_, v)| v).collect();
        let fields = self.store(&values)?;
        self.alloc(Obj::Record { names, fields })
    }

    /// Record `r` with the fields named in `changes` replaced.
    pub(crate) fn update(&mut self, r: Value, changes: &[(Symbol, Value)]) -> Result<Value, Trap> {
        let Obj::Record { names, fields } = self.obj(r) else {
            unreachable!("{r:?} is not a record")
        };
        let mut values = self.values(fields).to_vec();
        for &(name, v) in changes {
            values[self.position(names, name)] = v;
        }
        let fields = self.store(&values)?;
        self.alloc(Obj::Record { names, fields })
    }

    /// Field `name` of record `r`.
    pub(crate) fn access(&self, r: Value, name: Symbol) -> Value {
        let Obj::Record { names, fields } = self.obj(r) else {
            unreachable!("{r:?} is not a record")
        };
        self.values(fields)[self.position(names, name)]
    }

    /// Where `name` is among a record's `names`.
    fn position(&self, names: Range<Symbol>, name: Symbol) -> usize {
        names.of(&self.names).iter().position(|&n| n == name).expect("a checked access")
    }

    /// A string of `bytes`.
    pub(crate) fn string(&mut self, bytes: &[u8]) -> Result<Value, Trap> {
        let footprint = self.footprint();
        make_room(&mut self.bytes, bytes.len(), footprint, self.reserve)?;
        let bytes = Range::push(&mut self.bytes, bytes.iter().copied());
        self.alloc(Obj::Str(bytes))
    }

    pub(crate) fn slice(&mut self, s: Value, at: std::ops::Range<usize>) -> Result<Value, Trap> {
        let Obj::Str(bytes) = self.obj(s) else { unreachable!("string") };
        self.alloc(Obj::Str(Range::new(bytes.start + at.start as u32, at.len() as u32)))
    }

    /// Extend a prefix at the arena frontier. Older versions still see
    /// exactly their original lengths.
    pub(crate) fn push_bytes(&mut self, s: Value, suffix: &[u8]) -> Result<Value, Trap> {
        let Obj::Str(bytes) = self.obj(s) else { unreachable!("string") };
        let start = bytes.start as usize;
        let from = if bytes.as_usize().end == self.bytes.len() {
            start
        } else {
            let footprint = self.footprint();
            make_room(&mut self.bytes, bytes.len as usize, footprint, self.reserve)?;
            let from = self.bytes.len();
            self.bytes.extend_from_within(bytes.as_usize());
            from
        };
        let footprint = self.footprint();
        make_room(&mut self.bytes, suffix.len(), footprint, self.reserve)?;
        self.bytes.extend_from_slice(suffix);
        self.alloc(Obj::Str(Range::since(from, &self.bytes)))
    }

    pub(crate) fn closure(&mut self, code: Code, arity: u32, env: &[Value]) -> Result<Value, Trap> {
        let env = self.store(env)?;
        self.alloc(Obj::Closure { code, arity, env })
    }

    pub(crate) fn pap(&mut self, func: Value, args: &[Value]) -> Result<Value, Trap> {
        let args = self.store(args)?;
        self.alloc(Obj::Pap { func, args })
    }

    pub(crate) fn obj(&self, v: Value) -> Obj {
        let Value::Obj(k) = v else { unreachable!("{v:?} is not an object") };
        self.objs[k as usize]
    }

    /// The values of a constructor's fields, a closure's environment or a partial
    /// application's arguments.
    pub(crate) fn values(&self, s: Range<Value>) -> &[Value] {
        s.of(&self.values)
    }

    /// Sets capture `index` of a closure (a recursive group's own closures).
    pub(crate) fn set_env(&mut self, closure: Value, index: usize, v: Value) {
        let Obj::Closure { env, .. } = self.obj(closure) else { unreachable!("a closure") };
        self.values[env.as_usize()][index] = v;
    }

    pub(crate) fn str(&self, v: Value) -> &[u8] {
        let Obj::Str(s) = self.obj(v) else { unreachable!("{v:?} is not a string") };
        s.of(&self.bytes)
    }

    /// A constructor's tag.
    pub(crate) fn tag(&self, v: Value) -> u32 {
        match v {
            Value::Imm(_, tag) => tag,
            _ => match self.obj(v) {
                Obj::Con { tag, .. } => tag,
                _ => unreachable!("{v:?} is not a constructor"),
            },
        }
    }

    /// Field `index` of a constructor with fields.
    pub(crate) fn field(&self, v: Value, index: u32) -> Value {
        let Obj::Con { fields, .. } = self.obj(v) else { unreachable!("{v:?} has no fields") };
        self.values(fields)[index as usize]
    }

    /// Before specialization the constructor identity carried by each value
    /// does the work of the generated formatters. Keep recursion off the host stack.
    pub(crate) fn debug(&self, value: Value) -> String {
        use crate::Prim;
        enum Show<'a> {
            Text(&'a str),
            Item(Value, bool),
            Tail(Value),
            Entries(Cursor, bool, bool),
        }
        use Show::*;
        let known = self.core.known;
        let mut result = String::new();
        let mut stack = vec![Item(value, false)];
        while let Some(task) = stack.pop() {
            let (value, nested) = match task {
                Text(s) => {
                    result.push_str(s);
                    continue;
                }
                Tail(cell) => {
                    if let Value::Obj(_) = cell {
                        result.push(',');
                        stack.push(Tail(self.field(cell, 1)));
                        stack.push(Item(self.field(cell, 0), false));
                    } else {
                        result.push(']');
                    }
                    continue;
                }
                Entries(mut cursor, set, first) => {
                    if let Some((k, v)) = cursor.next() {
                        if !first {
                            result.push(',');
                        }
                        stack.push(Entries(cursor, set, false));
                        if !set {
                            result.push('(');
                            stack.extend([Text(")"), Item(v, false), Text(",")]);
                        }
                        stack.push(Item(k, false));
                    } else {
                        result.push(']');
                    }
                    continue;
                }
                Item(v, nested) => (v, nested),
            };
            match value {
                Value::Int(n) => result.push_str(&n.to_string()),
                Value::Float(bits) => result.push_str(&crate::float::to_text(f64::from_bits(bits))),
                Value::Char(c) => {
                    result.push_str(&Prim::quoted(&char::from_u32(c).unwrap().to_string(), '\''))
                }
                Value::Imm(UnionId::UNIT, _) => result.push_str("()"),
                Value::Imm(UnionId::LIST, _) => result.push_str("[]"),
                Value::Imm(u, _) if known.dict == Some(u) => {
                    result.push_str(if nested { "(Dict.fromList [])" } else { "Dict.fromList []" })
                }
                Value::Imm(u, tag) => result.push_str(&self.core.ctor_names[&u][tag as usize]),
                Value::Obj(_) => match self.obj(value) {
                    Obj::Closure { .. } | Obj::Pap { .. } => result.push_str("<function>"),
                    Obj::Str(_) => result.push_str(&Prim::quoted(
                        std::str::from_utf8(self.str(value)).unwrap(),
                        '"',
                    )),
                    Obj::Record { names, fields } => {
                        result.push('{');
                        stack.push(Text(if names.len == 0 { "}" } else { " }" }));
                        for (i, (&n, &v)) in
                            names.of(&self.names).iter().zip(self.values(fields)).enumerate().rev()
                        {
                            stack.extend([
                                Item(v, false),
                                Text(" = "),
                                Text(&self.core.field_names[&n]),
                                Text(if i == 0 { " " } else { ", " }),
                            ]);
                        }
                    }
                    Obj::Con { union: UnionId::LIST, .. } => {
                        result.push('[');
                        stack.push(Tail(self.field(value, 1)));
                        stack.push(Item(self.field(value, 0), false));
                    }
                    Obj::Con { union, .. }
                        if known.dict == Some(union) || known.set == Some(union) =>
                    {
                        if nested {
                            result.push('(');
                            stack.push(Text(")"));
                        }
                        let set = known.set == Some(union);
                        result.push_str(if set { "Set.fromList [" } else { "Dict.fromList [" });
                        let tree = if set { self.field(value, 0) } else { value };
                        stack.push(Entries(Cursor::new(tree, self), set, true));
                    }
                    Obj::Con { union, tag, fields } => {
                        let tuple = self.core.unions[union].is_tuple();
                        if tuple || nested {
                            result.push('(');
                            stack.push(Text(")"));
                        }
                        if !tuple {
                            result.push_str(&self.core.ctor_names[&union][tag as usize]);
                        }
                        for (i, &v) in self.values(fields).iter().enumerate().rev() {
                            stack.push(Item(v, !tuple));
                            if !tuple || i > 0 {
                                stack.push(Text(if tuple { "," } else { " " }));
                            }
                        }
                    }
                },
            }
        }
        result
    }

    /// Structural equality, leftmost difference first; functions trap (`language.md`:
    /// functions have no equality).
    pub(crate) fn equal(&self, a: Value, b: Value) -> Result<bool, Trap> {
        enum Check {
            Pair(Value, Value),
            Entries(Cursor, Cursor),
        }
        let mut pairs = vec![Check::Pair(a, b)];
        while let Some(check) = pairs.pop() {
            let (a, b) = match check {
                Check::Pair(a, b) => (a, b),
                Check::Entries(mut l, mut r) => match (l.next(), r.next()) {
                    (None, None) => continue,
                    (Some((k, v)), Some((key, value))) => {
                        pairs.push(Check::Entries(l, r));
                        pairs.push(Check::Pair(v, value));
                        pairs.push(Check::Pair(k, key));
                        continue;
                    }
                    _ => return Ok(false),
                },
            };
            let (Value::Obj(_), Value::Obj(_)) = (a, b) else {
                if scalar_order(a, b) != Some(Ordering::Equal) {
                    return Ok(false);
                }
                continue;
            };
            match (self.obj(a), self.obj(b)) {
                (Obj::Con { union, .. }, _) if Some(union) == self.core.known.dict => {
                    pairs.push(Check::Entries(Cursor::new(a, self).sorted(self), Cursor::new(b, self).sorted(self)));
                }
                (Obj::Con { tag: s, .. }, Obj::Con { tag: t, .. }) if s != t => return Ok(false),
                // A record's fields are in the order of their names' text, which `==` follows.
                (Obj::Con { fields: f, .. }, Obj::Con { fields: g, .. })
                | (Obj::Record { fields: f, .. }, Obj::Record { fields: g, .. }) => {
                    let (f, g) = (self.values(f), self.values(g));
                    pairs.extend(f.iter().zip(g).rev().map(|(&a, &b)| Check::Pair(a, b)));
                }
                (Obj::Str(_), Obj::Str(_)) => {
                    if self.str(a) != self.str(b) {
                        return Ok(false);
                    }
                }
                (Obj::Closure { .. } | Obj::Pap { .. }, _) => return Err(Trap::FunctionEquality),
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// Part `k` of a constructor's or a record's value.
    pub(crate) fn part(&self, v: Value, k: usize) -> Value {
        match self.obj(v) {
            Obj::Con { fields, .. } | Obj::Record { fields, .. } => self.values(fields)[k],
            _ => unreachable!("only constructors and records have parts"),
        }
    }

    /// `base`'s result for two values whose constructors are in the order `order`.
    pub(crate) fn ordered(&self, base: Base, order: Ordering) -> Value {
        let known = self.core.known;
        match base {
            Base::Equal => {
                let tag = if order.is_eq() { TRUE } else { FALSE };
                Value::Imm(known.bool.expect("Bool"), tag)
            }
            Base::Order => {
                let tag = match order {
                    Ordering::Less => LT,
                    Ordering::Equal => EQ,
                    Ordering::Greater => GT,
                };
                Value::Imm(known.order.expect("Order"), tag)
            }
        }
    }

    /// The order on comparable values: numbers and characters by value, strings bytewise
    /// (so by scalar value), lists and tuples lexicographically.
    pub(crate) fn compare(&self, a: Value, b: Value) -> Ordering {
        let mut pairs = vec![(a, b)];
        while let Some((a, b)) = pairs.pop() {
            let order = match (a, b) {
                // Constructors in the order of their declaration: `[]` before any other list.
                (Value::Imm(..), Value::Obj(_)) | (Value::Obj(_), Value::Imm(..)) => {
                    self.tag(a).cmp(&self.tag(b))
                }
                (Value::Obj(_), Value::Obj(_)) => match (self.obj(a), self.obj(b)) {
                    (Obj::Str(_), Obj::Str(_)) => self.str(a).cmp(self.str(b)),
                    (Obj::Con { tag: s, .. }, Obj::Con { tag: t, .. }) if s != t => s.cmp(&t),
                    (Obj::Con { fields: f, .. }, Obj::Con { fields: g, .. })
                    | (Obj::Record { fields: f, .. }, Obj::Record { fields: g, .. }) => {
                        let (f, g) = (self.values(f), self.values(g));
                        pairs.extend(f.iter().copied().zip(g.iter().copied()).rev());
                        Ordering::Equal
                    }
                    _ => unreachable!("functions are not ordered"),
                },
                _ => scalar_order(a, b).unwrap_or_else(|| {
                    unreachable!("{a:?} and {b:?} are not of one comparable type")
                }),
            };
            if order.is_ne() {
                return order;
            }
        }
        Ordering::Equal
    }

    /// `a ++ b`: two strings, or two lists (`a`'s cells copied in front of `b`).
    pub(crate) fn append(&mut self, a: Value, b: Value) -> Result<Value, Trap> {
        if matches!(a, Value::Obj(_)) && matches!(self.obj(a), Obj::Str(_)) {
            let suffix = self.str(b).to_vec();
            return self.push_bytes(a, &suffix);
        }
        let heads = self.items(a);
        self.list_onto(heads, b)
    }

    /// Index one list at a time, so a merge pass walks its cells just once.
    pub(crate) fn list_index(&mut self, list: Value) -> Result<&[u32], Trap> {
        if self.indexed != Some(list) {
            self.indexed = None;
            self.cells.clear();
            let mut cell = list;
            while let Value::Obj(id) = cell {
                let footprint = self.footprint();
                make_room(&mut self.cells, 1, footprint, self.reserve)?;
                self.cells.push(id);
                cell = self.field(cell, 1);
            }
            self.indexed = Some(list);
        }
        Ok(&self.cells)
    }

    /// The items of list `list`.
    pub(crate) fn items(&self, list: Value) -> Vec<Value> {
        let mut items = Vec::new();
        let mut cell = list;
        while let Value::Obj(_) = cell {
            items.push(self.field(cell, 0));
            cell = self.field(cell, 1);
        }
        items
    }

    /// The list of `items` in front of `tail`.
    pub(crate) fn list_onto(&mut self, items: Vec<Value>, tail: Value) -> Result<Value, Trap> {
        items
            .into_iter()
            .rev()
            .try_fold(tail, |tail, head| self.con(UnionId::LIST, CONS, &[head, tail]))
    }
}

/// Makes room in `v` for `n` more items, doubling its capacity, unless that would take the
/// heap's `footprint` past `reserve`.
fn make_room<T>(v: &mut Vec<T>, n: usize, footprint: usize, reserve: usize) -> Result<(), Trap> {
    let need = v.len() + n;
    if need <= v.capacity() {
        return Ok(());
    }
    let capacity = need.max(2 * v.capacity()).max(64);
    if footprint + (capacity - v.capacity()) * size_of::<T>() > reserve {
        return Err(Trap::OutOfMemory);
    }
    v.reserve_exact(capacity - v.len());
    Ok(())
}
