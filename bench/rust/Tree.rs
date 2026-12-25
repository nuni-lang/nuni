use std::collections::BTreeMap;
fn main() {
    let mut m: BTreeMap<i64, i64> = BTreeMap::new();
    for n in (1..=1_000_000i64).rev() { m.insert((n * 7919).rem_euclid(1000003), n); }
    println!("{}", m.iter().fold(0i64, |acc, (k, v)| (acc + k * v) % 1000000007));
}
