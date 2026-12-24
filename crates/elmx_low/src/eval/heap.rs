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

use elmx_core::Trap;

use crate::ir::FuncId;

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
    /// Flat buffer, owning one reference to each element.
    Array(Vec<Value>),
    /// A string's bytes.
    Str(Vec<u8>),
    /// An immutable byte range of a flat string.
    Slice { root: Value, start: usize, len: usize },
    /// A closure of a function, holding its captures.
    Closure { func: FuncId, captures: Box<[Value]> },
    /// A function applied to fewer arguments than it takes.
    Pap { func: Value, args: Box<[Value]> },
}

/// The bytes of a header or a field.
const WORD: usize = 8;

impl Obj {
    /// The bytes the runtime allocates for it.
    fn size(&self) -> usize {
        let words = match self {
            Obj::Con { fields, .. } => fields.len(),
            Obj::Array(items) => 2 + items.capacity(),
            Obj::Str(bytes) => 1 + bytes.capacity().div_ceil(WORD),
            Obj::Slice { .. } => 3,
            Obj::Closure { captures, .. } => 1 + captures.len(),
            Obj::Pap { args, .. } => args.len() + 2,
        };
        WORD * (1 + words)
    }

    /// The values it holds, each one of its references.
    fn held(&self) -> impl Iterator<Item = Value> + '_ {
        let (first, rest) = match self {
            Obj::Con { fields, .. } => (None, &fields[..]),
            Obj::Array(items) => (None, &items[..]),
            Obj::Slice { root, .. } => (Some(*root), &[][..]),
            Obj::Str(_) => (None, &[][..]),
            Obj::Closure { captures, .. } => (None, &captures[..]),
            Obj::Pap { func, args } => (Some(*func), &args[..]),
        };
        first.into_iter().chain(rest.iter().copied())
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

    pub(crate) fn array(&self, a: Value) -> Result<&[Value], Trap> {
        match self.obj(a)? {
            Obj::Array(items) => Ok(items),
            _ => Err(confused(a, "an array")),
        }
    }

    pub(crate) fn array_new(&mut self, capacity: usize) -> Result<Value, Trap> {
        if capacity > (self.reserve - self.used) / WORD {
            return Err(Trap::OutOfMemory);
        }
        self.alloc(Obj::Array(Vec::with_capacity(capacity)))
    }

    /// Consume both references. Shared arrays retain the old elements, so
    /// give the new array references of its own before replacing a slot.
    pub(crate) fn array_write(
        &mut self,
        a: Value,
        at: Option<usize>,
        value: Value,
    ) -> Result<Value, Trap> {
        let slot = self.slot(a, "array write")?.ok_or_else(|| confused(a, "an array"))?;
        let unique = slot.count == 1;
        let Some(Obj::Array(items)) = &slot.obj else { return Err(confused(a, "an array")) };
        let cap = items.capacity();
        let growth =
            if at.is_none() && cap == items.len() { if cap == 0 { 4 } else { cap } } else { 0 };
        let result = if unique {
            if growth > (self.reserve - self.used) / WORD {
                return Err(Trap::OutOfMemory);
            }
            self.used += growth * WORD;
            a
        } else {
            let copy = self.array_new(cap + growth)?;
            for i in 0..self.array(a)?.len() {
                let item = self.array(a)?[i];
                self.dup(item)?;
                self.array_mut(copy)?.push(item);
            }
            self.drop(a)?;
            copy
        };
        let items = self.array_mut(result)?;
        if let Some(i) = at {
            let old = std::mem::replace(&mut items[i], value);
            self.drop(old)?;
        } else {
            if unique && growth > 0 {
                items.reserve_exact(growth);
            }
            items.push(value);
        }
        Ok(result)
    }

    fn array_mut(&mut self, a: Value) -> Result<&mut Vec<Value>, Trap> {
        match self.slot(a, "array write")?.and_then(|s| s.obj.as_mut()) {
            Some(Obj::Array(items)) => Ok(items),
            _ => Err(confused(a, "an array")),
        }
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
/// of elmx's, never the program's meaning.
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
