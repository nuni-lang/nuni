//! The Low interpreter's operations, on Low's values: an `Int`, `Char`, `Bool` or `Order` is
//! an integer, a float is a double, and a string is a heap object.

use std::cmp::Ordering;

use nuni_core::{EQ, FALSE, GT, JUST, LT, Layout, NIL, NOTHING, Prim, PrimType, TRUE, Trap};

use crate::eval::heap::{Heap, Obj, Value, confused};
use crate::ir::Cell;

/// The value of `p` on `args`, one per Low operand. List results start at position zero.
pub(crate) fn call(p: Prim, heap: &mut Heap, args: &[Value]) -> Result<Value, Trap> {
    let int = |k: usize| match args[k] {
        Value::Int(n) => Ok(n),
        v => Err(confused(v, "an integer")),
    };
    let float = |k: usize| match args[k] {
        Value::Float(bits) => Ok(f64::from_bits(bits)),
        v => Err(confused(v, "a float")),
    };
    let real = |x: f64| Ok(Value::Float(x.to_bits()));
    let integral = |f: fn(f64) -> f64| Ok(Value::Int(f(float(0)?) as i64));
    let character = || {
        Ok(u32::try_from(int(0)?)
            .ok()
            .and_then(char::from_u32)
            .unwrap_or(char::REPLACEMENT_CHARACTER))
    };
    let truth = |k: usize| Ok(int(k)? == i64::from(TRUE));
    match p {
        Prim::FloatWord => Ok(Value::Int(float(0)?.to_bits().cast_signed())),
        Prim::WordFloat => Ok(Value::Float(int(0)?.cast_unsigned())),
        // It has one core.
        Prim::ListParts => Ok(Value::Int(0)),
        // No part was made.
        Prim::ListPart => Err(Trap::Internal("a part of a list".into())),
        Prim::ListWithout => heap.without(args[0], args[1], int(2)? as usize),
        Prim::StrHash => Ok(Value::Int(Prim::hash(heap.str(args[0])?))),
        Prim::IntHash | Prim::CharHash => Ok(Value::Int(Prim::hash_int(int(0)?))),
        Prim::FloatHash => Ok(Value::Int(Prim::hash_float(float(0)?))),
        Prim::HashMix => Ok(Value::Int(Prim::hash_mix(int(0)?, int(1)?))),
        Prim::ListSortInt | Prim::ListSortFloat => heap.sort_number(args[0], args[1], int(2)? as usize),
        Prim::ListLength => {
            let (mut block, mut at) = (args[0], int(1)?);
            let mut n = 0;
            while block != Value::Imm(NIL) {
                let list = heap.list(block)?;
                n += list.len() as i64 - at;
                (block, at) = list.next;
            }
            Ok(Value::Int(n))
        }
        Prim::ListGet | Prim::ListSet | Prim::ListHollow | Prim::ListPush | Prim::ListAppend => {
            unreachable!("lowered to list operations")
        }
        Prim::Add => Ok(Value::Int(int(0)?.wrapping_add(int(1)?))),
        Prim::Sub => Ok(Value::Int(int(0)?.wrapping_sub(int(1)?))),
        Prim::Mul => Ok(Value::Int(int(0)?.wrapping_mul(int(1)?))),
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
            Ok(Value::Int(if matches!(p, Prim::ModBy | Prim::ModByLiteral) && r != 0 && (r < 0) != (m < 0) { r + m } else { r }))
        }
        Prim::Negate => Ok(Value::Int(int(0)?.wrapping_neg())),
        Prim::Pow => Ok(Value::Int(pow(int(0)?, int(1)?))),
        Prim::FloatAdd => real(float(0)? + float(1)?),
        Prim::FloatSub => real(float(0)? - float(1)?),
        Prim::FloatMul => real(float(0)? * float(1)?),
        Prim::FloatDiv => real(float(0)? / float(1)?),
        Prim::FloatNegate => real(-float(0)?),
        Prim::Sqrt => real(float(0)?.sqrt()),
        Prim::ToFloat => real(int(0)? as f64),
        Prim::Log => real(float(0)?.ln()),
        Prim::Cos => real(float(0)?.cos()),
        Prim::Sin => real(float(0)?.sin()),
        Prim::Tan => real(float(0)?.tan()),
        Prim::Acos => real(float(0)?.acos()),
        Prim::Asin => real(float(0)?.asin()),
        Prim::Atan => real(float(0)?.atan()),
        Prim::Atan2 => real(float(0)?.atan2(float(1)?)),
        Prim::IsNaN => Ok(bool(float(0)?.is_nan())),
        Prim::IsInfinite => Ok(bool(float(0)?.is_infinite())),
        Prim::FloatPow => {
            let (x, y) = (float(0)?, float(1)?);
            real(if !y.is_finite() && x.abs() == 1.0 { f64::NAN } else { x.powf(y) })
        }
        Prim::Round => integral(|x| if x.fract() == -0.5 { x.ceil() } else { x.round() }),
        Prim::Floor => integral(f64::floor),
        Prim::Ceiling => integral(f64::ceil),
        Prim::Truncate => integral(f64::trunc),
        Prim::Not => Ok(bool(!truth(0)?)),
        Prim::And => Ok(bool(truth(0)? && truth(1)?)),
        Prim::Or => Ok(bool(truth(0)? || truth(1)?)),
        Prim::Xor => Ok(bool(truth(0)? != truth(1)?)),
        Prim::IntEq | Prim::CharEq => Ok(bool(int(0)? == int(1)?)),
        Prim::IntCompare | Prim::CharCompare => Ok(order(int(0)?.cmp(&int(1)?))),
        Prim::FloatEq => Ok(bool(Prim::order_float(float(0)?, float(1)?).is_eq())),
        Prim::FloatCompare => Ok(order(Prim::order_float(float(0)?, float(1)?))),
        Prim::StrEq => Ok(bool(heap.str(args[0])? == heap.str(args[1])?)),
        Prim::StrCompare => Ok(order(heap.str(args[0])?.cmp(heap.str(args[1])?))),
        Prim::FnEq => Err(Trap::FunctionEquality),
        Prim::StrAppend | Prim::StrAppendMany => {
            let mut acc = args[0];
            let mut suffix = heap.str(args[1])?.to_vec();
            if p == Prim::StrAppendMany {
                suffix.extend_from_slice(heap.str(args[2])?);
                let (mut block, mut at) = (args[3], args[4]);
                while block != Value::Imm(NIL) {
                    let piece = heap.item(block, at, 0)?;
                    suffix.extend_from_slice(heap.str(piece)?);
                    let (next, pos) = heap.after(block, at)?;
                    (block, at) = (next, Value::Int(pos));
                }
                heap.drop(args[2])?;
                heap.drop(args[3])?;
            }
            heap.drop(args[1])?;
            // Reuse a unique prefix in a loop without copying it per chunk.
            if suffix.len() >= heap.str(acc)?.len() {
                let joined = [heap.str(acc)?, &suffix].concat();
                heap.drop(acc)?;
                return heap.string(joined);
            }
            for c in std::str::from_utf8(&suffix).expect("UTF-8").chars() {
                acc = heap.push_char(acc, c)?;
            }
            Ok(acc)
        }
        Prim::StrLength => Ok(Value::Int(text(heap, args[0])?.chars().count() as i64)),
        Prim::StrRepeat => heap.string(heap.str(args[1])?.repeat(int(0)?.max(0) as usize)),
        Prim::StrJoin => {
            let (mut pieces, mut block, mut at) = (Vec::new(), args[1], args[2]);
            while block != Value::Imm(NIL) {
                pieces.push(heap.str(heap.item(block, at, 0)?)?);
                let (next, pos) = heap.after(block, at)?;
                (block, at) = (next, Value::Int(pos));
            }
            let bytes = pieces.join(heap.str(args[0])?);
            heap.string(bytes)
        }
        Prim::StrSlice => heap.slice(args[2], Prim::slice(heap.str(args[2])?, int(0)?, int(1)?)),
        Prim::StrSplit => {
            let (sep, s) = (text(heap, args[0])?, text(heap, args[1])?);
            let pieces: Vec<&str> = if sep.is_empty() {
                s.char_indices().map(|(i, c)| &s[i..i + c.len_utf8()]).collect()
            } else {
                s.split(&sep).collect()
            };
            let strings = pieces.into_iter().map(|p| heap.string(p.as_bytes().to_vec()));
            let strings = strings.collect::<Result<_, _>>()?;
            list(p, heap, strings)
        }
        Prim::StrContains => Ok(bool(text(heap, args[1])?.contains(&text(heap, args[0])?))),
        Prim::StrStartsWith => Ok(bool(heap.str(args[1])?.starts_with(heap.str(args[0])?))),
        Prim::StrEndsWith => Ok(bool(heap.str(args[1])?.ends_with(heap.str(args[0])?))),
        Prim::StrTrim | Prim::StrTrimLeft | Prim::StrTrimRight => {
            let s = text(heap, args[0])?;
            let t = match p {
                Prim::StrTrim => s.trim_matches(Prim::space),
                Prim::StrTrimLeft => s.trim_start_matches(Prim::space),
                _ => s.trim_end_matches(Prim::space),
            };
            heap.string(t.as_bytes().to_vec())
        }
        Prim::StrLines => {
            let s = text(heap, args[0])?.replace("\r\n", "\n").replace('\r', "\n");
            let lines = s
                .split('\n')
                .map(|line| heap.string(line.as_bytes().to_vec()))
                .collect::<Result<_, _>>()?;
            list(p, heap, lines)
        }
        Prim::StrIndexes => {
            let (sep, s) = (text(heap, args[0])?, text(heap, args[1])?);
            let mut indexes = Vec::new();
            if !sep.is_empty() {
                let step = sep.chars().count();
                let mut index = 0;
                let mut rest = s.as_str();
                while let Some((prefix, suffix)) = rest.split_once(&sep) {
                    index += prefix.chars().count();
                    indexes.push(Value::Int(index as i64));
                    index += step;
                    rest = suffix;
                }
            }
            list(p, heap, indexes)
        }
        Prim::StrBytes => Ok(Value::Int(heap.str(args[0])?.len() as i64)),
        Prim::StrAt => Ok(Value::Int(Prim::scalar_at(heap.str(args[0])?, int(1)? as usize) as i64)),
        Prim::StrPrevious => {
            Ok(Value::Int(Prim::previous(heap.str(args[0])?, int(1)? as usize) as i64))
        }
        Prim::StrSkipSpaces | Prim::StrWordEnd => {
            Ok(Value::Int(Prim::word_scan(heap.str(args[0])?, int(1)?, p == Prim::StrSkipSpaces)))
        }
        Prim::StrPiece => heap.slice(args[0], Prim::piece(heap.str(args[0])?, int(1)?, int(2)?)),
        Prim::CharWidth => Ok(Value::Int(character()?.len_utf8() as i64)),
        Prim::StrPush => heap.push_char(args[0], char::from_u32(int(1)? as u32).unwrap()),
        Prim::StrUpper => heap.string(text(heap, args[0])?.to_uppercase().into_bytes()),
        Prim::StrLower => heap.string(text(heap, args[0])?.to_lowercase().into_bytes()),
        Prim::FromInt | Prim::DebugInt => heap.string(int(0)?.to_string().into_bytes()),
        Prim::FromFloat | Prim::DebugFloat => {
            heap.string(nuni_core::float::to_text(float(0)?).into_bytes())
        }
        Prim::ParseInt | Prim::ParseFloat => {
            let s = text(heap, args[0])?;
            let parsed = if p == Prim::ParseInt {
                Prim::parse_int(&s).map(Value::Int)
            } else {
                nuni_core::float::from_text(&s).map(|x| Value::Float(x.to_bits()))
            };
            match parsed {
                Some(v) => heap.alloc(Obj::Con { tag: JUST, fields: [v].into() }),
                None => Ok(Value::Imm(NOTHING)),
            }
        }
        Prim::BitAnd => Ok(Value::Int(int(0)? & int(1)?)),
        Prim::BitOr => Ok(Value::Int(int(0)? | int(1)?)),
        Prim::BitXor => Ok(Value::Int(int(0)? ^ int(1)?)),
        Prim::Complement => Ok(Value::Int(!int(0)?)),
        Prim::ShiftLeft => Ok(Value::Int(int(1)? << (int(0)? & 63))),
        Prim::ShiftRight => Ok(Value::Int(int(1)? >> (int(0)? & 63))),
        Prim::ShiftRightLogical => Ok(Value::Int(((int(1)? as u64) >> (int(0)? & 63)) as i64)),
        Prim::CharToCode => Ok(Value::Int(int(0)?)),
        Prim::CharFromCode => Ok(Value::Int(character()? as i64)),
        Prim::CharUpper => Ok(Value::Int(character()?.to_uppercase().next().unwrap() as i64)),
        Prim::CharLower => Ok(Value::Int(character()?.to_lowercase().next().unwrap() as i64)),
        Prim::DebugChar => heap.string(Prim::quoted(&character()?.to_string(), '\'').into_bytes()),
        Prim::DebugString => heap.string(Prim::quoted(&text(heap, args[0])?, '"').into_bytes()),
        Prim::DebugBool => {
            heap.string(if truth(0)? { b"True".to_vec() } else { b"False".to_vec() })
        }
        Prim::DebugOrder => heap.string(
            match int(0)? as u32 {
                LT => b"LT",
                EQ => b"EQ",
                _ => b"GT",
            }
            .to_vec(),
        ),
        Prim::DebugFn => heap.string(b"<function>".to_vec()),
        Prim::DebugLog => {
            eprintln!("{}: {}", text(heap, args[0])?, text(heap, args[1])?);
            Ok(bool(true))
        }
        Prim::ByteAt => {
            let i = usize::try_from(int(1)?).ok();
            let s = heap.str(args[0])?;
            Ok(Value::Int(i.and_then(|i| s.get(i).copied()).map_or(-1, i64::from)))
        }
        Prim::BytesSlice => {
            let s = heap.str(args[0])?;
            let to = int(2)?.clamp(0, s.len() as i64) as usize;
            let from = (int(1)?.max(0) as usize).min(to);
            let piece = s[from..to].to_vec();
            heap.string(piece)
        }
        Prim::BytesFind => {
            let (sub, s, from) = (heap.str(args[0])?, heap.str(args[1])?, int(2)?.max(0) as usize);
            let at = (from..=s.len()).find(|&i| s[i..].starts_with(sub));
            Ok(Value::Int(at.map_or(-1, |i| i as i64)))
        }
        Prim::BytesFindAny => {
            let (any, s, from) = (heap.str(args[0])?, heap.str(args[1])?, int(2)?.max(0) as usize);
            let none = int(3)? != 0;
            let at = (from..s.len()).find(|&i| any.contains(&s[i]) != none);
            Ok(Value::Int(at.map_or(-1, |i| i as i64)))
        }
        Prim::BytesValid => {
            let s = heap.str(args[0])?;
            let n = std::str::from_utf8(s).map_or_else(|e| e.valid_up_to(), |_| s.len());
            Ok(Value::Int(n as i64))
        }
        Prim::BytesMend => {
            let mut s = heap.str(args[0])?.to_vec();
            let mut at = 0;
            while let Err(e) = std::str::from_utf8(&s[at..]) {
                at += e.valid_up_to();
                s.splice(at..=at, *b"\xEF\xBF\xBD");
                at += 3;
            }
            heap.string(s)
        }
        Prim::BytesPush => {
            let mut s = heap.str(args[0])?.to_vec();
            s.push(int(1)? as u8);
            heap.drop(args[0])?;
            heap.string(s)
        }
        Prim::Todo => Err(Trap::Todo(heap.str(args[0])?.to_vec())),
        _ => Err(Trap::Internal(format!("the interpreter has no host for {p:?}"))),
    }
}

