//! Every operation of monomorphic Core and its facts, in one table ([`PRIMS`]): the source
//! primitive it is at one type, its type, the layouts Low holds its operands and result in,
//! and the runtime's C function that does it. Monomorphization resolves primitives from it,
//! the Core checker types them with it, the Low checker and the C emitter read it. Every
//! operation returns an owned result. List writes, string push and append consume their
//! operands. The others borrow them (`runtime/include/nuni.h`, "Ownership"). Both Rust interpreters
//! use the text conversion rules below. The C implementation is independent.

use std::cmp::Ordering;

use crate::ir::Known;
use crate::layout::Layout;
use crate::types::{Type, TypeId, Types, UnionId};

/// A position of an operation's type: a type, or the one type variable an operation may
/// have, which its node's type fixes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PrimType {
    /// `Int`.
    Int,
    /// `Float`.
    Float,
    /// `Char`.
    Char,
    /// `String`.
    String,
    /// `Bool`.
    Bool,
    /// `Order`.
    Order,
    /// `Maybe a`, `a` a position with no variable.
    Maybe(&'static PrimType),
    /// `List a`, `a` a position with no variable.
    List(&'static PrimType),
    /// `List a`, with the operation's variable as element.
    Listed,
    /// The variable, a function type (`==` on functions).
    Fn,
    /// `Int -> String -> Int`: what a host operation calls with its answer.
    Then,
    /// The variable, any type (a list element or the result of `Debug.todo`).
    Any,
}

impl PrimType {
    /// Whether it is the type variable.
    pub fn is_var(self) -> bool {
        matches!(self, PrimType::Fn | PrimType::Any)
    }

    /// Whether `t` is what [`PrimType::Then`] is.
    fn then(t: TypeId, types: &Types) -> bool {
        let Type::Fn([code, rest]) = types[t] else { return false };
        let Type::Fn([text, step]) = types[rest] else { return false };
        [&types[code], &types[text], &types[step]] == [&Type::Int, &Type::String, &Type::Int]
    }

    /// Both fixed and polymorphic lists pass a block and a position.
    pub fn is_list(self) -> bool {
        matches!(self, PrimType::List(_) | PrimType::Listed)
    }

    /// Whether type `t` of `types` may stand here, `known` naming `Bool`, `Order` and `Maybe`.
    pub fn admits(self, t: TypeId, types: &Types, known: &Known) -> bool {
        match (self, &types[t]) {
            (PrimType::Int, Type::Int)
            | (PrimType::Float, Type::Float)
            | (PrimType::Char, Type::Char)
            | (PrimType::String, Type::String)
            | (PrimType::Fn, Type::Fn(_))
            | (PrimType::Any, _) => true,
            (PrimType::Then, _) => Self::then(t, types),
            (PrimType::Listed, Type::Union(UnionId::LIST, args)) => args.len() == 1,
            (PrimType::Bool, &Type::Union(u, _)) => known.bool == Some(u),
            (PrimType::Order, &Type::Union(u, _)) => known.order == Some(u),
            (PrimType::Maybe(a), Type::Union(u, args)) => {
                known.maybe == Some(*u) && a.admits(args[0], types, known)
            }
            (PrimType::List(a), Type::Union(u, args)) => {
                *u == UnionId::LIST && a.admits(args[0], types, known)
            }
            _ => false,
        }
    }

    /// The type it is in `types`, `var` standing for the variable, if `known` has the
    /// unions it names and `var` fits.
    pub fn intern(self, types: &mut Types, known: &Known, var: Option<TypeId>) -> Option<TypeId> {
        let union = |types: &mut Types, u: Option<UnionId>, args: &[TypeId]| {
            u.map(|u| types.intern(Type::Union(u, args.into())))
        };
        match self {
            PrimType::Int => Some(types.intern(Type::Int)),
            PrimType::Float => Some(types.intern(Type::Float)),
            PrimType::Char => Some(types.intern(Type::Char)),
            PrimType::String => Some(types.intern(Type::String)),
            PrimType::Listed => union(types, Some(UnionId::LIST), &[var?]),
            PrimType::Bool => union(types, known.bool, &[]),
            PrimType::Order => union(types, known.order, &[]),
            PrimType::Maybe(a) => {
                let a = a.intern(types, known, None)?;
                union(types, known.maybe, &[a])
            }
            PrimType::List(a) => {
                let a = a.intern(types, known, None)?;
                union(types, Some(UnionId::LIST), &[a])
            }
            PrimType::Fn => var.filter(|&v| matches!(types[v], Type::Fn(_))),
            PrimType::Then => {
                let (int, string) = (types.intern(Type::Int), types.intern(Type::String));
                Some(types.arrows(&[int, string], int))
            }
            PrimType::Any => var,
        }
    }

    /// Layout of the first word. A list starts with its block. Only the use of
    /// a polymorphic element determines its layout.
    pub fn layout(self) -> Option<Layout> {
        match self {
            PrimType::Int | PrimType::Char | PrimType::Bool | PrimType::Order => Some(Layout::Int),
            PrimType::Float => Some(Layout::Float),
            PrimType::String
            | PrimType::Fn
            | PrimType::Then
            | PrimType::Maybe(_)
            | PrimType::Listed
            | PrimType::List(_) => Some(Layout::Ptr),
            PrimType::Any => None,
        }
    }
}

/// An operation's facts.
#[derive(Debug)]
pub struct PrimInfo {
    /// The operation.
    pub prim: Prim,
    /// Whether the operation has no observable effect or explicit trap.
    /// Optimizers must retain calls with `pure == false` even for dead results.
    pub pure: bool,
    /// The source primitive ([`crate::Core::primitives`]) it is, where its first parameter's
    /// type is admitted. Empty for operations introduced only by the compiler.
    pub name: &'static str,
    /// Its parameters' types.
    pub params: &'static [PrimType],
    /// Its result's type.
    pub result: PrimType,
    /// The runtime's C function, empty for primitives lowered directly to Low operations.
    pub helper: &'static str,
}

impl PrimInfo {
    /// One layout per Low operand. A list passes its block then its position.
    /// A polymorphic element takes its layout from the actual operand.
    pub fn operands(&self) -> Vec<Option<Layout>> {
        let mut layouts = Vec::with_capacity(self.params.len());
        for param in self.params {
            layouts.push(param.layout());
            if param.is_list() {
                layouts.push(Some(Layout::Int));
            }
        }
        layouts
    }
}

impl Prim {
    /// Whether the operation takes about the same little time whatever it is given, makes no object and has no effect.
    pub fn is_light(self) -> bool {
        let scalar = |t: &PrimType| matches!(t, PrimType::Int | PrimType::Float | PrimType::Char | PrimType::Bool | PrimType::Order);
        let info = self.info();
        info.pure
            && scalar(&info.result)
            && (info.params.iter().all(scalar) || matches!(self, Prim::StrBytes | Prim::ByteAt | Prim::StrAt))
    }

    /// Writes take ownership so the buffer can be updated when uniquely held.
    pub fn consumes(self) -> bool {
        matches!(
            self,
            Prim::ListSet | Prim::ListHollow | Prim::ListPush | Prim::ListAppend | Prim::ListSortInt | Prim::ListSortFloat | Prim::ListWithout | Prim::StrPush | Prim::StrAppend | Prim::StrAppendMany
                | Prim::BytesPush
                | Prim::HostLater | Prim::HostUnwound | Prim::HostPush | Prim::HostHold | Prim::HostCompute | Prim::HostFork | Prim::HostSpread | Prim::HostJoin
                | Prim::HostOwn | Prim::HostUnwind | Prim::HostAwait | Prim::HostDisband | Prim::HostPutBack | Prim::HostPark
                | Prim::HostRoom | Prim::HostSettle | Prim::HostSleep | Prim::HostReceive | Prim::HostReadAt | Prim::HostReceiveInto | Prim::HostLine
                | Prim::HostStart | Prim::HostExited | Prim::HostHangup
                | Prim::HostTransfer | Prim::HostAccept | Prim::HostSend | Prim::HostSendPair | Prim::HostJob | Prim::HostConnect
                | Prim::HostConnectAt | Prim::HostPackets | Prim::HostPacketsSend | Prim::HostPacketAdd
                | Prim::HostCellWait | Prim::HostJsonPushString | Prim::HostJsonPushName | Prim::HostJsonPushInt | Prim::HostJsonPushFloat
                | Prim::HostSql | Prim::HostSqlPushInt | Prim::HostSqlPushFloat | Prim::HostSqlPushText
                | Prim::HostCryptoPassword | Prim::HostCryptoAdd | Prim::HostTlsSecure
        )
    }

    /// Whether it is an operation of the host: only a compiled program has one. The rest of the
    /// language runs without, in the Rust interpreters too.
    pub fn host(self) -> bool {
        self.info().name.starts_with("Host.")
    }

    /// Whether it is SQLite's, which is linked only into a program that uses it.
    pub fn sqlite(self) -> bool {
        self.info().name.starts_with("Host.sql")
    }

    /// Whether it is one of `Crypto`, which is linked only into a program that uses it.
    pub fn crypto(self) -> bool {
        self.info().name.starts_with("Host.crypto")
    }

    /// Whether it is one of `Tls`, for which OpenSSL is linked.
    pub fn tls(self) -> bool {
        self.info().name.starts_with("Host.tls")
    }

    /// Whether it is one of `Compress`, for gzip and its like, for which libdeflate and zlib-ng are linked.
    pub fn deflate(self) -> bool {
        self.info().name.starts_with("Host.deflate")
    }

    /// Whether it is one of `Compress` for zstd, which is then linked.
    pub fn zstd(self) -> bool {
        self.info().name.starts_with("Host.zstd")
    }

    /// The operation, and which of its arguments divides, if that is a literal other than zero.
    pub fn by_literal(self) -> Option<(Prim, usize)> {
        match self {
            Prim::Div => Some((Prim::DivLiteral, 1)),
            Prim::ModBy => Some((Prim::ModByLiteral, 0)),
            Prim::RemainderBy => Some((Prim::RemainderByLiteral, 0)),
            _ => None,
        }
    }

    /// Its facts.
    pub fn info(self) -> &'static PrimInfo {
        &PRIMS[self as usize]
    }
}

