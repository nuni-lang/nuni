//! The Low interpreter's values and heap. A value is a `Copy` word as Low holds it: an `Int`
//! (also a `Char`, a `Bool` or a tag), a `Float`, an immediate, or an object's index. Each
//! object owns its fields, so one can be freed alone; an index is never reused, so a use after
//! a free names a freed object rather than another one. A hole, a field an object is made with
//! and a store fills, is a value of its own, so a read of it or a second store is caught.
//!
//! Objects are counted as the runtime counts them: an object starts with its maker's
//! reference, `dup` and `drop` add and remove one, and the last drop frees the object and drops
//! what it held, from a work list rather than by recursion. Static objects (string literals,
//! Low's constants) are never counted, as their count of 0 says. Reading, duplicating or
//! dropping a freed object is a broken count, never the program's meaning: an internal error.
//!
//! Allocation is charged as the runtime allocates it: a one-word header and a word per field
//! (a string's length word and its bytes rounded up to words, a closure's info word and its
//! captures), against the live-data limit whose exhaustion is the `out-of-memory` trap;
//! freeing gives the bytes back. Static objects
//! are the binary's static data and cost nothing.

use nuni_core::{CONS, NIL, Trap};

use crate::ir::{Cell, FuncId};

/// A value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Value {
    /// An `int64_t`.
    Int(i64),
    /// A `double`: its bits.
    Float(u64),
    /// Nullary constructor `k` of a union with fields elsewhere.
    Imm(u32),
    /// An object of the heap.
    Obj(u32),
    /// A field to be filled once ([`crate::Stmt::Store`]), never read.
    Hole,
    /// The address of a field of an object.
    Slot(u32, u32),
    /// The memory of an object taken apart, of this many bytes, or none (0): used once.
    Token(u32),
}

/// A heap object.
#[derive(Debug)]
pub(crate) enum Obj {
    /// A constructor with fields, in slot order.
    Con { tag: u32, fields: Box<[Value]> },
    /// A block of a list.
    List(List),
    /// A string's bytes.
    Str(Vec<u8>),
    /// An immutable byte range of a flat string.
    Slice { root: Value, start: usize, len: usize },
    /// A closure of a function, holding its captures.
    Closure { func: FuncId, captures: Box<[Value]> },
    /// A function applied to fewer arguments than it takes.
    Pap { func: Value, args: Box<[Value]> },
}

/// A block of a list, as the runtime has it but for room before its elements: a list with one
/// more element is always a new block here, whose position is 0. An element's word moved out of a
/// block written in place is a hole. It owns its elements from `used`
/// on, and what follows them.
#[derive(Debug)]
pub(crate) struct List {
    /// What its elements are like.
    pub(crate) cell: Cell,
    /// Their words.
    pub(crate) words: Vec<Value>,
    /// The first element not moved out.
    pub(crate) used: usize,
    /// The list it goes on with: a block and a position.
    pub(crate) next: (Value, i64),
}

impl List {
    fn width(&self) -> usize {
        self.cell.width as usize
    }

    /// How many elements it has, those moved out too.
    pub(crate) fn len(&self) -> usize {
        self.words.len() / self.width()
    }

    /// The pointer-like words of the elements from `from` to `to`.
    fn pointers(&self, from: usize, to: usize) -> impl Iterator<Item = Value> + '_ {
        let of = |i: usize| self.words[i * self.width()..][..self.cell.pointers as usize].iter().copied();
        (from..to).flat_map(of)
    }
}

/// The bytes of a header or a field.
const WORD: usize = 8;

impl Obj {
    /// The bytes the runtime allocates for it.
    fn size(&self) -> usize {
        let words = match self {
            Obj::Con { fields, .. } => fields.len(),
            Obj::List(list) => 3 + list.words.len(),
            Obj::Str(bytes) => 1 + bytes.capacity().div_ceil(WORD),
            Obj::Slice { .. } => 3,
            Obj::Closure { captures, .. } => 1 + captures.len(),
            Obj::Pap { args, .. } => args.len() + 2,
        };
        WORD * (1 + words)
    }

