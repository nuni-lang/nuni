fn main() {
    let mut xs: Vec<i64> = (0..131_072).map(|i| i * 7919 % 131_072).collect();
    xs.sort();
    let mut hash = 1_i64;
    for _ in 0..32 {
        for &x in &xs {
            hash = hash.wrapping_mul(31).wrapping_add(x);
        }
    }
    println!("{hash}");
}
