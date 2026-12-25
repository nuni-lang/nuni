//! Float conversions for `String.fromFloat`, `String.toFloat` and source literals.
//!
//! A finite value is written with the shortest digits that read back to it, the nearest such
//! when several are as short, and of two as near the one whose last digit is even (Steele and
//! White, "How to Print Floating-Point Numbers Accurately", PLDI 1990; the tie as in Gay,
//! "Correctly Rounded Binary-Decimal and Decimal-Binary Conversions", 1990). They are found
//! by search ([`shortest`]) on correctly rounded formatting and reading, which the runtime's C
//! does the same way with its C library's; both interpreters use this one definition.

/// Both zeros print as `0`. Use decimal notation for 10^-6 ≤ |x| < 10^21
/// and a signed exponent elsewhere. Omit the decimal point for whole mantissas.
pub fn to_text(x: f64) -> String {
    if x == 0.0 {
        return "0".to_owned();
    }
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if x.is_infinite() {
        return if x.is_sign_negative() { "-Infinity" } else { "Infinity" }.to_owned();
    }
    let (digits, exponent) = shortest(x.abs());
    let mut text = place(digits.trim_end_matches('0'), exponent);
    if x.is_sign_negative() {
        text.insert(0, '-');
    }
    text
}

/// The shortest digits that read back to `a`, finite and not negative, the nearest such, of
/// two as near the even: `d₁d₂…dₙ` and the exponent `e` of `d₁.d₂…dₙ × 10^e`. For each count
/// of digits from one, the nearest digits are the correctly rounded ones (ties to even); when
/// they do not read back, the nearest on `a`'s other side may, where `a`'s rounding interval
/// is wider (above a power of two). Seventeen digits always read back.
fn shortest(a: f64) -> (String, i32) {
    for p in 1..=17 {
        let rounded = format!("{:.*e}", p - 1, a);
        let (mantissa, exponent) = rounded.split_once('e').expect("an exponent");
        let mut digits: Vec<u8> = mantissa.bytes().filter(|&c| c != b'.').collect();
        let mut exponent: i32 = exponent.parse().expect("an integer exponent");
        let nearest: f64 = rounded.parse().expect("a number");
        if nearest != a && p < 17 {
            step(&mut digits, &mut exponent, nearest < a);
            if read(&digits, exponent) != a {
                continue;
            }
        }
        return (String::from_utf8(digits).expect("digits"), exponent);
    }
    unreachable!("seventeen digits read back")
}

/// The digits after `digits` × 10^`exponent` with as many digits, up or down: `9.99e4` up is
/// `1.00e5`, `1.00e5` down is `9.99e4`.
fn step(digits: &mut [u8], exponent: &mut i32, up: bool) {
    let (last, wrapped) = if up { (b'9', b'0') } else { (b'0', b'9') };
    let mut i = digits.len() - 1;
    while i > 0 && digits[i] == last {
        digits[i] = wrapped;
        i -= 1;
    }
    match (up, digits[i]) {
        (true, b'9') => (digits[0], *exponent) = (b'1', *exponent + 1),
        (false, b'1') if i == 0 => (digits[0], *exponent) = (b'9', *exponent - 1),
        (true, _) => digits[i] += 1,
        (false, _) => digits[i] -= 1,
    }
}

/// The value of `d₁.d₂…dₙ × 10^exponent`, read.
fn read(digits: &[u8], exponent: i32) -> f64 {
    let (first, rest) = digits.split_at(1);
    let text = format!("{}.{}e{exponent}", first[0] as char, std::str::from_utf8(rest).unwrap());
    text.parse().expect("a number")
}

/// The number `d₁.d₂…dₙ × 10^exponent` of `digits`, `d₁` nonzero unless it is the only one,
/// in decimal or exponent form.
fn place(digits: &str, exponent: i32) -> String {
    if !(-6..21).contains(&exponent) {
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        return format!("{first}{point}{rest}e{exponent:+}");
    }
    if exponent < 0 {
        let zeros = "0".repeat((-exponent - 1) as usize);
        return format!("0.{zeros}{digits}");
    }
    let whole = exponent as usize + 1;
    if digits.len() <= whole {
        format!("{digits}{}", "0".repeat(whole - digits.len()))
    } else {
        format!("{}.{}", &digits[..whole], &digits[whole..])
    }
}