    /// The values it holds, each one of its references.
    fn held(&self) -> Vec<Value> {
        let (first, rest) = match self {
            Obj::Con { fields, .. } => (None, &fields[..]),
            Obj::List(list) => return list.pointers(list.used, list.len()).chain([list.next.0]).collect(),
            Obj::Slice { root, .. } => (Some(*root), &[][..]),
            Obj::Str(_) => (None, &[][..]),
            Obj::Closure { captures, .. } => (None, &captures[..]),
            Obj::Pap { func, args } => (Some(*func), &args[..]),
        };
        first.into_iter().chain(rest.iter().copied()).collect()
    }
}

/// An object and its count, 0 for a static object; none once freed.
struct Slot {
    count: u32,
    obj: Option<Obj>,
}

/// The objects.
pub(crate) struct Heap {
    slots: Vec<Slot>,
    /// The bytes allocated objects not yet freed take.
    used: usize,
    /// The most they may take.
    reserve: usize,
    /// How many allocated objects are not yet freed.
    live: usize,
}

impl Heap {
    pub(crate) fn new(reserve: usize) -> Heap {
        Heap { slots: Vec::new(), used: 0, reserve, live: 0 }
    }

    /// `obj`, allocated with its maker's reference: charged to the reserve.
    pub(crate) fn alloc(&mut self, obj: Obj) -> Result<Value, Trap> {
        let used = self.used + obj.size();
        if used > self.reserve {
            return Err(Trap::OutOfMemory);
        }
        self.used = used;
        self.live += 1;
        Ok(self.push(1, obj))
    }

    /// `obj`, static: never counted, free of charge.
    pub(crate) fn place(&mut self, obj: Obj) -> Value {
        self.push(0, obj)
    }

    fn push(&mut self, count: u32, obj: Obj) -> Value {
        self.slots.push(Slot { count, obj: Some(obj) });
        Value::Obj(self.slots.len() as u32 - 1)
    }

    /// How many allocated objects are not yet freed.
    pub(crate) fn live(&self) -> usize {
        self.live
    }

    /// The live slot of object `v`, if `v` is an object; `what` names the use, for the error
    /// that it is freed.
    fn slot(&mut self, v: Value, what: &str) -> Result<Option<&mut Slot>, Trap> {
        let Value::Obj(k) = v else { return Ok(None) };
        let slot = &mut self.slots[k as usize];
        if slot.obj.is_none() {
            return Err(Trap::Internal(format!("Low eval: a {what} of freed object {k}")));
        }
        Ok(Some(slot))
    }

    /// One more reference to `v`, if it is a counted object.
    pub(crate) fn dup(&mut self, v: Value) -> Result<(), Trap> {
        if let Some(slot) = self.slot(v, "dup")?
            && slot.count > 0
        {
            slot.count += 1;
        }
        Ok(())
    }

    /// Whether `v` is an object with one reference.
    pub(crate) fn sole(&mut self, v: Value) -> Result<bool, Trap> {
        Ok(self.slot(v, "test")?.is_some_and(|slot| slot.count == 1))
    }

    /// One reference fewer to `v`, if it is a counted object: the last frees it and drops
    /// what it held, and so on, from a work list.
    pub(crate) fn drop(&mut self, v: Value) -> Result<(), Trap> {
        let mut dead = Vec::new();
        let mut next = Some(v);
        while let Some(v) = next {
            if let Some(slot) = self.slot(v, "drop")?
                && slot.count > 0
            {
                slot.count -= 1;
                if slot.count == 0 {
                    let obj = slot.obj.take().expect("live");
                    self.used -= obj.size();
                    self.live -= 1;
                    dead.extend(obj.held());
                }
            }
            next = dead.pop();
        }
        Ok(())
    }

