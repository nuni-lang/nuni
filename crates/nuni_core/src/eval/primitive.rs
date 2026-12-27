//! Core primitives resolve on values before specialization. The monomorphic
//! interpreter also knows the exact operation, e.g. the type of a debug value.

use std::cmp::Ordering;

use crate::class::Base;
use crate::types::UnionId;
use crate::eval::heap::{Heap, Value};
use crate::lower::{CONS, EQ, FALSE, GT, JUST, LT, NIL, NOTHING, TRUE};
use crate::prim::{PRIMS, Prim};
use crate::trap::Trap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Primitive {
    Op(Prim),
    NotEqual,
    Lt,
    Le,
    Gt,
    Ge,
    Cons,
    Debug,
}

impl Primitive {
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "Basics.neq" => Self::NotEqual,
            "Basics.lt" => Self::Lt,
            "Basics.le" => Self::Le,
            "Basics.gt" => Self::Gt,
            "Basics.ge" => Self::Ge,
            "List.cons" => Self::Cons,
            "Debug.toString" => Self::Debug,
            // Overloads have the same arity. call chooses on the actual values.
            _ => Self::Op(PRIMS.iter().find(|p| !p.name.is_empty() && p.name == name)?.prim),
        })
    }

    pub(crate) fn of(p: Prim) -> Self {
        Self::Op(p)
    }

    /// The comparison `self`, one of values, is made of.
    pub(crate) fn base(self) -> Base {
        match self {
            Self::Lt | Self::Le | Self::Gt | Self::Ge => Base::Order,
            Self::Op(p) if p.info().name == Base::Order.primitive() => Base::Order,
            _ => Base::Equal,
        }
    }

    pub(crate) fn arity(self) -> u32 {
        match self {
            Self::Op(p) => p.info().params.len() as u32,
            Self::Debug => 1,
            _ => 2,
        }
    }

    pub(crate) fn call(self, heap: &mut Heap, args: &[Value]) -> Result<Value, Trap> {
        let confused = |v: Value| Trap::Internal(format!("eval's {self:?} has no case for {v:?}"));
        let int = |k: usize| match args[k] {
            Value::Int(n) => Ok(n),
            v => Err(confused(v)),
        };
        let float = |k: usize| args[k].float().ok_or_else(|| confused(args[k]));
        let character = || match args[0] {
            Value::Char(c) => char::from_u32(c).ok_or_else(|| confused(args[0])),
            v => Err(confused(v)),
        };
        let ints = args.iter().all(|v| matches!(v, Value::Int(_)));
        let known = heap.core.known;
        let bool = |b| Value::Imm(known.bool.expect("Bool"), if b { TRUE } else { FALSE });
        let truth = |k: usize| args[k] == bool(true);
        let order = || heap.compare(args[0], args[1]);
        let reversed = || heap.compare(args[1], args[0]);
        let number = |i: fn(i64, i64) -> i64, f: fn(f64, f64) -> f64| {
            if ints {
                Ok(Value::Int(i(int(0)?, int(1)?)))
            } else {
                Ok(real(f(float(0)?, float(1)?)))
            }
        };
        let p = match self {
            Self::Op(p) => p,
            Self::Cons => return heap.con(UnionId::LIST, CONS, args),
            Self::NotEqual => return Ok(bool(!heap.equal(args[0], args[1])?)),
            Self::Lt => return Ok(bool(order().is_lt())),
            Self::Le => return Ok(bool(order().is_le())),
            Self::Gt => return Ok(bool(reversed().is_lt())),
            Self::Ge => return Ok(bool(reversed().is_le())),
            Self::Debug => return heap.string(heap.debug(args[0]).as_bytes()),
        };
        match p {
            Prim::ListLength => Ok(Value::Int(heap.list_index(args[0])?.len() as i64)),
            Prim::ListGet => {
                let cell = heap.list_index(args[0])?[int(1)? as usize];
                Ok(heap.field(Value::Obj(cell), 0))
            }
            Prim::ListSet | Prim::ListHollow => {
                // Core still has cells. Copy just the prefix and share the tail.
                let mut xs = args[0];
                let mut prefix = Vec::new();
                for _ in 0..int(1)? {
                    prefix.push(heap.field(xs, 0));
                    xs = heap.field(xs, 1);
                }
                prefix.push(args.get(2).copied().unwrap_or(Value::Int(0)));
                heap.list_onto(prefix, heap.field(xs, 1))
            }
            Prim::ListWithout => {
                let mut items = heap.items(args[0]);
                items.remove(int(1)? as usize);
                heap.list_onto(items, Value::Imm(UnionId::LIST, NIL))
            }
            Prim::ListSortInt | Prim::ListSortFloat => {
                let rank = int(2)?;
                let field = heap.core.field_ranks.iter()
                    .find_map(|(&name, &r)| (i64::from(r) == rank).then_some(name));
                let mut items = heap.items(args[0]);
                let key = |item| field.map_or(item, |name| heap.access(item, name));
                items.sort_by(|&a, &b| match (key(a), key(b)) {
                    (Value::Int(a), Value::Int(b)) => a.cmp(&b),
                    (a, b) => Prim::order_float(a.float().expect("a number"), b.float().expect("a number")),
                });
                heap.list_onto(items, Value::Imm(UnionId::LIST, NIL))
            }
            // It has one core.
            Prim::ListParts => Ok(Value::Int(0)),
            Prim::ListPart => unreachable!("no part was made"),
            Prim::ListAppend => {
                let items = heap.items(args[0]);
                heap.list_onto(items, args[1])
            }
            Prim::ListPush => {
                let mut items = heap.items(args[0]);
                items.push(args[1]);
                heap.list_onto(items, Value::Imm(UnionId::LIST, NIL))
            }
            Prim::Add | Prim::FloatAdd => number(i64::wrapping_add, |x, y| x + y),
            Prim::Sub | Prim::FloatSub => number(i64::wrapping_sub, |x, y| x - y),
            Prim::Mul | Prim::FloatMul => number(i64::wrapping_mul, |x, y| x * y),
            Prim::FloatDiv => Ok(real(float(0)? / float(1)?)),
            Prim::Pow | Prim::FloatPow => {
                number(
                    pow,
                    |a, b| {
                        if a.abs() == 1.0 && !b.is_finite() { f64::NAN } else { a.powf(b) }
                    },
                )
            }
            Prim::Div | Prim::DivLiteral => {
                let (a, b) = (int(0)?, int(1)?);
                if b == 0 { Err(Trap::DivisionByZero) } else { Ok(Value::Int(a.wrapping_div(b))) }
            }
            Prim::ModBy | Prim::RemainderBy | Prim::ModByLiteral | Prim::RemainderByLiteral => {
                let (m, x) = (int(0)?, int(1)?);
                if m == 0 {
                    return Err(Trap::DivisionByZero);
                }
                let r = x.wrapping_rem(m);
                Ok(Value::Int(if matches!(p, Prim::ModBy | Prim::ModByLiteral) && r != 0 && (r < 0) != (m < 0) {
                    r + m
                } else {
                    r
                }))
            }
            Prim::Negate if ints => Ok(Value::Int(int(0)?.wrapping_neg())),
            Prim::Negate | Prim::FloatNegate => Ok(real(-float(0)?)),
            Prim::Sqrt => Ok(real(float(0)?.sqrt())),
            Prim::Log => Ok(real(float(0)?.ln())),
            Prim::Sin => Ok(real(float(0)?.sin())),
            Prim::Cos => Ok(real(float(0)?.cos())),
            Prim::Tan => Ok(real(float(0)?.tan())),
            Prim::Asin => Ok(real(float(0)?.asin())),
            Prim::Acos => Ok(real(float(0)?.acos())),
            Prim::Atan => Ok(real(float(0)?.atan())),
            Prim::Atan2 => Ok(real(float(0)?.atan2(float(1)?))),
            Prim::IsNaN => Ok(bool(float(0)?.is_nan())),
            Prim::IsInfinite => Ok(bool(float(0)?.is_infinite())),
            Prim::ToFloat => Ok(real(int(0)? as f64)),
            Prim::Round => {
                let x = float(0)?;
                Ok(Value::Int(if x.fract() == -0.5 { x.ceil() } else { x.round() } as i64))
            }
            Prim::Floor => Ok(Value::Int(float(0)?.floor() as i64)),
            Prim::Ceiling => Ok(Value::Int(float(0)?.ceil() as i64)),
            Prim::Truncate => Ok(Value::Int(float(0)? as i64)),
            Prim::Not => Ok(bool(!truth(0))),
            Prim::And => Ok(bool(truth(0) && truth(1))),
            Prim::Or => Ok(bool(truth(0) || truth(1))),
            Prim::Xor => Ok(bool(truth(0) != truth(1))),
            Prim::IntEq | Prim::FloatEq | Prim::StrEq | Prim::CharEq => {
                Ok(bool(heap.equal(args[0], args[1])?))
            }
            Prim::IntCompare | Prim::FloatCompare | Prim::StrCompare | Prim::CharCompare => {
                Ok(Value::Imm(
                    known.order.expect("Order"),
                    match order() {
                        Ordering::Less => LT,
                        Ordering::Equal => EQ,
                        Ordering::Greater => GT,
                    },
                ))
            }
            Prim::StrAppend => heap.append(args[0], args[1]),
            Prim::FromInt | Prim::DebugInt => heap.string(int(0)?.to_string().as_bytes()),
            Prim::FromFloat | Prim::DebugFloat => {
                heap.string(crate::float::to_text(float(0)?).as_bytes())
            }
            Prim::ParseInt | Prim::ParseFloat => {
                let s = text(heap, args[0])?;
                let value = if p == Prim::ParseInt {
                    Prim::parse_int(&s).map(Value::Int)
                } else {
                    crate::float::from_text(&s).map(real)
                };
                match value {
                    Some(v) => heap.con(known.maybe.expect("Maybe"), JUST, &[v]),
                    None => Ok(Value::Imm(known.maybe.expect("Maybe"), NOTHING)),
                }
            }
            Prim::StrLength => Ok(Value::Int(text(heap, args[0])?.chars().count() as i64)),
            Prim::StrAppendMany => {
                let rest = args[1..3].iter().copied().chain(heap.items(args[3]));
                let suffix: Vec<u8> = rest.flat_map(|s| heap.str(s)).copied().collect();
                heap.push_bytes(args[0], &suffix)
            }
            Prim::StrRepeat => {
                let bytes = heap.str(args[1]).repeat(int(0)?.max(0) as usize);
                heap.string(&bytes)
            }
            Prim::StrJoin => {
                let pieces: Vec<&[u8]> = heap.items(args[1]).into_iter().map(|s| heap.str(s)).collect();
                let bytes = pieces.join(heap.str(args[0]));
                heap.string(&bytes)
            }
            Prim::StrSlice => heap.slice(args[2], Prim::slice(heap.str(args[2]), int(0)?, int(1)?)),
            Prim::StrSplit => {
                let (sep, s) = (text(heap, args[0])?, text(heap, args[1])?);
                let pieces: Vec<String> = if sep.is_empty() {
                    s.chars().map(String::from).collect()
                } else {
                    s.split(sep.as_str()).map(String::from).collect()
                };
                let strings =
                    pieces.iter().map(|p| heap.string(p.as_bytes())).collect::<Result<_, _>>()?;
                heap.list_onto(strings, Value::Imm(UnionId::LIST, NIL))
            }
            Prim::StrContains => Ok(bool(text(heap, args[1])?.contains(&text(heap, args[0])?))),
            Prim::StrStartsWith => {
                Ok(bool(text(heap, args[1])?.starts_with(&text(heap, args[0])?)))
            }
            Prim::StrEndsWith => Ok(bool(text(heap, args[1])?.ends_with(&text(heap, args[0])?))),
            Prim::StrTrim => heap.string(text(heap, args[0])?.trim_matches(Prim::space).as_bytes()),
            Prim::StrTrimLeft => {
                heap.string(text(heap, args[0])?.trim_start_matches(Prim::space).as_bytes())
            }
            Prim::StrTrimRight => {
                heap.string(text(heap, args[0])?.trim_end_matches(Prim::space).as_bytes())
            }
            Prim::StrIndexes => {
                let (sep, s) = (text(heap, args[0])?, text(heap, args[1])?);
                let mut indexes = Vec::new();
                if !sep.is_empty() {
                    let (mut offset, mut index) = (0, 0);
                    for (i, _) in s.match_indices(&sep) {
                        index += s[offset..i].chars().count();
                        indexes.push(Value::Int(index as i64));
                        offset = i;
                    }
                }
                heap.list_onto(indexes, Value::Imm(UnionId::LIST, NIL))
            }
            Prim::StrLines => {
                let s = text(heap, args[0])?;
                let mut pieces = Vec::new();
                for line in s.lines() {
                    pieces.push(heap.string(line.as_bytes())?);
                }
                heap.list_onto(pieces, Value::Imm(UnionId::LIST, NIL))
            }
            Prim::StrUpper => heap.string(text(heap, args[0])?.to_uppercase().as_bytes()),
            Prim::StrLower => heap.string(text(heap, args[0])?.to_lowercase().as_bytes()),
            Prim::StrHash => Ok(Value::Int(Prim::hash(heap.str(args[0])))),
            Prim::IntHash | Prim::CharHash => Ok(Value::Int(Prim::hash_int(match args[0] {
                Value::Char(c) => i64::from(c),
                _ => int(0)?,
            }))),
            Prim::FloatHash => Ok(Value::Int(Prim::hash_float(float(0)?))),
            Prim::HashMix => Ok(Value::Int(Prim::hash_mix(int(0)?, int(1)?))),
            Prim::StrBytes => Ok(Value::Int(heap.str(args[0]).len() as i64)),
            Prim::StrAt => {
                Ok(Value::Char(Prim::scalar_at(heap.str(args[0]), int(1)? as usize) as u32))
            }
            Prim::StrPrevious => {
                Ok(Value::Int(Prim::previous(heap.str(args[0]), int(1)? as usize) as i64))
            }
            Prim::StrSkipSpaces | Prim::StrWordEnd => Ok(Value::Int(Prim::word_scan(
                heap.str(args[0]),
                int(1)?,
                p == Prim::StrSkipSpaces,
            ))),
            Prim::StrPiece => heap.slice(args[0], Prim::piece(heap.str(args[0]), int(1)?, int(2)?)),
            Prim::CharWidth => Ok(Value::Int(character()?.len_utf8() as i64)),
            Prim::StrPush => {
                let Value::Char(c) = args[1] else { return Err(confused(args[1])) };
                heap.push_bytes(
                    args[0],
                    char::from_u32(c).unwrap().encode_utf8(&mut [0; 4]).as_bytes(),
                )
            }
            Prim::CharToCode => Ok(Value::Int(character()? as i64)),
            Prim::CharFromCode => Ok(Value::Char(
                u32::try_from(int(0)?)
                    .ok()
                    .and_then(char::from_u32)
                    .unwrap_or(char::REPLACEMENT_CHARACTER) as u32,
            )),
            Prim::CharUpper => Ok(Value::Char(character()?.to_uppercase().next().unwrap() as u32)),
            Prim::CharLower => Ok(Value::Char(character()?.to_lowercase().next().unwrap() as u32)),
            Prim::BitAnd => Ok(Value::Int(int(0)? & int(1)?)),
            Prim::BitOr => Ok(Value::Int(int(0)? | int(1)?)),
            Prim::BitXor => Ok(Value::Int(int(0)? ^ int(1)?)),
            Prim::Complement => Ok(Value::Int(!int(0)?)),
            Prim::ShiftLeft => Ok(Value::Int(int(1)?.wrapping_shl(int(0)? as u32))),
            Prim::ShiftRight => Ok(Value::Int(int(1)?.wrapping_shr(int(0)? as u32))),
            Prim::ShiftRightLogical => {
                Ok(Value::Int((int(1)? as u64).wrapping_shr(int(0)? as u32) as i64))
            }
            Prim::DebugChar => {
                heap.string(Prim::quoted(&character()?.to_string(), '\'').as_bytes())
            }
            Prim::DebugString => heap.string(Prim::quoted(&text(heap, args[0])?, '"').as_bytes()),
            Prim::DebugBool => heap.string(if truth(0) { b"True" } else { b"False" }),
            Prim::DebugOrder => heap.string(match args[0] {
                Value::Imm(_, LT) => b"LT",
                Value::Imm(_, EQ) => b"EQ",
                _ => b"GT",
            }),
            Prim::DebugFn => heap.string(b"<function>"),
            Prim::DebugLog => {
                eprintln!("{}: {}", text(heap, args[0])?, text(heap, args[1])?);
                Ok(bool(true))
            }
            Prim::ByteAt => {
                let i = usize::try_from(int(1)?).ok();
                Ok(Value::Int(i.and_then(|i| heap.str(args[0]).get(i).copied()).map_or(-1, i64::from)))
            }
            Prim::BytesSlice => {
                let s = heap.str(args[0]);
                let to = int(2)?.clamp(0, s.len() as i64) as usize;
                let from = (int(1)?.max(0) as usize).min(to);
                let piece = s[from..to].to_vec();
                heap.string(&piece)
            }
            Prim::BytesFind => {
                let (sub, s, from) = (heap.str(args[0]), heap.str(args[1]), int(2)?.max(0) as usize);
                let at = (from..=s.len()).find(|&i| s[i..].starts_with(sub));
                Ok(Value::Int(at.map_or(-1, |i| i as i64)))
            }
            Prim::BytesFindAny => {
                let (any, s, from) = (heap.str(args[0]), heap.str(args[1]), int(2)?.max(0) as usize);
                let none = int(3)? != 0;
                let at = (from..s.len()).find(|&i| any.contains(&s[i]) != none);
                Ok(Value::Int(at.map_or(-1, |i| i as i64)))
            }
            Prim::BytesValid => {
                let s = heap.str(args[0]);
                let n = std::str::from_utf8(s).map_or_else(|e| e.valid_up_to(), |_| s.len());
                Ok(Value::Int(n as i64))
            }
            Prim::BytesMend => {
                let mut s = heap.str(args[0]).to_vec();
                let mut at = 0;
                while let Err(e) = std::str::from_utf8(&s[at..]) {
                    at += e.valid_up_to();
                    s.splice(at..=at, *b"\xEF\xBF\xBD");
                    at += 3;
                }
                heap.string(&s)
            }
            Prim::BytesPush => heap.push_bytes(args[0], &[int(1)? as u8]),
            Prim::Todo => Err(Trap::Todo(heap.str(args[0]).to_vec())),
            Prim::ListOutside => Err(Trap::outside(int(0)?, int(1)?)),
            _ => Err(Trap::Internal(format!("the interpreter has no host for {p:?}"))),
        }
    }
}

