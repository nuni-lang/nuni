use std::io::*;
fn main(){let r=BufReader::with_capacity(65536,stdin().lock());
let s:i64=r.lines().map(|l|l.unwrap()).filter_map(|t|{let p:Vec<&str>=t.split(',').collect();if p.len()==4&&p[1]=="carol"{p[2].parse::<i64>().ok()}else{None}}).map(|v|v*2).filter(|v|*v>1000).sum();println!("{s}")}