    /// A string of `bytes`, allocated.
    pub(crate) fn string(&mut self, bytes: Vec<u8>) -> Result<Value, Trap> {
        self.alloc(Obj::Str(bytes))
    }

    pub(crate) fn slice(&mut self, s: Value, at: std::ops::Range<usize>) -> Result<Value, Trap> {
        let (root, offset) = match self.obj(s)? {
            Obj::Slice { root, start, .. } => (*root, *start),
            _ => (s, 0),
        };
        let len = at.len();
        if len == self.str(s)?.len() {
            self.dup(s)?;
            return Ok(s);
        }
        if len <= 32 || len < self.str(root)?.len() / 4 {
            return self.string(self.str(s)?[at].to_vec());
        }
        self.dup(root)?;
        self.alloc(Obj::Slice { root, start: offset + at.start, len })
    }

    pub(crate) fn push_char(&mut self, s: Value, c: char) -> Result<Value, Trap> {
        let mut encoded = [0; 4];
        let bytes = c.encode_utf8(&mut encoded).as_bytes();
        let slot = self.slot(s, "string push")?.ok_or_else(|| confused(s, "a string"))?;
        if slot.count == 1
            && let Some(Obj::Str(buf)) = &mut slot.obj
        {
            let old = buf.capacity().div_ceil(WORD);
            buf.extend_from_slice(bytes);
            self.used += (buf.capacity().div_ceil(WORD) - old) * WORD;
            if self.used > self.reserve {
                return Err(Trap::OutOfMemory);
            }
            return Ok(s);
        }
        let mut buf = self.str(s)?.to_vec();
        buf.extend_from_slice(bytes);
        self.drop(s)?;
        self.string(buf)
    }

    /// The object `v` is.
    pub(crate) fn obj(&self, v: Value) -> Result<&Obj, Trap> {
        match v {
            Value::Obj(k) => self.slots[k as usize]
                .obj
                .as_ref()
                .ok_or_else(|| Trap::Internal(format!("Low eval: a read of freed object {k}"))),
            _ => Err(confused(v, "an object")),
        }
    }

    /// The bytes of string `v`.
    pub(crate) fn str(&self, v: Value) -> Result<&[u8], Trap> {
        match self.obj(v)? {
            Obj::Str(bytes) => Ok(bytes),
            Obj::Slice { root, start, len } => Ok(&self.str(*root)?[*start..*start + *len]),
            _ => Err(confused(v, "a string")),
        }
    }

    /// The constructor tag of `v`: an immediate's or a constructor's.
    pub(crate) fn tag(&self, v: Value) -> Result<u32, Trap> {
        match v {
            Value::Imm(k) => Ok(k),
            _ => match self.obj(v)? {
                Obj::Con { tag, .. } => Ok(*tag),
                Obj::List(_) => Ok(CONS),
                _ => Err(confused(v, "a constructor")),
            },
        }
    }

    /// Field `slot` of constructor `v`: a hole is not read.
    pub(crate) fn field(&self, v: Value, slot: u32) -> Result<Value, Trap> {
        match self.obj(v)? {
            Obj::Con { fields, .. } if (slot as usize) < fields.len() => {
                match fields[slot as usize] {
                    Value::Hole => Err(Trap::Internal("Low eval: a read of a hole".into())),
                    field => Ok(field),
                }
            }
            _ => Err(confused(v, "a constructor with that field")),
        }
    }

