struct Point { x: f64, y: f64, dx: f64, dy: f64 }
fn main() {
    let mut ps: Vec<Point> =
        (1..=100000i64).map(|i| Point { x: i as f64, y: 0.0, dx: 1.0, dy: (i % 7) as f64 }).collect();
    for _ in 0..100 { for p in &mut ps { p.x += p.dx; p.y += p.dy; } }
    println!("{}", ps.iter().fold(0.0, |acc, p| acc + p.x + p.y));
}