/// The text of string `v`: UTF-8, as every string is.
fn text(heap: &Heap, v: Value) -> Result<String, Trap> {
    String::from_utf8(heap.str(v)?.to_vec()).map_err(|_| confused(v, "a UTF-8 string"))
}

/// String primitives produce one block of strings or scalar indexes.
fn list(p: Prim, heap: &mut Heap, words: Vec<Value>) -> Result<Value, Trap> {
    if words.is_empty() {
        return Ok(Value::Imm(NIL));
    }
    let PrimType::List(elem) = p.info().result else { unreachable!() };
    let cell = Cell { width: 1, pointers: u32::from(elem.layout() == Some(Layout::Ptr)) };
    heap.cons(cell, words, Value::Imm(NIL), Value::Int(0))
}

/// `True` or `False`.
fn bool(b: bool) -> Value {
    Value::Int(i64::from(if b { TRUE } else { FALSE }))
}

/// Square modulo 2^64 without narrowing the exponent.
fn pow(b: i64, n: i64) -> i64 {
    if n < 0 {
        return if b == 1 || b == -1 { b.wrapping_pow((n & 1) as u32) } else { 0 };
    }
    let mut result = 1i64;
    for bit in (0..63).rev() {
        result = result.wrapping_mul(result);
        if n & (1 << bit) != 0 {
            result = result.wrapping_mul(b);
        }
    }
    result
}