    /// Takes constructor `v` apart: `kept` are its pointer-like fields, by slot, a hole where
    /// one is not kept. The last reference gives up its memory, still charged, and drops what
    /// is not kept; any other is dropped, and what is kept gets a reference of its own.
    pub(crate) fn take(&mut self, v: Value, kept: &[Value]) -> Result<Value, Trap> {
        let Some(slot) = self.slot(v, "take")? else { return Err(confused(v, "an object")) };
        let Some(Obj::Con { fields, .. }) = &slot.obj else {
            return Err(confused(v, "a constructor"));
        };
        let fields = fields.to_vec();
        if fields.len() < kept.len() || fields.iter().zip(kept).any(|(f, k)| *k != Value::Hole && f != k) {
            return Err(confused(v, "a constructor of those fields"));
        }
        if slot.count != 1 {
            for &k in kept {
                self.dup(k)?;
            }
            self.drop(v)?;
            return Ok(Value::Token(0));
        }
        let size = slot.obj.take().expect("live").size();
        for (&field, &k) in fields.iter().zip(kept) {
            if k == Value::Hole {
                self.drop(field)?;
            }
        }
        Ok(Value::Token(size as u32))
    }

    /// The block of a list `v` is.
    pub(crate) fn list(&self, v: Value) -> Result<&List, Trap> {
        match self.obj(v)? {
            Obj::List(list) => Ok(list),
            _ => Err(confused(v, "a list's block")),
        }
    }

    /// Block `v`, which has an element at `at`, and that position.
    fn element(&self, v: Value, at: Value) -> Result<(&List, usize), Trap> {
        let list = self.list(v)?;
        match at {
            Value::Int(i) if (list.used..list.len()).contains(&(i as usize)) => Ok((list, i as usize)),
            _ => Err(confused(at, "an element's position")),
        }
    }

    /// Word `slot` of the element at `at` of block `v`.
    pub(crate) fn item(&self, v: Value, at: Value, slot: u32) -> Result<Value, Trap> {
        let (list, at) = self.element(v, at)?;
        Ok(list.words[at * list.width() + slot as usize])
    }

    /// The list after the element at `at` of block `v`.
    pub(crate) fn after(&self, v: Value, at: Value) -> Result<(Value, i64), Trap> {
        let (list, at) = self.element(v, at)?;
        Ok(if at + 1 < list.len() { (v, at as i64 + 1) } else { list.next })
    }

    /// Goes past the element at `at` of block `v`, consumed: `kept` are its pointer-like words, a
    /// hole where one is not kept, then what follows it.
    pub(crate) fn pass(&mut self, v: Value, at: Value, kept: &[Value]) -> Result<(), Trap> {
        let next = self.after(v, at)?.0;
        let (list, at) = self.element(v, at)?;
        let words: Vec<Value> = list.pointers(at, at + 1).chain([next]).collect();
        let last = at + 1 == list.len();
        if words.len() != kept.len() || words.iter().zip(kept).any(|(w, k)| *k != Value::Hole && w != k) {
            return Err(confused(v, "a block of that element"));
        }
        if !self.sole(v)? {
            for &k in kept {
                self.dup(k)?;
            }
            return self.drop(v);
        }
        // Only now: a list others hold too may have any number of elements before this one.
        let list = self.list(v)?;
        let before: Vec<Value> = list.pointers(list.used, at).collect();
        for (&word, &k) in words.iter().zip(kept) {
            if k == Value::Hole {
                self.drop(word)?;
            }
        }
        for word in before {
            self.drop(word)?;
        }
        let slot = self.slot(v, "pass")?.expect("a block");
        if last {
            let size = slot.obj.take().expect("live").size();
            self.used -= size;
            self.live -= 1;
        } else if let Some(Obj::List(list)) = &mut slot.obj {
            list.used = at + 1;
        }
        Ok(())
    }

    /// Elements `words` before the list `rest`, whose first element is at `at`: a new block, all
    /// consumed.
    pub(crate) fn cons(&mut self, cell: Cell, words: Vec<Value>, rest: Value, at: Value) -> Result<Value, Trap> {
        let Value::Int(at) = at else { return Err(confused(at, "a position")) };
        self.alloc(Obj::List(List { cell, words, used: 0, next: (rest, at) }))
    }