/// Whether primitive `name` is of module `Host`: a call then does something.
const fn host(name: &str) -> bool {
    let (name, host) = (name.as_bytes(), b"Host.");
    let mut i = 0;
    while i < host.len() {
        if i >= name.len() || name[i] != host[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The operations and their table, from one list, so a row cannot fall out of step.
macro_rules! prims {
    ($(
        $(#[doc = $doc:literal])+
        $prim:ident: $name:literal
            ($($param:ident $(($arg:ident))?),*) -> $result:ident $(($rarg:ident))?, $helper:literal;
    )+) => {
        /// An operation of monomorphic Core: one primitive at one type, a value of its node's
        /// type ([`Prim::info`]).
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Prim {
            $($(#[doc = $doc])+ $prim,)+
        }

        /// Every operation's facts, in [`Prim`]'s order.
        pub const PRIMS: &[PrimInfo] = &[$(PrimInfo {
            prim: Prim::$prim,
            pure: !matches!(Prim::$prim, Prim::DebugLog | Prim::Todo | Prim::ListOutside | Prim::Div | Prim::ModBy | Prim::RemainderBy | Prim::ListParts | Prim::ListPart) && !host($name),
            name: $name,
            params: &[$(PrimType::$param $((&PrimType::$arg))?),*],
            result: PrimType::$result $((&PrimType::$rarg))?,
            helper: $helper,
        },)+];
    };
}

prims! {
    /// `Int` addition, wrapping modulo 2^64, as the next two.
    Add: "Basics.add" (Int, Int) -> Int, "nuni_add";
    /// `Int` subtraction.
    Sub: "Basics.sub" (Int, Int) -> Int, "nuni_sub";
    /// `Int` multiplication.
    Mul: "Basics.mul" (Int, Int) -> Int, "nuni_mul";
    /// `//`: `Int` division truncating toward zero. By zero it stops the program, as the next two.
    Div: "Basics.idiv" (Int, Int) -> Int, "nuni_div";
    /// `modBy`.
    ModBy: "Basics.modBy" (Int, Int) -> Int, "nuni_mod_by";
    /// `Int` negation.
    Negate: "Basics.negate" (Int) -> Int, "nuni_negate";
    /// Remainder with dividend's sign.
    RemainderBy: "Basics.remainderBy" (Int, Int) -> Int, "nuni_remainder_by";
    /// [`Prim::Div`] by a literal other than zero, which cannot stop the program: it may be moved and dropped. So for
    /// the next two ([`Prim::by_literal`]).
    DivLiteral: "" (Int, Int) -> Int, "nuni_div";
    /// [`Prim::ModBy`] a literal other than zero.
    ModByLiteral: "" (Int, Int) -> Int, "nuni_mod_by";
    /// [`Prim::RemainderBy`] a literal other than zero.
    RemainderByLiteral: "" (Int, Int) -> Int, "nuni_remainder_by";
    /// Integer powers wrap, with fractional results truncated to zero.
    Pow: "Basics.pow" (Int, Int) -> Int, "nuni_pow";
    /// `Float` addition, IEEE 754 binary64.
    FloatAdd: "Basics.add" (Float, Float) -> Float, "nuni_float_add";
    /// `Float` subtraction.
    FloatSub: "Basics.sub" (Float, Float) -> Float, "nuni_float_sub";
    /// `Float` multiplication.
    FloatMul: "Basics.mul" (Float, Float) -> Float, "nuni_float_mul";
    /// `/`.
    FloatDiv: "Basics.fdiv" (Float, Float) -> Float, "nuni_float_div";
    /// `Float` negation.
    FloatNegate: "Basics.negate" (Float) -> Float, "nuni_float_negate";
    /// `sqrt`.
    Sqrt: "Basics.sqrt" (Float) -> Float, "nuni_sqrt";
    /// `toFloat`: the nearest `Float`.
    ToFloat: "Basics.toFloat" (Int) -> Float, "nuni_to_float";
    /// Floating-point exponentiation.
    FloatPow: "Basics.pow" (Float, Float) -> Float, "nuni_float_pow";
    /// Natural logarithm.
    Log: "Basics.log" (Float) -> Float, "nuni_log";
    /// Cosine.
    Cos: "Basics.cos" (Float) -> Float, "nuni_cos";
    /// Sine.
    Sin: "Basics.sin" (Float) -> Float, "nuni_sin";
    /// Tangent.
    Tan: "Basics.tan" (Float) -> Float, "nuni_tan";
    /// Inverse cosine.
    Acos: "Basics.acos" (Float) -> Float, "nuni_acos";
    /// Inverse sine.
    Asin: "Basics.asin" (Float) -> Float, "nuni_asin";
    /// Inverse tangent.
    Atan: "Basics.atan" (Float) -> Float, "nuni_atan";
    /// Angle of (x, y), given y then x.
    Atan2: "Basics.atan2" (Float, Float) -> Float, "nuni_atan2";
    /// Whether the value is NaN.
    IsNaN: "Basics.isNaN" (Float) -> Bool, "nuni_is_nan";
    /// Whether the value is positive or negative infinity.
    IsInfinite: "Basics.isInfinite" (Float) -> Bool, "nuni_is_infinite";
    /// Round ties toward positive infinity. All four conversions saturate, with NaN becoming zero.
    Round: "Basics.round" (Float) -> Int, "nuni_round";
    /// `floor`.
    Floor: "Basics.floor" (Float) -> Int, "nuni_floor";
    /// `ceiling`.
    Ceiling: "Basics.ceiling" (Float) -> Int, "nuni_ceiling";
    /// `truncate`.
    Truncate: "Basics.truncate" (Float) -> Int, "nuni_truncate";
    /// `not`.
    Not: "Basics.not" (Bool) -> Bool, "nuni_not";
    /// Strict `&&`.
    And: "Basics.and" (Bool, Bool) -> Bool, "nuni_and";
    /// Strict `||`.
    Or: "Basics.or" (Bool, Bool) -> Bool, "nuni_or";
    /// `xor`.
    Xor: "Basics.xor" (Bool, Bool) -> Bool, "nuni_xor";
    /// `==` on `Int`.
    IntEq: "Basics.eq" (Int, Int) -> Bool, "nuni_int_eq";
    /// `compare` on `Int`.
    IntCompare: "Basics.compare" (Int, Int) -> Order, "nuni_int_compare";
    /// `==` on `Char`.
    CharEq: "Basics.eq" (Char, Char) -> Bool, "nuni_int_eq";
    /// `compare` on `Char`.
    CharCompare: "Basics.compare" (Char, Char) -> Order, "nuni_int_compare";
    /// Whether two are one in [`Prim::order_float`].
    FloatEq: "Basics.eq" (Float, Float) -> Bool, "nuni_float_eq";
    /// `compare` on `Float`, in the order of [`Prim::order_float`].
    FloatCompare: "Basics.compare" (Float, Float) -> Order, "nuni_float_compare";
    /// `==` on `String`.
    StrEq: "Basics.eq" (String, String) -> Bool, "nuni_str_eq";
    /// `compare` on `String`: bytewise, so by scalar value.
    StrCompare: "Basics.compare" (String, String) -> Order, "nuni_str_compare";
    /// `++` on `String`.
    StrAppend: "Basics.append" (String, String) -> String, "nuni_str_append";
    /// A fused string append chain. Three direct operands, then any remaining pieces.
    StrAppendMany: "String.appendMany" (String, String, String, List(String)) -> String, "nuni_str_append_many";
    /// `String.length`: the count of `Char`s.
    StrLength: "String.length" (String) -> Int, "nuni_str_char_count";
    /// Count the elements of an existing list.
    ListLength: "List.size" (Listed) -> Int, "nuni_list_length";
    /// Read a checked index, keeping the parts of the element separate.
    ListGet: "List.at" (Listed, Int) -> Any, "";
    /// The list without the element at a checked index.
    ListWithout: "List.without" (Listed, Int) -> Listed, "nuni_list_without";
    /// Stops the program: a place that is not in a list, and the list's length.
    ListOutside: "List.outside" (Int, Int) -> Listed, "nuni_list_outside";
    /// Replace the element at a checked index.
    ListSet: "List.put" (Listed, Int, Any) -> Listed, "";
    /// The list with nothing at a checked index, which must then be filled before it is read: only
    /// the compiler writes it, for an element that is changed ([`Prim::ListSet`]).
    ListHollow: "List.hollow" (Listed, Int) -> Listed, "";
    /// Append one element to a list.
    ListPush: "List.push" (Listed, Any) -> Listed, "";
    /// The elements of one, then those of the other.
    ListAppend: "List.join" (Listed, Listed) -> Listed, "";
    /// Stable sort by a signed integer at a physical slot. Core uses the field rank
    /// instead, or -1 for the element itself.
    ListSortInt: "" (Listed, Int, Int) -> Listed, "nuni_list_sort_int";
    /// The same by a `Float`.
    ListSortFloat: "" (Listed, Int, Int) -> Listed, "nuni_list_sort_float";
    /// The bits of a `Float`, held where a sum has room for an integer or a float.
    FloatWord: "" (Float) -> Int, "nuni_float_bits";
    /// A `Float` of such bits.
    WordFloat: "" (Int) -> Float, "nuni_bits_float";
    /// Has all cores call a function for the parts of a list of that length. How many parts, or 0
    /// if it is not worth it, or this thread may not: then nothing is called.
    ListParts: "List.parts" (Int, Fn) -> Int, "nuni_list_parts";
    /// Takes what it gave for a part.
    ListPart: "List.part" (Int) -> Fn, "nuni_list_part";
    /// `String.slice` (eval.string.slice).
    StrSlice: "String.slice" (Int, Int, String) -> String, "nuni_str_slice";
    /// `String.repeat`.
    StrRepeat: "String.repeat" (Int, String) -> String, "nuni_str_repeat";
    /// `String.join`.
    StrJoin: "String.join" (String, List(String)) -> String, "nuni_str_join";
    /// `String.split` (eval.string.split).
    StrSplit: "String.split" (String, String) -> List(String), "nuni_str_split";
    /// `String.contains sub s`.
    StrContains: "String.contains" (String, String) -> Bool, "nuni_str_contains";
    /// `String.startsWith prefix s`.
    StrStartsWith: "String.startsWith" (String, String) -> Bool, "nuni_str_starts_with";
    /// `String.endsWith suffix s`.
    StrEndsWith: "String.endsWith" (String, String) -> Bool, "nuni_str_ends_with";
    /// Non-overlapping matches, in scalar indices.
    StrIndexes: "String.indexes" (String, String) -> List(Int), "nuni_str_indexes";
    /// Split at CR, LF or CRLF.
    StrLines: "String.lines" (String) -> List(String), "nuni_str_lines";
    /// Full Unicode uppercase.
    StrUpper: "String.toUpper" (String) -> String, "nuni_str_upper";
    /// Full Unicode lowercase.
    StrLower: "String.toLower" (String) -> String, "nuni_str_lower";
    /// Private byte cursors for the library's UTF-8 loops.
    StrBytes: "String.byteLength" (String) -> Int, "nuni_str_len";
    /// A number that equal keys share and others hardly do. A type made of others has a function
    /// for it that the compiler makes ([`crate::Core::hashed`]).
    StrHash: "Dict.hash" (String) -> Int, "nuni_str_hash";
    /// [`Prim::StrHash`].
    IntHash: "Dict.hash" (Int) -> Int, "nuni_int_hash";
    /// [`Prim::StrHash`].
    FloatHash: "Dict.hash" (Float) -> Int, "nuni_float_hash";
    /// [`Prim::StrHash`].
    CharHash: "Dict.hash" (Char) -> Int, "nuni_int_hash";
    /// The hash of what came before with a number.
    HashMix: "Dict.mix" (Int, Int) -> Int, "nuni_hash_mix";
    /// Read the scalar at a byte boundary.
    StrAt: "String.at" (String, Int) -> Char, "nuni_str_at";
    /// The preceding scalar's byte offset.
    StrPrevious: "String.previous" (String, Int) -> Int, "nuni_str_previous";
    /// Advance past ECMAScript whitespace.
    StrSkipSpaces: "String.skipSpaces" (String, Int) -> Int, "nuni_str_skip_spaces";
    /// Advance to the next whitespace or the end.
    StrWordEnd: "String.wordEnd" (String, Int) -> Int, "nuni_str_word_end";
    /// Extract a string between byte cursors.
    StrPiece: "String.piece" (String, Int, Int) -> String, "nuni_str_word_piece";
    /// Size of a scalar in bytes.
    CharWidth: "String.width" (Char) -> Int, "nuni_char_width";
    /// Append a scalar to an owned UTF-8 buffer.
    StrPush: "String.push" (String, Char) -> String, "nuni_str_push";
    /// Trim ECMAScript whitespace.
    StrTrim: "String.trim" (String) -> String, "nuni_str_trim";
    /// `String.trimLeft`.
    StrTrimLeft: "String.trimLeft" (String) -> String, "nuni_str_trim_left";
    /// `String.trimRight`.
    StrTrimRight: "String.trimRight" (String) -> String, "nuni_str_trim_right";
    /// `String.fromInt`.
    FromInt: "String.fromInt" (Int) -> String, "nuni_from_int";
    /// Signed decimal integer.
    ParseInt: "String.toInt" (String) -> Maybe(Int), "nuni_parse_int";
    /// Shortest decimal in ECMAScript notation.
    FromFloat: "String.fromFloat" (Float) -> String, "nuni_from_float";
    /// The grammar of numbers in strings.
    ParseFloat: "String.toFloat" (String) -> Maybe(Float), "nuni_parse_float";
    /// Signed 64-bit AND.
    BitAnd: "Bitwise.and" (Int, Int) -> Int, "nuni_bit_and";
    /// Signed 64-bit OR.
    BitOr: "Bitwise.or" (Int, Int) -> Int, "nuni_bit_or";
    /// Signed 64-bit XOR.
    BitXor: "Bitwise.xor" (Int, Int) -> Int, "nuni_bit_xor";
    /// Signed 64-bit complement.
    Complement: "Bitwise.complement" (Int) -> Int, "nuni_complement";
    /// Left shift by the low six bits of the count.
    ShiftLeft: "Bitwise.shiftLeftBy" (Int, Int) -> Int, "nuni_shift_left";
    /// Arithmetic right shift.
    ShiftRight: "Bitwise.shiftRightBy" (Int, Int) -> Int, "nuni_shift_right";
    /// Logical right shift, filling with zeros.
    ShiftRightLogical: "Bitwise.shiftRightLogicalBy" (Int, Int) -> Int, "nuni_shift_right_logical";
    /// Unicode scalar value.
    CharToCode: "Char.toCode" (Char) -> Int, "nuni_same";
    /// Invalid code points become U+FFFD.
    CharFromCode: "Char.fromCode" (Int) -> Char, "nuni_char_from_code";
    /// First scalar of the uppercase mapping.
    CharUpper: "Char.toUpper" (Char) -> Char, "nuni_char_upper";
    /// First scalar of the lowercase mapping.
    CharLower: "Char.toLower" (Char) -> Char, "nuni_char_lower";
    /// Debug rendering of an integer.
    DebugInt: "Debug.toString" (Int) -> String, "nuni_from_int";
    /// Debug rendering of a float.
    DebugFloat: "Debug.toString" (Float) -> String, "nuni_from_float";
    /// Quoted string.
    DebugString: "Debug.toString" (String) -> String, "nuni_debug_string";
    /// Quoted character.
    DebugChar: "Debug.toString" (Char) -> String, "nuni_debug_char";
    /// Boolean constructor name.
    DebugBool: "Debug.toString" (Bool) -> String, "nuni_debug_bool";
    /// Order constructor name.
    DebugOrder: "Debug.toString" (Order) -> String, "nuni_debug_order";
    /// Function placeholder.
    DebugFn: "Debug.toString" (Fn) -> String, "nuni_debug_fn";
    /// Log a label and an already-rendered value.
    DebugLog: "Debug.log" (String, String) -> Bool, "nuni_debug_log";
    /// `Debug.todo`: the todo trap with its message.
    Todo: "Debug.todo" (String) -> Any, "nuni_todo";
    /// The byte at an index, or -1. A `Bytes` is a string that need not be UTF-8.
    ByteAt: "Bytes.at" (String, Int) -> Int, "nuni_byte_at";
    /// The bytes from one index up to another.
    BytesSlice: "Bytes.slice" (String, Int, Int) -> String, "nuni_bytes_slice";
    /// Where some bytes first are in others, from an index on, or -1.
    BytesFind: "Bytes.find" (String, String, Int) -> Int, "nuni_bytes_find";
    /// Where the first of the bytes of the first is in the second, from an index on, or -1; the first that is
    /// not of them, if the last is not 0.
    BytesFindAny: "Bytes.findAny" (String, String, Int, Int) -> Int, "nuni_bytes_find_any";
    /// How many bytes come before the first that is not UTF-8.
    BytesValid: "Bytes.valid" (String) -> Int, "nuni_bytes_valid";
    /// UTF-8, with U+FFFD for each byte that is not.
    BytesMend: "Bytes.mend" (String) -> String, "nuni_bytes_mend";
    /// Append one byte.
    BytesPush: "Bytes.push" (String, Int) -> String, "nuni_bytes_push";
    /// Whether a chain of steps should go through the queue.
    HostDeep: "Host.deep" (Int) -> Bool, "nuni_host_deep";
    /// The next step, when it is this fiber's turn again.
    HostLater: "Host.later" (Then) -> Int, "nuni_host_later";
    /// The next step, at once but from the start of the stack.
    HostUnwound: "Host.unwound" (Then) -> Int, "nuni_host_unwound";
    /// What to do if the fiber is cancelled.
    HostPush: "Host.push" (Then) -> Int, "nuni_host_push";
    /// Takes back the last of those.
    HostPop: "Host.pop" (Int) -> Int, "nuni_host_pop";
    /// Adds to how often the fiber is not to be interrupted.
    HostMask: "Host.mask" (Int) -> Int, "nuni_host_mask";
    /// A new group of fibers.
    HostGroup: "Host.group" (Int) -> Int, "nuni_host_group";
    /// Puts a function in a group.
    HostHold: "Host.hold" (Int, Fn) -> Int, "nuni_host_hold";
    /// Takes it out.
    HostHeld: "Host.held" (Int) -> Fn, "nuni_host_held";
    /// A new fiber in a group, given a descriptor to have or a number below 0.
    HostFork: "Host.fork" (Int, Int, Then) -> Int, "nuni_host_fork";
    /// The same, on another thread if the group may have any.
    HostSpread: "Host.spread" (Int, Int, Then) -> Int, "nuni_host_spread";
    /// Waits for a group's end.
    HostJoin: "Host.join" (Int, Then) -> Int, "nuni_host_join";
    /// Waits until a group has fewer than so many others.
    HostRoom: "Host.room" (Int, Int, Then) -> Int, "nuni_host_room";
    /// Ends a group early, and says how its waiter goes on.
    HostSettle: "Host.settle" (Int, Then) -> Int, "nuni_host_settle";
    /// A new scope for what a stream opens, in another or in none (0).
    HostScope: "Host.scope" (Int) -> Int, "nuni_host_scope";
    /// Has a scope close something.
    HostOwn: "Host.own" (Int, Then) -> Int, "nuni_host_own";
    /// Closes the last thing in a scope, and goes on with 1, or 0 once there is none.
    HostUnwind: "Host.unwind" (Int, Then) -> Int, "nuni_host_unwind";
    /// What a scope closed is closed.
    HostClosed: "Host.closed" (Int) -> Int, "nuni_host_closed";
    /// A latch in a scope.
    HostLatch: "Host.latch" (Int) -> Int, "nuni_host_latch";
    /// Waits for a latch.
    HostAwait: "Host.await" (Int, Then) -> Int, "nuni_host_await";
    /// Tells the fiber that waits for a latch, or will.
    HostTell: "Host.tell" (Int) -> Int, "nuni_host_tell";
    /// A group that outlives the step.
    HostBand: "Host.band" (Int) -> Int, "nuni_host_band";
    /// Cancels one, and goes on once its fibers have ended.
    HostDisband: "Host.disband" (Int, Then) -> Int, "nuni_host_disband";
    /// Gives bytes back to a descriptor.
    HostPutBack: "Host.putBack" (Int, String) -> Int, "nuni_host_put_back";
    /// Waits for the peer to close its end without reading the next request.
    HostHangup: "Host.hangup" (Int, Then) -> Int, "nuni_host_hangup";
    /// Ends what is written to a socket.
    HostFinish: "Host.finish" (Int) -> Int, "nuni_host_finish";
    /// The address of a connection's other end, or an empty string.
    HostPeer: "Host.peer" (Int) -> String, "nuni_host_peer";
    /// Keeps a connection for the next who wants one to the same place.
    HostPark: "Host.park" (Int, String) -> Int, "nuni_host_park";
    /// The connection is not to be kept.
    HostOnce: "Host.once" (Int) -> Int, "nuni_host_once";
    /// One that was kept, or -1.
    HostUnpark: "Host.unpark" (String) -> Int, "nuni_host_unpark";
    /// Keeps a number with a descriptor.
    HostNote: "Host.note" (Int, Int) -> Int, "nuni_host_note";
    /// The number kept.
    HostNoted: "Host.noted" (Int) -> Int, "nuni_host_noted";
    /// Waits for so many milliseconds.
    HostSleep: "Host.sleep" (Float, Then) -> Int, "nuni_host_sleep";
    /// Some bytes of a descriptor, within so many milliseconds; 0 for no limit.
    HostReceive: "Host.receive" (Int, Int, Float, Then) -> Int, "nuni_host_receive";
    /// Up to so many bytes of a file from one on, which others may read too.
    HostReadAt: "Host.readAt" (Int, Int, Int, Then) -> Int, "nuni_host_read_at";
    /// Receives up to a known remaining length, extending a prefix.
    HostReceiveInto: "Host.receiveInto" (Int, String, Int, Float, Then) -> Int, "nuni_host_receive_into";
    /// Start an interactive process.
    HostStart: "Host.start" (String, String, Then) -> Int, "nuni_host_start";
    /// Go on as another program.
    HostBecome: "Host.become" (String, String, String) -> Int, "nuni_host_become";
    /// Await the exit status of a child.
    HostExited: "Host.exited" (Int, Then) -> Int, "nuni_host_exited";
    /// Forget a child that has ended.
    HostForget: "Host.forget" (Int) -> Int, "nuni_host_forget";
    /// Signal a child that is still running.
    HostSignal: "Host.signal" (Int, Int) -> Int, "nuni_host_signal";
    /// Byte offset of the last occurrence, or -1.
    HostLastByte: "Host.lastByte" (String, Int) -> Int, "nuni_host_last_byte";
    /// Transfer up to a byte limit between descriptors.
    HostTransfer: "Host.transfer" (Int, Int, Int, Then) -> Int, "nuni_host_transfer";
    /// A line of standard input.
    HostLine: "Host.line" (Then) -> Int, "nuni_host_line";
    /// A listening socket's next connection.
    HostAccept: "Host.accept" (Int, Then) -> Int, "nuni_host_accept";
    /// Writes all of some bytes to a descriptor.
    HostSend: "Host.send" (Int, String, Then) -> Int, "nuni_host_send";
    /// Writes two consecutive buffers on a socket.
    HostSendPair: "Host.sendPair" (Int, String, String, Then) -> Int, "nuni_host_send_pair";
    /// Something a thread of the pool does.
    HostJob: "Host.job" (Int, String, String, Then) -> Int, "nuni_host_job";
    /// Connects to an address.
    HostConnect: "Host.connect" (String, Int, Float, Then) -> Int, "nuni_host_connect";
    /// What the fiber waits for next ends when the program is to stop.
    HostIdle: "Host.idle" (Int) -> Int, "nuni_host_idle";
    /// Counts a server that ends what it has begun before the program stops (1), or one that has (-1).
    HostServing: "Host.serving" (Int) -> Int, "nuni_host_serving";
    /// Whether the servers are to do so now.
    HostStopping: "Host.stopping" (Int) -> Bool, "nuni_host_stopping";
    /// A descriptor that tells of changes in directories.
    HostWatcher: "Host.watcher" (Int) -> Int, "nuni_host_watcher";
    /// Has it tell no more of one, by its number.
    HostUnwatch: "Host.unwatch" (Int, Int) -> Int, "nuni_host_unwatch";
    /// What it told, as text.
    HostChanges: "Host.changes" (String) -> String, "nuni_host_changes";
    /// The size of the terminal at standard output, 0 if it is none.
    HostTerminal: "Host.terminal" (Int) -> Int, "nuni_host_terminal";
    /// Whether the terminal hides what is typed from now on (1) or not (0).
    HostHide: "Host.hide" (Int) -> Int, "nuni_host_hide";
    /// Closes a descriptor.
    HostClose: "Host.close" (Int) -> Int, "nuni_host_close";
    /// Listens at an address: a descriptor, or an error below 0.
    HostListen: "Host.listen" (String, Int) -> Int, "nuni_host_listen";
    /// The same at a path.
    HostListenAt: "Host.listenAt" (String) -> Int, "nuni_host_listen_at";
    /// Closes a listening socket, and removes it if it is a file.
    HostUnlisten: "Host.unlisten" (Int) -> Int, "nuni_host_unlisten";
    /// Connects to a socket that is a file.
    HostConnectAt: "Host.connectAt" (String, Then) -> Int, "nuni_host_connect_at";
    /// Bytes in base 16.
    HostToHex: "Host.toHex" (String) -> String, "nuni_bytes_to_hex";
    /// And back, or nothing.
    HostFromHex: "Host.fromHex" (String) -> String, "nuni_bytes_from_hex";
    /// Bytes in base 64, for URLs (1) or not (0).
    HostToBase64: "Host.toBase64" (Int, String) -> String, "nuni_bytes_to_base64";
    /// And back, or nothing.
    HostFromBase64: "Host.fromBase64" (String) -> String, "nuni_bytes_from_base64";
    /// An address the way the runtime writes it, or nothing if a text is none.
    HostAddress: "Host.address" (String) -> String, "nuni_host_address";
    /// A socket for packets at an address: a descriptor, or an error below 0.
    HostBind: "Host.bind" (String, Int) -> Int, "nuni_host_bind";
    /// The next packets of one, together.
    HostPackets: "Host.packets" (Int, Then) -> Int, "nuni_host_packets";
    /// Sends packets that are together.
    HostPacketsSend: "Host.packetsSend" (Int, String, Then) -> Int, "nuni_host_packets_send";
    /// Packets and one more, or as they were if its host is no address.
    HostPacketAdd: "Host.packetAdd" (String, String, Int, String) -> String, "nuni_host_packet_add";
    /// How large the packet is that begins at a byte.
    HostPacketSize: "Host.packetSize" (String, Int) -> Int, "nuni_host_packet_size";
    /// The port it came from.
    HostPacketPort: "Host.packetPort" (String, Int) -> Int, "nuni_host_packet_port";
    /// The address it came from.
    HostPacketHost: "Host.packetHost" (String, Int) -> String, "nuni_host_packet_host";
    /// The port of a listening socket.
    HostPort: "Host.portOf" (Int) -> Int, "nuni_host_port";
    /// Writes to standard output (1) or error (2).
    HostPrint: "Host.print" (Int, String) -> Int, "nuni_host_print";
    /// The same, and the end of a line.
    HostPrintLine: "Host.printLine" (Int, String) -> Int, "nuni_host_print_line";
    /// Has another thread call a function, whose result is one that gives what was asked for.
    HostCompute: "Host.compute" (Fn, Then) -> Int, "nuni_host_compute";
    /// That result, passed on as a string.
    HostComputed: "Host.computed" (String) -> Fn, "nuni_host_computed";
    /// A cell that holds what a function gives.
    HostCell: "Host.cell" (Fn) -> String, "nuni_host_cell";
    /// Its number, no other's.
    HostCellId: "Host.cellId" (String) -> Int, "nuni_host_cell_id";
    /// What it holds, and whether nobody else is to change it until the next of these.
    HostCellGet: "Host.cellGet" (String, Bool) -> Fn, "nuni_host_cell_get";
    /// Changes what it holds, if that is still the first.
    HostCellPut: "Host.cellPut" (String, Fn, Fn) -> Bool, "nuni_host_cell_put";
    /// Waits until it holds something else.
    HostCellWait: "Host.cellWait" (String, Fn, Then) -> Int, "nuni_host_cell_wait";
    /// The index of a JSON text; "" if it is none.
    HostJsonParse: "Host.jsonParse" (String) -> String, "nuni_json_parse";
    /// The line (0) or column (1) where the last text was refused.
    HostJsonProblem: "Host.jsonProblem" (Int) -> Int, "nuni_json_problem";
    /// Why it was.
    HostJsonReason: "Host.jsonReason" (Int) -> String, "nuni_json_reason";
    /// What a node of an index is of.
    HostJsonKind: "Host.jsonKind" (String, Int) -> Int, "nuni_json_kind_at";
    /// A node's `Bool`.
    HostJsonBool: "Host.jsonBool" (String, Int) -> Bool, "nuni_json_bool_at";
    /// The node after a value.
    HostJsonNext: "Host.jsonNext" (String, Int) -> Int, "nuni_json_next";
    /// The value of a name in an object, or -1.
    HostJsonFind: "Host.jsonFind" (String, String, Int, String) -> Int, "nuni_json_find";
    /// A node's string.
    HostJsonText: "Host.jsonText" (String, String, Int) -> String, "nuni_json_text";
    /// Whether a node's whole number is an `Int`.
    HostJsonFits: "Host.jsonFits" (String, String, Int) -> Bool, "nuni_json_fits";
    /// A node's `Int`.
    HostJsonInt: "Host.jsonInt" (String, String, Int) -> Int, "nuni_json_int";
    /// A node's `Float`.
    HostJsonFloat: "Host.jsonFloat" (String, String, Int) -> Float, "nuni_json_float";
    /// Adds a string in quotes to a text.
    HostJsonPushString: "Host.jsonPushString" (String, String) -> String, "nuni_json_push_string";
    /// An empty text to add to.
    HostJsonStart: "Host.jsonStart" (Int) -> String, "nuni_json_start";
    /// Adds a name and its colon, after a comma unless it is the first.
    HostJsonPushName: "Host.jsonPushName" (String, Bool, String) -> String, "nuni_json_push_name";
    /// Adds an `Int` to a text.
    HostJsonPushInt: "Host.jsonPushInt" (String, Int) -> String, "nuni_json_push_int";
    /// Adds a `Float` to a text.
    HostJsonPushFloat: "Host.jsonPushFloat" (String, Float) -> String, "nuni_json_push_float";
    /// What a database is to do (runtime/src/sqlite.c).
    HostSql: "Host.sql" (Int, Int, Int, String, String, Then) -> Int, "nuni_host_sql";
    /// Adds a value for a statement to others: its name, its kind, and it.
    HostSqlPushInt: "Host.sqlPushInt" (String, String, Int, Int) -> String, "nuni_sql_push_int";
    /// The same for a `Float`.
    HostSqlPushFloat: "Host.sqlPushFloat" (String, String, Float) -> String, "nuni_sql_push_float";
    /// The same for a text or bytes.
    HostSqlPushText: "Host.sqlPushText" (String, String, Int, String) -> String, "nuni_sql_push_text";
    /// How many rows (0) or columns (1) there are.
    HostSqlCount: "Host.sqlCount" (String, Int) -> Int, "nuni_sql_count";
    /// The column of a name.
    HostSqlFind: "Host.sqlFind" (String, String) -> Int, "nuni_sql_find";
    /// What a cell is of.
    HostSqlKind: "Host.sqlKind" (String, Int) -> Int, "nuni_sql_kind";
    /// A cell's `Int`.
    HostSqlInt: "Host.sqlInt" (String, Int) -> Int, "nuni_sql_int";
    /// A cell's `Float`.
    HostSqlFloat: "Host.sqlFloat" (String, Int) -> Float, "nuni_sql_float";
    /// A cell's text or bytes.
    HostSqlText: "Host.sqlText" (String, Int) -> String, "nuni_sql_text";
    /// The hash of bytes: SHA-1 (1), SHA-256 (256), SHA-512 (512), or HMAC-SHA-256 with a key (0) (runtime/src/crypto.c).
    HostCryptoHash: "Host.cryptoHash" (Int, String, String) -> String, "nuni_crypto_hash";
    /// The state of a hash of nothing yet.
    HostCryptoBegin: "Host.cryptoBegin" (Int, String) -> String, "nuni_crypto_begin";
    /// That with more bytes.
    HostCryptoAdd: "Host.cryptoAdd" (String, String) -> String, "nuni_crypto_add";
    /// The hash of a state.
    HostCryptoEnd: "Host.cryptoEnd" (String) -> String, "nuni_crypto_end";
    /// PBKDF2 of a password, a salt, a number of rounds and one of bytes.
    HostCryptoPbkdf2: "Host.cryptoPbkdf2" (String, String, Int, Int) -> String, "nuni_crypto_pbkdf2";
    /// Whether two have the same bytes, in a time that does not say where they differ.
    HostCryptoEqual: "Host.cryptoEqual" (String, String) -> Bool, "nuni_crypto_equal";
    /// Checks a password against a hash, or hashes it if that is empty.
    HostCryptoPassword: "Host.cryptoPassword" (String, String, Then) -> Int, "nuni_crypto_password";
    /// Begins TLS with a host on a connection: 0, or a number below 0 and why not (runtime/src/tls.c).
    HostTlsSecure: "Host.tlsSecure" (Int, String, Then) -> Int, "nuni_host_tls_secure";
    /// Compresses bytes as deflate (0), zlib (1) or gzip (2) (runtime/src/compress.c).
    HostDeflateWhole: "Host.deflateWhole" (Int, String) -> String, "nuni_deflate_whole";
    /// Gets back at most so many bytes, or none: `HostPackProblem` says why.
    HostDeflateBack: "Host.deflateBack" (Int, Int, String) -> String, "nuni_inflate_whole";
    /// The state of a stream that compresses (1) or decompresses (0).
    HostDeflateOpen: "Host.deflateOpen" (Int, Int) -> Int, "nuni_deflate_open";
    /// The CRC-32 of bytes that come after others with this one.
    HostDeflateCrc: "Host.deflateCrc" (Int, String) -> Int, "nuni_crc32";
    /// Compresses bytes as zstd.
    HostZstdWhole: "Host.zstdWhole" (String) -> String, "nuni_zstd_whole";
    /// Gets back at most so many bytes, or none.
    HostZstdBack: "Host.zstdBack" (Int, String) -> String, "nuni_unzstd_whole";
    /// The state of a stream for it.
    HostZstdOpen: "Host.zstdOpen" (Int) -> Int, "nuni_zstd_open";
    /// Why nothing was got back: 0 if it was.
    HostPackProblem: "Host.packProblem" (Int) -> Int, "nuni_pack_problem";
    /// What a stream's state makes next of a text from a byte on, which may be the last.
    HostPackStep: "Host.packStep" (Int, String, Int, Int) -> String, "nuni_pack_step";
    /// Where it goes on in the same text; -1 if it is done with it, or less if something is wrong.
    HostPackAt: "Host.packAt" (Int) -> Int, "nuni_pack_at";
    /// Frees the state.
    HostPackClose: "Host.packClose" (Int) -> Int, "nuni_pack_close";
    /// Ends the program.
    HostExit: "Host.exit" (Int) -> Any, "nuni_host_exit";
    /// The program's arguments.
    HostArguments: "Host.arguments" (Int) -> List(String), "nuni_host_arguments";
    /// An environment variable.
    HostVariable: "Host.variable" (String) -> Maybe(String), "nuni_host_variable";
    /// The working directory.
    HostDirectory: "Host.directory" (Int) -> String, "nuni_host_directory";
    /// Milliseconds since 1970.
    HostNow: "Host.now" (Int) -> Int, "nuni_host_now";
    /// Milliseconds since some moment, never going back.
    HostElapsed: "Host.elapsed" (Int) -> Float, "nuni_host_elapsed";
    /// Nothing, of a value the compiler has to think used: for measuring.
    HostUse: "Host.use" (Fn) -> Int, "nuni_host_use";
    /// Random bytes.
    HostRandom: "Host.random" (Int) -> String, "nuni_host_random";
    /// A random Int.
    HostRandomInt: "Host.randomInt" (Int) -> Int, "nuni_host_random_int";
    /// The system's words for an error.
    HostMessage: "Host.message" (Int) -> String, "nuni_host_message";
}

// The two Rust interpreters share the grammar of numbers in strings. The C runtime checks it
// independently. Literal parsing still uses the compiler's own grammar.
impl Prim {
    /// Byte boundaries for String.slice. A byte length as upper bound
    /// reaches the end immediately, including for non-ASCII strings.
    pub fn slice(bytes: &[u8], from: i64, to: i64) -> std::ops::Range<usize> {
        let offset = |i: i64| {
            let starts = || bytes.iter().enumerate().filter(|&(_, b)| b & 0xc0 != 0x80);
            if i < 0 {
                starts().rev().nth((!i) as usize).map_or(0, |(k, _)| k)
            } else if i as usize >= bytes.len() {
                bytes.len()
            } else {
                starts().nth(i as usize).map_or(bytes.len(), |(k, _)| k)
            }
        };
        let start = offset(from);
        start..offset(to).max(start)
    }

    /// What [`Prim::IntHash`] gives, as `nuni_int_hash` in C.
    pub fn hash_int(n: i64) -> i64 {
        let mixed = (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        ((mixed ^ mixed >> 32) << 32) as i64
    }

    /// What [`Prim::FloatHash`] gives, as `nuni_float_hash` in C: `0` and `-0` are equal, and so are all NaNs.
    pub fn hash_float(x: f64) -> i64 {
        let x = if x.is_nan() { f64::NAN } else { x + 0.0 };
        Prim::hash_mix(x.to_bits() as i64, 0)
    }

    /// The order of `Float`, for equality too: that of the numbers, in which `0` is `-0`, and NaN is itself and after them all.
    pub fn order_float(x: f64, y: f64) -> Ordering {
        x.partial_cmp(&y).unwrap_or_else(|| x.is_nan().cmp(&y.is_nan()))
    }

    /// [`Prim::HashMix`], as `nuni_hash_mix` in C: multiplied into 128 bits and folded.
    pub fn hash_mix(a: i64, b: i64) -> i64 {
        let wide = u128::from((a ^ b) as u64) * 0x9e37_79b9_7f4a_7c15;
        (wide as u64 ^ (wide >> 64) as u64) as i64
    }

    /// [`Prim::StrHash`], 8 bytes at a time.
    pub fn hash(s: &[u8]) -> i64 {
        let word = |at: usize, n: usize| {
            let mut bytes = [0; 8];
            bytes[..n].copy_from_slice(&s[at..at + n]);
            i64::from_le_bytes(bytes)
        };
        let n = s.len();
        let (mut h, mut at) = (n as i64 ^ 0x2545_f491_4f6c_dd1d, 0);
        while n - at > 8 {
            h = Prim::hash_mix(h, word(at, 8));
            at += 8;
        }
        let rest = match n {
            8.. => word(n - 8, 8),
            4.. => word(0, 4) << 32 | word(n - 4, 4),
            1.. => word(0, 1) << 16 | word(n / 2, 1) << 8 | word(n - 1, 1),
            0 => 0,
        };
        Prim::hash_mix(Prim::hash_mix(h, rest), 0)
    }

    /// Decode at most four bytes at a valid cursor, without validating the rest again.
    pub fn scalar_at(bytes: &[u8], i: usize) -> char {
        let Some(rest) = bytes.get(i..) else { return char::REPLACEMENT_CHARACTER };
        let len = rest.iter().take(4).skip(1).take_while(|&&b| b & 0xc0 == 0x80).count() + 1;
        rest.get(..len)
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|s| s.chars().next())
            .unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    /// Move back one UTF-8 scalar.
    pub fn previous(bytes: &[u8], i: usize) -> usize {
        bytes.get(..i).and_then(|b| b.iter().rposition(|c| c & 0xc0 != 0x80)).unwrap_or(0)
    }

    /// Clamp a byte cursor and advance past any continuation bytes.
    fn cursor(bytes: &[u8], i: i64) -> usize {
        let mut i = (i.max(0) as usize).min(bytes.len());
        while i < bytes.len() && bytes[i] & 0xc0 == 0x80 {
            i += 1;
        }
        i
    }

    /// Advance across a run of whitespace or non-whitespace.
    pub fn word_scan(bytes: &[u8], i: i64, spaces: bool) -> i64 {
        let mut i = Self::cursor(bytes, i);
        while i < bytes.len() {
            let c = if bytes[i].is_ascii() { bytes[i] as char } else { Self::scalar_at(bytes, i) };
            if Self::space(c) != spaces {
                break;
            }
            i += c.len_utf8();
        }
        i as i64
    }

    /// Byte range between two cursors.
    pub fn piece(bytes: &[u8], start: i64, end: i64) -> std::ops::Range<usize> {
        let start = Self::cursor(bytes, start);
        start..Self::cursor(bytes, end).max(start)
    }

    /// Signed decimal. Overflow is a parse failure, independent of wrapping arithmetic.
    pub fn parse_int(text: &str) -> Option<i64> {
        text.parse().ok()
    }

    /// ECMAScript WhiteSpace and LineTerminator.
    pub fn space(c: char) -> bool {
        c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
    }

    /// The upper case of a character, if that is one character, else itself.
    pub fn upper(c: char) -> char {
        single(c, c.to_uppercase())
    }

    /// The lower case of a character, if that is one character, else itself.
    pub fn lower(c: char) -> char {
        single(c, c.to_lowercase())
    }

    /// `Debug`'s quoting of Char and String values.
    pub fn quoted(s: &str, quote: char) -> String {
        let mut out = String::from(quote);
        for c in s.chars() {
            let escaped = match c {
                '\n' => 'n',
                '\t' => 't',
                '\r' => 'r',
                '\u{b}' => 'v',
                '\0' => '0',
                '\\' => '\\',
                c if c == quote => c,
                _ => {
                    out.push(c);
                    continue;
                }
            };
            out.push('\\');
            out.push(escaped);
        }
        out.push(quote);
        out
    }
}

fn single(c: char, mut mapped: impl Iterator<Item = char>) -> char {
    match (mapped.next(), mapped.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_and_explicit_traps_are_observable() {
        for p in [Prim::DebugLog, Prim::Todo, Prim::ListOutside, Prim::Div, Prim::ModBy, Prim::RemainderBy] {
            assert!(!p.info().pure);
        }
        assert!(Prim::StrPush.info().pure && Prim::DivLiteral.info().pure);
    }

    #[test]
    fn listed_binds_the_element_and_only_writes_consume() {
        let mut core = crate::Core::default();
        let t = &mut core.types;
        let elem = t.intern(Type::String);
        let list = PrimType::Listed.intern(t, &core.known, Some(elem)).unwrap();
        assert_eq!(t[list], Type::Union(UnionId::LIST, [elem].into()));
        assert!(PrimType::Listed.admits(list, t, &core.known));
        assert!(!PrimType::Listed.admits(elem, t, &core.known));
        assert!(!PrimType::Listed.is_var());
        assert!(!Prim::ListLength.consumes());
        assert!(!Prim::ListGet.consumes());
        assert!(Prim::ListSet.consumes());
        assert!(Prim::ListPush.consumes());
        assert!(Prim::ListAppend.consumes());
        assert!(Prim::ListSortInt.consumes());
    }

    #[test]
    fn each_row_is_its_operations_and_its_operands_have_layouts() {
        for (k, info) in PRIMS.iter().enumerate() {
            assert_eq!(info.prim as usize, k, "{info:?}");
            assert_eq!(info.prim.info().prim, info.prim);
            let mut operands = info.operands().into_iter();
            for param in info.params {
                if matches!(param, PrimType::List(_) | PrimType::Listed) {
                    assert_eq!(operands.next(), Some(Some(Layout::Ptr)), "{info:?}");
                    assert_eq!(operands.next(), Some(Some(Layout::Int)), "{info:?}");
                } else {
                    assert_eq!(operands.next(), Some(param.layout()), "{info:?}");
                }
            }
            assert_eq!(operands.next(), None, "{info:?}");
            assert!(!info.params.is_empty(), "{info:?} is resolved at its first parameter");
        }
    }

    #[test]
    fn no_two_operations_share_a_primitive_at_one_type() {
        for (k, a) in PRIMS.iter().enumerate().filter(|(_, a)| !a.name.is_empty()) {
            for b in &PRIMS[k + 1..] {
                let overlap =
                    a.params[0] == b.params[0] || a.params[0].is_var() && b.params[0].is_var();
                assert!(a.name != b.name || !overlap, "{a:?} and {b:?}");
            }
        }
    }
}