/// `LT`, `EQ` or `GT`.
fn order(o: Ordering) -> Value {
    Value::Int(i64::from(match o {
        Ordering::Less => LT,
        Ordering::Equal => EQ,
        Ordering::Greater => GT,
    }))
}

#[cfg(test)]
mod tests {
    use nuni_core::PRIMS;

    use super::*;
    use crate::eval::heap::Obj;
    use crate::ir::FuncId;

    #[test]
    fn eval_implements_every_operation() {
        let mut heap = Heap::new(1 << 20);
        let text = heap.string(b"text".to_vec()).unwrap();
        let closure = heap.place(Obj::Closure { func: FuncId(0), captures: [].into() });
        for info in PRIMS {
            let mut args = Vec::new();
            for param in info.params {
                let arg = match param {
                    PrimType::String => text,
                    PrimType::Fn | PrimType::Any => closure,
                    PrimType::Float => Value::Float(1.5f64.to_bits()),
                    PrimType::List(_) | PrimType::Listed => {
                        args.extend([Value::Imm(NIL), Value::Int(0)]);
                        continue;
                    }
                    _ => Value::Int(1),
                };
                args.push(arg);
            }
            assert_eq!(args.len(), info.operands().len());
            if matches!(info.prim, Prim::ListGet | Prim::ListSet | Prim::ListHollow | Prim::ListPush | Prim::ListAppend) {
                assert!(info.helper.is_empty());
                continue;
            }
            // There are no parts to take one of, as ListParts makes none here, and no element to leave out.
            if matches!(info.prim, Prim::ListPart | Prim::ListWithout) {
                continue;
            }
            if info.prim.host() {
                assert!(!info.pure, "{info:?}");
                let got = call(info.prim, &mut heap, &args);
                assert!(matches!(got, Err(Trap::Internal(_))), "the interpreter has no host: {got:?}");
                continue;
            }
            if info.prim.consumes() {
                for &arg in &args {
                    if arg == text {
                        heap.dup(text).unwrap();
                    }
                }
            }
            let got = call(info.prim, &mut heap, &args);
            assert!(!matches!(got, Err(Trap::Internal(_))), "{info:?}: {got:?}");
        }
    }

