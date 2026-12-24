fn main() {
    let strings: Vec<String> = (1..=1_000_000).map(|n: i64| n.to_string()).collect();
    let joined = strings.join(",");
    let pieces: Vec<String> = joined.split(',').map(str::to_owned).collect();
    println!("{}", pieces.iter().map(|s| s.chars().count()).sum::<usize>());
}