/// The text of string `v`: UTF-8, as every string is.
fn text(heap: &Heap, v: Value) -> Result<String, Trap> {
    String::from_utf8(heap.str(v).to_vec())
        .map_err(|_| Trap::Internal("eval met a string that is not UTF-8".to_owned()))
}

/// A `Float`.
fn real(x: f64) -> Value {
    Value::Float(x.to_bits())
}

// Exponentiation by squaring avoids narrowing the exponent to u32.
fn pow(mut b: i64, mut n: i64) -> i64 {
    if n < 0 {
        return match b {
            1 => 1,
            -1 if n & 1 == 0 => 1,
            -1 => -1,
            _ => 0,
        };
    }
    let mut acc = 1i64;
    while n > 0 {
        if n & 1 == 1 {
            acc = acc.wrapping_mul(b);
        }
        b = b.wrapping_mul(b);
        n >>= 1;
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_primitive_has_a_matching_source_arity() {
        for info in PRIMS {
            if info.name.is_empty() {
                assert!(Primitive::named(info.name).is_none());
                continue;
            }
            let p = Primitive::named(info.name).unwrap();
            assert_eq!(p.arity() as usize, info.params.len(), "{info:?}");
        }
    }

    #[test]
    fn arithmetic_and_bits() {
        let mut core = crate::Core::default();
        core.known.bool = Some(UnionId(2));
        let mut heap = Heap::new(&core, 1024);
        let mut op =
            |p: Prim, a, b| Primitive::of(p).call(&mut heap, &[Value::Int(a), Value::Int(b)]);
        for (p, a, b, want) in [
            (Prim::Add, i64::MAX, 1, i64::MIN),
            (Prim::Sub, i64::MIN, 1, i64::MAX),
            (Prim::Mul, i64::MAX, 2, -2),
            (Prim::Div, i64::MIN, -1, i64::MIN),
            (Prim::Div, -7, 2, -3),
            (Prim::RemainderBy, 3, -7, -1),
            (Prim::ModBy, 3, -7, 2),
            (Prim::Pow, -1, i64::MIN, 1),
            (Prim::Pow, 2, 63, i64::MIN),
            (Prim::BitAnd, -1, 1 << 48, 1 << 48),
            (Prim::BitOr, 1 << 32, 1, (1 << 32) + 1),
            (Prim::BitXor, i64::MIN, -1, i64::MAX),
            (Prim::ShiftLeft, -1, 1, i64::MIN),
            (Prim::ShiftLeft, 64, 5, 5),
            (Prim::ShiftRight, 33, i64::MIN, -(1 << 30)),
            (Prim::ShiftRightLogical, 0, -1, -1),
            (Prim::ShiftRightLogical, 1, -1, i64::MAX),
        ] {
            assert_eq!(op(p, a, b), Ok(Value::Int(want)), "{p:?}");
        }
        for (p, a, b) in [(Prim::Div, 7, 0), (Prim::ModBy, 0, i64::MIN), (Prim::RemainderBy, 0, 1)] {
            assert_eq!(op(p, a, b), Err(Trap::DivisionByZero), "{p:?}");
        }
    }

    #[test]
    fn float_operations() {
        let mut core = crate::Core::default();
        core.known.bool = Some(UnionId(2));
        let mut heap = Heap::new(&core, 1024);
        let mut call = |p, args: &[Value]| Primitive::of(p).call(&mut heap, args);
        for (x, n) in [
            (-2.5, -2),
            (0.5, 1),
            (f64::NAN, 0),
            (f64::INFINITY, i64::MAX),
            (f64::NEG_INFINITY, i64::MIN),
        ] {
            assert_eq!(call(Prim::Round, &[real(x)]), Ok(Value::Int(n)));
        }
        assert_eq!(call(Prim::FloatEq, &[real(f64::NAN); 2]), Ok(Value::Imm(UnionId(2), TRUE)));
        assert_eq!(call(Prim::Add, &[Value::Int(1), real(0.5)]), Ok(real(1.5)));
        assert_eq!(call(Prim::FloatPow, &[real(4.), real(0.5)]), Ok(real(2.)));
    }
}
