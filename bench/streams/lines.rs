use std::io::*;
fn main(){let mut r=BufReader::with_capacity(65536,stdin().lock());let mut l=String::new();let mut s=0i64;
loop{l.clear();if r.read_line(&mut l).unwrap()==0{break}let t=l.trim_end_matches('\n');let mut p=t.split(',');
if let(Some(_),Some(n),Some(v),Some(_),None)=(p.next(),p.next(),p.next(),p.next(),p.next()){if n=="carol"{if let Ok(v)=v.parse::<i64>(){let v=v*2;if v>1000{s+=v}}}}}println!("{s}")}
