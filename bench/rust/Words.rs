use std::collections::BTreeMap;

fn main() {
    let text = "the quick brown fox jumps over the lazy dog\nthe fox jumps\t".repeat(25_000);
    let words: Vec<_> = text.split_whitespace().collect();
    let mut counts = BTreeMap::new();
    for word in words {
        *counts.entry(word).or_insert(0i64) += 1;
    }
    println!("{}", counts.iter().map(|(word, n)| word.chars().count() as i64 * n * n).sum::<i64>());
}
