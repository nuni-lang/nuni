fn eval(text: &str) -> i64 {
    let (mut total, mut product, mut number) = (0i64, 1i64, 0i64);
    for c in text.chars() {
        match c {
            '+' => { total = (total + product * number) % 1000003; product = 1; number = 0; }
            '*' => { product = product * number % 1000003; number = 0; }
            c if c.is_ascii_digit() => number = number * 10 + (c as i64 - 48),
            _ => {}
        }
    }
    total + product * number
}
fn main() {
    let text = "12 * 34 + 5 * 6 * 7 + 89 + ".repeat(200000);
    println!("{}", (0..5).map(|_| eval(std::hint::black_box(&text))).sum::<i64>());
}
