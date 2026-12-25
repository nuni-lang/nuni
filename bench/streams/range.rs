fn main() {
    let end = std::hint::black_box(100_000_000_i64);
    let total: i64 = (1..=end)
        .map(|x| x * 3)
        .map(|x| x + 1)
        .filter(|x| x % 2 == 0)
        .sum();
    println!("{total}");
}
