struct State { a: i64, b: i64, c: i64, steps: i64 }
fn main() {
    let mut s = State { a: 0, b: 1, c: 0, steps: 0 };
    let mut n = std::hint::black_box(50_000_000i64);
    while n != 0 {
        s = State { a: s.b, b: (s.a + s.b).rem_euclid(1000003), c: s.c + n.rem_euclid(3), steps: s.steps + 1 };
        n -= 1;
    }
    println!("{} {} {} {}", s.a, s.b, s.c, s.steps);
}