    #[test]
    fn append_follows_positions_and_consumes_the_block_once() -> Result<(), Trap> {
        let mut heap = Heap::new(4096);
        let input = heap.string(b"skip,e,f".to_vec())?;
        let comma = heap.string(b",".to_vec())?;
        let tail = call(Prim::StrSplit, &mut heap, &[comma, input])?;
        let cell = Cell { width: 1, pointers: 1 };
        assert_eq!(heap.list(tail)?.cell, cell);
        let indexes = call(Prim::StrIndexes, &mut heap, &[comma, input])?;
        assert_eq!(heap.list(indexes)?.cell, Cell { width: 1, pointers: 0 });
        assert_eq!(heap.list(indexes)?.words, [Value::Int(4), Value::Int(6)]);
        heap.drop(indexes)?;
        heap.drop(comma)?;
        heap.drop(input)?;

        let [a, b, c, d, skip] =
            b"abcdx".map(|ch| heap.string(vec![ch]).unwrap());
        let front = heap.cons(cell, vec![skip, d], tail, Value::Int(1))?;
        assert_eq!(call(Prim::ListLength, &mut heap, &[front, Value::Int(1)])?, Value::Int(3));
        heap.dup(front)?;
        let result = call(Prim::StrAppendMany, &mut heap, &[a, b, c, front, Value::Int(1)])?;
        assert_eq!(heap.str(result)?, b"abcdef");
        assert_eq!(heap.item(front, Value::Int(0), 0)?, skip);
        heap.drop(front)?;
        heap.drop(result)?;
        assert_eq!(heap.live(), 0);
        Ok(())
    }

