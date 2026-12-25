fn safe(q: i64, queens: &[i64]) -> bool {
    queens.iter().rev().zip(1..).all(|(&p, d)| q != p && q != p + d && q != p - d)
}
fn solve(size: i64, row: i64) -> Vec<Vec<i64>> {
    if row == 0 { return vec![vec![]]; }
    let mut out = Vec::new();
    for qs in solve(size, row - 1) {
        for q in 1..=size { if safe(q, &qs) { let mut n = qs.clone(); n.push(q); out.push(n); } }
    }
    out
}
fn main() { println!("{}", solve(11, 11).len()); }
