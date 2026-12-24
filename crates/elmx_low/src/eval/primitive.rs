//! The Low interpreter's operations, on Low's values: an `Int`, `Char`, `Bool` or `Order` is
//! an integer, a float is a double, and a string is a heap object.

use std::cmp::Ordering;

use elmx_core::{CONS, EQ, FALSE, GT, JUST, LT, Layout, NIL, NOTHING, Prim, PrimType, TRUE, Trap};

use crate::eval::heap::{Heap, Obj, Value, confused};

/// The value of `p` on `args`, one per parameter.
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
        Prim::ArrayNew => heap.array_new(int(0)?.max(0) as usize),
        Prim::ArrayLength => Ok(Value::Int(heap.array(args[0])?.len() as i64)),
        Prim::ArrayGet => {
            let item = heap.array(args[0])?[int(1)? as usize];
            heap.dup(item)?;
            Ok(item)
        }
        Prim::ArraySet => heap.array_write(args[0], Some(int(1)? as usize), args[2]),
        Prim::ArrayPush => heap.array_write(args[0], None, args[1]),
        Prim::Add => Ok(Value::Int(int(0)?.wrapping_add(int(1)?))),
        Prim::Sub => Ok(Value::Int(int(0)?.wrapping_sub(int(1)?))),
        Prim::Mul => Ok(Value::Int(int(0)?.wrapping_mul(int(1)?))),
        Prim::Div => {
            let (a, b) = (int(0)?, int(1)?);
            Ok(Value::Int(if b == 0 { 0 } else { a.wrapping_div(b) }))
        }
        Prim::ModBy | Prim::RemainderBy => {
            let (m, x) = (int(0)?, int(1)?);
            let r = if m == 0 { 0 } else { x.wrapping_rem(m) };
            Ok(Value::Int(if p == Prim::ModBy && r != 0 && (r < 0) != (m < 0) { r + m } else { r }))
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
        Prim::FloatEq => Ok(bool(float(0)? == float(1)?)),
        Prim::FloatCompare => {
            Ok(order(float(0)?.partial_cmp(&float(1)?).unwrap_or(Ordering::Greater)))
        }
        Prim::StrEq => Ok(bool(heap.str(args[0])? == heap.str(args[1])?)),
        Prim::StrCompare => Ok(order(heap.str(args[0])?.cmp(heap.str(args[1])?))),
        Prim::FnEq => Err(Trap::FunctionEquality),
        Prim::StrAppend | Prim::StrAppendMany => {
            let mut acc = args[0];
            let mut suffix = heap.str(args[1])?.to_vec();
            if p == Prim::StrAppendMany {
                suffix.extend_from_slice(heap.str(args[2])?);
                for s in items(p, heap, args[3])? {
                    suffix.extend_from_slice(heap.str(s)?);
                }
            }
            for &s in &args[1..] {
                heap.drop(s)?;
            }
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
        Prim::StrWords | Prim::StrLines => {
            let mut s = text(heap, args[0])?;
            let pieces: Vec<&str> = if p == Prim::StrLines {
                s = s.replace("\r\n", "\n").replace('\r', "\n");
                s.split('\n').collect()
            } else if s.chars().all(Prim::space) {
                vec![""]
            } else {
                s.split(Prim::space).filter(|word| !word.is_empty()).collect()
            };
            let words = pieces
                .into_iter()
                .map(|word| heap.string(word.as_bytes().to_vec()))
                .collect::<Result<_, _>>()?;
            list(p, heap, words)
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
        Prim::CharWidth => Ok(Value::Int(character()?.len_utf8() as i64)),
        Prim::StrPush => heap.push_char(args[0], char::from_u32(int(1)? as u32).unwrap()),
        Prim::StrUpper => heap.string(text(heap, args[0])?.to_uppercase().into_bytes()),
        Prim::StrLower => heap.string(text(heap, args[0])?.to_lowercase().into_bytes()),
        Prim::FromInt | Prim::DebugInt => heap.string(int(0)?.to_string().into_bytes()),
        Prim::FromFloat | Prim::DebugFloat => {
            heap.string(elmx_core::float::to_text(float(0)?).into_bytes())
        }
        Prim::ParseInt | Prim::ParseFloat => {
            let s = text(heap, args[0])?;
            let parsed = if p == Prim::ParseInt {
                Prim::parse_int(&s).map(Value::Int)
            } else {
                elmx_core::float::from_text(&s).map(|x| Value::Float(x.to_bits()))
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
        Prim::Todo => Err(Trap::Todo(heap.str(args[0])?.to_vec())),
    }
}

/// The text of string `v`: UTF-8, as every string is.
fn text(heap: &Heap, v: Value) -> Result<String, Trap> {
    String::from_utf8(heap.str(v)?.to_vec()).map_err(|_| confused(v, "a UTF-8 string"))
}

/// The slots of a cons cell of a list of `p`'s, head and tail: an object holds its
/// pointer-like fields first, so a `String` head comes before the tail and a `Char` after.
fn cons_slots(p: Prim) -> (usize, usize) {
    let info = p.info();
    let elem = info.params.iter().chain([&info.result]).find_map(|t| match t {
        PrimType::List(elem) => Some(elem),
        _ => None,
    });
    match elem.and_then(|e| e.layout()) {
        Some(Layout::Ptr) => (0, 1),
        _ => (1, 0),
    }
}

/// The list of `items`, laid out for `p`'s lists.
fn list(p: Prim, heap: &mut Heap, items: Vec<Value>) -> Result<Value, Trap> {
    let (head, tail) = cons_slots(p);
    items.into_iter().rev().try_fold(Value::Imm(NIL), |rest, item| {
        let mut fields = [Value::Imm(NIL); 2];
        (fields[head], fields[tail]) = (item, rest);
        heap.alloc(Obj::Con { tag: CONS, fields: fields.into() })
    })
}

/// The items of `list`, laid out for `p`'s lists.
fn items(p: Prim, heap: &Heap, list: Value) -> Result<Vec<Value>, Trap> {
    let (head, tail) = cons_slots(p);
    let mut out = Vec::new();
    let mut cell = list;
    while heap.tag(cell)? == CONS {
        out.push(heap.field(cell, head as u32)?);
        cell = heap.field(cell, tail as u32)?;
    }
    Ok(out)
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
    use elmx_core::PRIMS;

    use super::*;
    use crate::eval::heap::Obj;
    use crate::ir::FuncId;

    #[test]
    fn eval_implements_every_operation() {
        let mut heap = Heap::new(1 << 20);
        let text = heap.string(b"text".to_vec()).unwrap();
        let closure = heap.place(Obj::Closure { func: FuncId(0), captures: [].into() });
        for info in PRIMS {
            let args: Vec<Value> = (info.params.iter())
                .map(|p| match p {
                    PrimType::Array => heap.alloc(Obj::Array(vec![closure; 2])).unwrap(),
                    PrimType::String => text,
                    PrimType::Fn | PrimType::Any => closure,
                    PrimType::Float => Value::Float(1.5f64.to_bits()),
                    PrimType::List(_) => Value::Imm(NIL),
                    _ => Value::Int(1),
                })
                .collect();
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

    fn int(p: Prim, a: i64, b: i64) -> Result<Value, Trap> {
        call(p, &mut Heap::new(64), &[Value::Int(a), Value::Int(b)])
    }

    #[test]
    fn elm_integer_operations() {
        let (min, max) = (i64::MIN, i64::MAX);
        for (op, a, b, expected) in [
            (Prim::Add, max, 1, min),
            (Prim::Sub, min, 1, max),
            (Prim::Mul, max, 2, -2),
            (Prim::Div, min, -1, min),
            (Prim::Div, -7, 2, -3),
            (Prim::Div, 3, 0, 0),
            (Prim::RemainderBy, -1, min, 0),
            (Prim::RemainderBy, -4, 5, 1),
            (Prim::ModBy, -4, 5, -3),
            (Prim::Pow, 2, 64, 0),
            (Prim::Pow, -1, max, -1),
            (Prim::Pow, 3, -1, 0),
            (Prim::ModBy, 0, 7, 0),
            (Prim::RemainderBy, 0, min, 0),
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
    }

    #[test]
    fn elm_float_operations() {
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
        assert_eq!(call(Prim::FloatEq, &mut heap, &[real(f64::NAN); 2]), Ok(bool(false)));
        assert_eq!(call(Prim::FloatPow, &mut heap, &[real(2.0), real(-1.0)]), Ok(real(0.5)));
    }
}
