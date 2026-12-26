// A new Vec per stage, as the nuni program makes a new list per stage.
fn step(round: i64) -> i64 {
    let a: Vec<i64> = (1..=1_000_000).collect();
    let b: Vec<i64> = a.iter().map(|n| n * 3 + round).collect();
    let c: Vec<i64> = b.into_iter().filter(|n| n % 2 == 0).collect();
    std::hint::black_box(&c).iter().sum()
}
fn main() { println!("{}", (1..=20).map(step).sum::<i64>()); }