    fn int(p: Prim, a: i64, b: i64) -> Result<Value, Trap> {
        call(p, &mut Heap::new(64), &[Value::Int(a), Value::Int(b)])
    }

    #[test]
    fn integer_operations() {
        let (min, max) = (i64::MIN, i64::MAX);
        for (op, a, b, expected) in [
            (Prim::Add, max, 1, min),
            (Prim::Sub, min, 1, max),
            (Prim::Mul, max, 2, -2),
            (Prim::Div, min, -1, min),
            (Prim::Div, -7, 2, -3),
            (Prim::RemainderBy, -1, min, 0),
            (Prim::RemainderBy, -4, 5, 1),
            (Prim::ModBy, -4, 5, -3),
            (Prim::Pow, 2, 64, 0),
            (Prim::Pow, -1, max, -1),
            (Prim::Pow, 3, -1, 0),
            (Prim::BitAnd, max, 1 << 40, 1 << 40),
            (Prim::BitOr, min, 3, min + 3),
            (Prim::BitXor, min, max, -1),
            (Prim::ShiftLeft, 32, -1, -(1 << 32)),
            (Prim::ShiftLeft, -1, 1, min),
            (Prim::ShiftRight, 33, 0xffffffff, 0),
            (Prim::ShiftRight, 63, min, -1),
            (Prim::ShiftRightLogical, 32, -1, 0xffffffff),
            (Prim::ShiftRightLogical, 65, min, 1 << 62),
        ] {
            assert_eq!(int(op, a, b), Ok(Value::Int(expected)), "{op:?}");
        }
        for (op, a, b) in [(Prim::Div, 3, 0), (Prim::ModBy, 0, 7), (Prim::RemainderBy, 0, min)] {
            assert_eq!(int(op, a, b), Err(Trap::DivisionByZero), "{op:?}");
        }
    }

    #[test]
    fn float_operations() {
        let real = |x: f64| Value::Float(x.to_bits());
        let mut heap = Heap::new(1024);
        for (x, n) in [
            (-1.5, -1),
            (0.5, 1),
            (f64::NAN, 0),
            (f64::NEG_INFINITY, i64::MIN),
            (f64::INFINITY, i64::MAX),
        ] {
            assert_eq!(call(Prim::Round, &mut heap, &[real(x)]), Ok(Value::Int(n)));
        }
        assert_eq!(call(Prim::FloatEq, &mut heap, &[real(f64::NAN); 2]), Ok(bool(true)));
        assert_eq!(call(Prim::FloatPow, &mut heap, &[real(2.0), real(-1.0)]), Ok(real(0.5)));
    }
}