/// Read signed decimals with optional exponents and the library's non-finite
/// spellings. Decimal overflow rounds to infinity. Whitespace is invalid.
pub fn from_text(text: &str) -> Option<f64> {
    match text {
        "NaN" => Some(f64::NAN),
        "Infinity" | "+Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ if text.bytes().all(|c| matches!(c, b'0'..=b'9' | b'e' | b'E' | b'.' | b'+' | b'-')) => {
            text.parse().ok()
        }
        _ => None,
    }
}

/// The bits of the `Float` a literal written `text` denotes: the nearest to its value; none if
/// that is an infinity (a lexical error) or the text is no number.
pub fn literal(text: &[u8]) -> Option<u64> {
    let x: f64 = std::str::from_utf8(text).ok()?.parse().ok()?;
    x.is_finite().then(|| x.to_bits())
}

/// The bits of the `Float` an integer literal of value `n` denotes at type `Float`: the
/// nearest, as `toFloat` gives.
pub fn of_int(n: i64) -> u64 {
    (n as f64).to_bits()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_the_shortest_digits_in_decimal_or_exponent_form() {
        // By hand, from the rule: decimal form for 10^-6 ≤ |x| < 10^21 and zero.
        let cases: &[(f64, &str)] = &[
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (4.0, "4"),
            (0.1, "0.1"),
            (1.0 / 3.0, "0.3333333333333333"),
            (123456.789, "123456.789"),
            (1e-6, "0.000001"),
            (1.5e-6, "0.0000015"),
            (1e-7, "1e-7"),
            (1.5e-7, "1.5e-7"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (-2.5e22, "-2.5e+22"),
            (9007199254740993.0, "9007199254740992"),
            (5e-324, "5e-324"),
            (f64::MAX, "1.7976931348623157e+308"),
            // Two as near: the even.
            (2f64.powi(-25), "2.9802322387695312e-8"),
            (2f64.powi(50) + 0.25, "1125899906842624.2"),
            // Nearer above, where the interval is wider: 2^-24.
            (2f64.powi(-24), "5.960464477539063e-8"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
        ];
        for &(x, want) in cases {
            assert_eq!(to_text(x), want, "{x:?}");
        }
    }

    #[test]
    fn parses_signed_decimals_and_non_finite_values() {
        for (text, want) in [
            ("007", 7.0),
            ("+1", 1.0),
            ("1.", 1.0),
            (".5", 0.5),
            ("-.5E+2", -50.0),
            ("1.5e-7", 1.5e-7),
            ("-0", -0.0),
            ("1e-400", 0.0),
            ("1e400", f64::INFINITY),
            ("-1e400", f64::NEG_INFINITY),
            ("Infinity", f64::INFINITY),
            ("+Infinity", f64::INFINITY),
            ("-Infinity", f64::NEG_INFINITY),
        ] {
            assert_eq!(from_text(text).map(f64::to_bits), Some(want.to_bits()), "{text}");
        }
        assert!(from_text("NaN").is_some_and(f64::is_nan));
        for text in [
            "", "-", "+", ".", "1e", "1e+", "1e+-5", "1e-", "-NaN", "+NaN", "nan", "inf", "0x1",
            "0B11", "0O77", " 1", "1 ", "1_0", "١", "1\0",
        ] {
            assert_eq!(from_text(text), None, "{text:?}");
        }
    }

    #[test]
    fn formatted_values_read_back() {
        let mut rng = nuni_base::rng::SplitMix64::new(7);
        for _ in 0..100_000 {
            let x = f64::from_bits(rng.next_u64());
            let back = from_text(&to_text(x)).expect("a float's text");
            assert!(back == x || x.is_nan() && back.is_nan(), "{x:?}");
        }
    }

    #[test]
    fn a_literal_is_the_nearest_float_and_never_an_infinity() {
        assert_eq!(literal(b"0.1"), Some(0.1f64.to_bits()));
        assert_eq!(literal(b"1e400"), None);
        assert_eq!(literal(b"1e-400"), Some(0));
        assert_eq!(of_int(9007199254740993), 9007199254740992f64.to_bits(), "ties to even");
        assert_eq!(of_int(i64::MAX), 9223372036854775808f64.to_bits());
    }
}
