fn main() {
    let mut array = Vec::new();
    for n in (1..=2_000_000i64).rev() {
        array.push(n);
    }
    for i in (0..array.len()).step_by(3) {
        array[i] = i as i64 * 7;
    }
    println!("{}", array.iter().sum::<i64>());
}
