fn row(i: i64) -> Vec<i64> {
    match i % 3 {
        0 => vec![i, i + 1, i + 2],
        1 => vec![i, i + 1, i + 2, i + 3],
        _ => vec![i, i + 1, i + 2, i + 3, i + 4],
    }
}

fn main() {
    let rows: Vec<_> = (1..=100_000).map(row).collect();
    let size: usize = rows.iter().map(Vec::len).sum();
    let total: i64 = rows.iter().flatten().sum();
    println!("{size} {total}");
}