    /// The list `to` being built with elements `words` after its last, all consumed.
    pub(crate) fn add(&mut self, cell: Cell, to: Value, words: &[Value]) -> Result<Value, Trap> {
        if to == Value::Imm(NIL) {
            return self.cons(cell, words.to_vec(), to, Value::Int(0));
        }
        self.building(to)?.words.extend_from_slice(words);
        self.used += WORD * words.len();
        if self.used > self.reserve { Err(Trap::OutOfMemory) } else { Ok(to) }
    }

    /// The list `to` was being built into, going on with the list at `at` of `rest`, both consumed.
    pub(crate) fn built(&mut self, to: Value, rest: Value, at: Value) -> Result<(Value, Value), Trap> {
        if to == Value::Imm(NIL) {
            return Ok((rest, at));
        }
        let Value::Int(i) = at else { return Err(confused(at, "a position")) };
        self.building(to)?.next = (rest, i);
        Ok((to, Value::Int(0)))
    }

    /// Where element `i` of the list at `at` of block `v` is.
    pub(crate) fn seek(&self, mut v: Value, at: Value, i: Value) -> Result<(Value, i64), Trap> {
        let (Value::Int(mut at), Value::Int(mut i)) = (at, i) else { return Err(confused(i, "an index")) };
        loop {
            let list = self.list(v)?;
            let left = list.len() as i64 - at;
            if (0..left).contains(&i) {
                return Ok((v, at + i));
            }
            i -= left;
            (v, at) = list.next;
        }
    }

    /// The list at `at` of `v`, consumed and not empty, as one block no one else holds.
    fn own(&mut self, v: Value, at: Value) -> Result<(Value, Value), Trap> {
        if self.sole(v)? && self.list(v)?.next.0 == Value::Imm(NIL) {
            return Ok((v, at));
        }
        let Value::Int(mut from) = at else { return Err(confused(at, "a position")) };
        let cell = self.list(v)?.cell;
        let (mut words, mut part) = (Vec::new(), v);
        while part != Value::Imm(NIL) {
            let list = self.list(part)?;
            words.extend_from_slice(&list.words[from as usize * list.width()..]);
            (part, from) = list.next;
        }
        for element in words.chunks(cell.width as usize) {
            for &word in &element[..cell.pointers as usize] {
                self.dup(word)?;
            }
        }
        let copy = self.cons(cell, words, Value::Imm(NIL), Value::Int(0))?;
        self.drop(v)?;
        Ok((copy, Value::Int(0)))
    }

    /// Sort the consumed list by the integer or float in a slot, returning a block starting at zero.
    pub(crate) fn sort_number(&mut self, v: Value, at: Value, slot: usize) -> Result<Value, Trap> {
        if v == Value::Imm(NIL) {
            return Ok(v);
        }
        let v = self.whole(v, at)?;
        let list = self.building(v)?;
        let mut elements: Vec<_> = list.words.chunks_exact(list.width()).collect();
        elements.sort_by(|a, b| match (a[slot], b[slot]) {
            (Value::Int(a), Value::Int(b)) => a.cmp(&b),
            (Value::Float(a), Value::Float(b)) => nuni_core::Prim::order_float(f64::from_bits(a), f64::from_bits(b)),
            _ => unreachable!("a number to sort by"),
        });
        list.words = elements.into_iter().flatten().copied().collect();
        Ok(v)
    }

    /// The consumed list without element `i`.
    pub(crate) fn without(&mut self, v: Value, at: Value, i: usize) -> Result<Value, Trap> {
        let v = self.whole(v, at)?;
        let list = self.building(v)?;
        let width = list.width();
        let old: Vec<Value> = list.pointers(i, i + 1).collect();
        list.words.drain(i * width..(i + 1) * width);
        let none = list.words.is_empty();
        self.used -= width * WORD;
        for word in old {
            self.drop(word)?;
        }
        if none {
            self.drop(v)?;
            return Ok(Value::Imm(NIL));
        }
        Ok(v)
    }

