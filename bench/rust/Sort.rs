struct Entry { id: i64, score: i64 }

fn main() {
    let mut entries: Vec<_> = (1..=262_144).map(|id| Entry { id, score: id * 7919 % 1024 }).collect();
    entries.sort_by_key(|item| item.score);
    println!("{}", entries.iter().enumerate().map(|(index, item)| (index as i64 + 1) * item.id).sum::<i64>());
}
