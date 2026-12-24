fn main() {
    let mut text = String::new();
    for n in (1..=2_000_000).rev() {
        text.push_str(":");
        text.push_str(if n % 2 == 0 { "apple" } else { "pear" });
    }
    println!("{}", text.chars().count());
}