    /// The list at `at` of `v`, consumed and not empty, as one block no one else holds, which begins with it.
    fn whole(&mut self, v: Value, at: Value) -> Result<Value, Trap> {
        let (v, at) = self.own(v, at)?;
        if at != Value::Int(0) {
            self.lend(v, at)?;
            let list = self.building(v)?;
            let skip = list.used * list.width();
            list.words.drain(..skip);
            list.used = 0;
            self.used -= skip * WORD;
        }
        Ok(v)
    }

    /// The list at `at` of `v` with element `i` made `words`, all consumed.
    pub(crate) fn set(&mut self, v: Value, at: Value, i: Value, words: &[Value]) -> Result<(Value, Value), Trap> {
        let (v, at) = self.own(v, at)?;
        let (_, place) = self.seek(v, at, i)?;
        let list = self.building(v)?;
        let start = place as usize * list.width();
        let old: Vec<Value> = list.pointers(place as usize, place as usize + 1).collect();
        list.words[start..][..words.len()].copy_from_slice(words);
        for word in old {
            self.drop(word)?;
        }
        Ok((v, at))
    }

    /// The list at `at` of `v`, then the one at `i` of `end`, both consumed: if that is the longer,
    /// the first goes on with it, and otherwise it is copied after the first.
    pub(crate) fn append(
        &mut self,
        cell: Cell,
        v: Value,
        at: Value,
        end: Value,
        i: Value,
    ) -> Result<(Value, Value), Trap> {
        if v == Value::Imm(NIL) {
            return Ok((end, i));
        }
        if end == Value::Imm(NIL) {
            return Ok((v, at));
        }
        let (v, at) = self.own(v, at)?;
        let (list, from) = self.element(v, at)?;
        let len = list.len() - from;
        let Value::Int(mut from) = i else { return Err(confused(i, "a position")) };
        let (mut words, mut part) = (Vec::new(), end);
        while part != Value::Imm(NIL) && words.len() <= len * cell.width as usize {
            let list = self.list(part)?;
            words.extend_from_slice(&list.words[from as usize * list.width()..]);
            (part, from) = list.next;
        }
        if words.len() > len * cell.width as usize {
            let Value::Int(i) = i else { unreachable!("checked above") };
            self.building(v)?.next = (end, i);
            return Ok((v, at));
        }
        for element in words.chunks(cell.width as usize) {
            for &word in &element[..cell.pointers as usize] {
                self.dup(word)?;
            }
        }
        self.add(cell, v, &words)?;
        self.drop(end)?;
        Ok((v, at))
    }

    /// The list at `at` of `v` with element `words` at its end, all consumed.
    pub(crate) fn push_item(
        &mut self,
        cell: Cell,
        v: Value,
        at: Value,
        words: &[Value],
    ) -> Result<(Value, Value), Trap> {
        let (v, at) = if v == Value::Imm(NIL) { (v, at) } else { self.own(v, at)? };
        Ok((self.add(cell, v, words)?, at))
    }

    /// Whether the list at `at` of `v` is one block no one else holds, whose elements before `at` are
    /// then dropped.
    pub(crate) fn lend(&mut self, v: Value, at: Value) -> Result<bool, Trap> {
        if !self.sole(v)? || self.list(v)?.next.0 != Value::Imm(NIL) {
            return Ok(false);
        }
        let (list, at) = self.element(v, at)?;
        let before: Vec<Value> = list.pointers(list.used, at).collect();
        self.building(v)?.used = at;
        for word in before {
            self.drop(word)?;
        }
        Ok(true)
    }

    /// The tag of the list at `at` of block `v`, which is written in place.
    pub(crate) fn more(&mut self, v: Value, at: Value) -> Result<u32, Trap> {
        let Value::Int(at) = at else { return Err(confused(at, "a position")) };
        Ok(if (at as usize) < self.building(v)?.len() { CONS } else { NIL })
    }

