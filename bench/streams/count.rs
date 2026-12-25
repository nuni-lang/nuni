use std::io::{self, BufRead, BufReader};

fn main() -> io::Result<()> {
    let mut input = BufReader::with_capacity(65536, io::stdin().lock());
    let mut line = String::new();
    let mut total = 0;
    while input.read_line(&mut line)? != 0 {
        total += line.trim_end_matches(['\r', '\n']).chars().count();
        line.clear();
    }
    println!("{total}");
    Ok(())
}
