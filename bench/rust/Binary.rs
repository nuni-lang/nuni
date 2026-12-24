struct Node { a: Option<Box<Node>>, b: Option<Box<Node>> }
fn make(d: u32) -> Box<Node> {
    if d == 0 { Box::new(Node { a: None, b: None }) } else { Box::new(Node { a: Some(make(d - 1)), b: Some(make(d - 1)) }) }
}
fn count(n: &Node) -> i64 { 1 + n.a.as_ref().map_or(0, |a| count(a)) + n.b.as_ref().map_or(0, |b| count(b)) }
fn main() { println!("{}", (0..100).map(|_| count(&make(16))).sum::<i64>()); }