    /// Word `slot` of the element at `at` of block `v`, moved out: a hole is left.
    pub(crate) fn out(&mut self, v: Value, at: Value, slot: u32) -> Result<Value, Trap> {
        let place = {
            let (list, at) = self.element(v, at)?;
            at * list.width() + slot as usize
        };
        match std::mem::replace(&mut self.building(v)?.words[place], Value::Hole) {
            Value::Hole => Err(Trap::Internal("Low eval: a word moved out twice".into())),
            word => Ok(word),
        }
    }

    /// Element `words`, consumed, over the one at `at` of block `v`, moved out: the position after.
    pub(crate) fn put(&mut self, v: Value, at: Value, words: &[Value]) -> Result<Value, Trap> {
        let start = {
            let (list, at) = self.element(v, at)?;
            if list.pointers(at, at + 1).any(|w| w != Value::Hole && matches!(w, Value::Obj(_))) {
                return Err(Trap::Internal("Low eval: a write over an element not moved out".into()));
            }
            at * list.width()
        };
        self.building(v)?.words[start..][..words.len()].copy_from_slice(words);
        let Value::Int(at) = at else { unreachable!("an element's position") };
        Ok(Value::Int(at + 1))
    }

    /// Block `v` cut after its elements before `to`, going on with the list at `at` of `rest`, both
    /// consumed.
    pub(crate) fn cut(&mut self, v: Value, to: Value, rest: Value, at: Value) -> Result<(Value, Value), Trap> {
        let (Value::Int(end), Value::Int(i)) = (to, at) else { return Err(confused(to, "a position")) };
        let list = self.building(v)?;
        let end = end as usize;
        if list.pointers(end, list.len()).any(|w| matches!(w, Value::Obj(_))) {
            return Err(Trap::Internal("Low eval: elements cut off that were not moved out".into()));
        }
        let cut = list.words.len() - end * list.width();
        let used = list.used;
        list.words.truncate(end * list.width());
        self.used -= cut * WORD;
        if end == used {
            self.drop(v)?;
            return Ok((rest, at));
        }
        self.building(v)?.next = (rest, i);
        Ok((v, Value::Int(used as i64)))
    }

    /// The block of a list being built, which no one else holds.
    fn building(&mut self, to: Value) -> Result<&mut List, Trap> {
        match self.slot(to, "list being built")? {
            Some(Slot { count: 1, obj: Some(Obj::List(list)) }) => Ok(list),
            _ => Err(confused(to, "a list being built")),
        }
    }

    /// `obj` in the memory of `token`, or allocated if it has none.
    pub(crate) fn reuse(&mut self, token: Value, obj: Obj) -> Result<Value, Trap> {
        match token {
            Value::Token(0) => self.alloc(obj),
            Value::Token(size) if size as usize == obj.size() => Ok(self.push(1, obj)),
            _ => Err(confused(token, "the memory of an object of its size")),
        }
    }

    /// Frees the memory of `token`, if it has any.
    pub(crate) fn free(&mut self, token: Value) -> Result<(), Trap> {
        let Value::Token(size) = token else { return Err(confused(token, "a token")) };
        if size > 0 {
            self.used -= size as usize;
            self.live -= 1;
        }
        Ok(())
    }

    /// A place outside the heap, holding a hole: free of charge, as the runtime's is a local.
    pub(crate) fn root(&mut self) -> Value {
        let Value::Obj(k) = self.place(Obj::Con { tag: 0, fields: [Value::Hole].into() }) else {
            unreachable!("an object")
        };
        Value::Slot(k, 0)
    }

    /// What fills the place `root`, moved out.
    pub(crate) fn filled(&mut self, root: Value) -> Result<Value, Trap> {
        match std::mem::replace(self.hole(root)?, Value::Hole) {
            Value::Hole => Err(Trap::Internal("Low eval: a place never filled".into())),
            value => Ok(value),
        }
    }

    /// Fills the field at address `slot`, a hole, with `value`: a field filled already is never
    /// written again.
    pub(crate) fn store(&mut self, slot: Value, value: Value) -> Result<(), Trap> {
        match self.hole(slot)? {
            field @ Value::Hole => {
                *field = value;
                Ok(())
            }
            _ => Err(Trap::Internal("Low eval: a second store into a field".into())),
        }
    }

    /// The field at address `slot`, of a live object.
    fn hole(&mut self, slot: Value) -> Result<&mut Value, Trap> {
        let Value::Slot(k, i) = slot else { return Err(confused(slot, "an address")) };
        match self.slot(Value::Obj(k), "store")? {
            Some(Slot { obj: Some(Obj::Con { fields, .. }), .. }) if (i as usize) < fields.len() => {
                Ok(&mut fields[i as usize])
            }
            _ => Err(confused(slot, "a field of an object")),
        }
    }
}

/// A value of the wrong kind: Low the checker passed but this interpreter cannot run, a gap
/// of nuni's, never the program's meaning.
pub(crate) fn confused(v: Value, want: &str) -> Trap {
    Trap::Internal(format!("Low eval met {v:?} where it wants {want}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hole is filled once and never read: a read of it, or a second store, is an internal
    /// error.
    #[test]
    fn a_hole_is_filled_once_and_never_read() {
        let mut heap = Heap::new(1 << 10);
        let cell = heap.alloc(Obj::Con { tag: 1, fields: [Value::Hole, Value::Int(7)].into() });
        let cell = cell.expect("room");
        let Value::Obj(k) = cell else { unreachable!("an object") };
        let at = |slot| Value::Slot(k, slot);
        let internal = |r: Result<(), Trap>| matches!(r, Err(Trap::Internal(_)));
        assert!(internal(heap.field(cell, 0).map(drop)), "a read of a hole");
        assert!(internal(heap.store(at(1), Value::Imm(0))), "a filled field");
        assert!(internal(heap.store(at(2), Value::Imm(0))), "past the fields");
        assert_eq!(heap.store(at(0), Value::Imm(3)), Ok(()));
        assert_eq!(heap.field(cell, 0), Ok(Value::Imm(3)));
        assert!(internal(heap.store(at(0), Value::Imm(4))), "a second store");
        assert_eq!(heap.drop(cell), Ok(()));
        assert_eq!(heap.live(), 0);
        assert!(internal(heap.store(at(0), Value::Imm(4))), "a store into a freed object");
    }

    /// An object no one else holds gives up its memory and the fields kept, and drops the
    /// others; a shared one stays, and what is kept of it is counted.
    #[test]
    fn a_take_moves_out_of_an_object_no_one_else_holds() {
        let mut heap = Heap::new(1 << 10);
        let text = |heap: &mut Heap| heap.alloc(Obj::Str(b"s".to_vec())).expect("room");
        let (a, b) = (text(&mut heap), text(&mut heap));
        let pair = Obj::Con { tag: 0, fields: [a, b].into() };
        let pair = heap.alloc(pair).expect("room");
        assert_eq!(heap.dup(pair), Ok(()));
        assert_eq!(heap.take(pair, &[a, Value::Hole]), Ok(Value::Token(0)), "shared");
        assert_eq!(heap.live(), 3);
        assert_eq!(heap.drop(a), Ok(()), "the reference the take gave");
        let token = heap.take(pair, &[a, Value::Hole]).expect("whole");
        assert_eq!(heap.live(), 2, "the memory and `a`");
        let again = Obj::Con { tag: 1, fields: [a, Value::Imm(0)].into() };
        let again = heap.reuse(token, again).expect("its size");
        assert_eq!(heap.live(), 2);
        assert_eq!(heap.take(again, &[Value::Hole]).and_then(|t| heap.free(t)), Ok(()));
        assert_eq!((heap.live(), heap.used), (0, 0));
    }
}
