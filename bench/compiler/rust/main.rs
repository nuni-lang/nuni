mod emit;
mod infer;
mod syntax;

use std::io::{self, Read};
use syntax::Result;

const SCALE: usize = 4000;

fn source() -> String {
    use std::fmt::Write;
    let mut input = String::from(
        "fun id(x) = x;\nfun choose(x) = if true then x else x;\nfun prev0(n) = [\"start\"];\n",
    );
    for i in 1..=SCALE {
        let (a, b, p) = (i % 97, i % 19, i - 1);
        writeln!(
            input,
            r#"fun pair{i}(x) = [x, choose(x)];
fun prev{i}(n) =
  let copy = id in
  let label = copy("row" ++ "{i}") in
  let base = copy({a} + 2 * {b}) in
  let values = base :: pair{i}(n) in
  if n < 1 then label :: prev{p}(0) else prev{i}(n - 1);"#
        )
        .unwrap();
    }
    input
}

fn compile(input: &str) -> Result<String> {
    let mut program = syntax::parse(&syntax::lex(input)?)?;
    syntax::resolve(&mut program, Default::default())?;
    infer::check(&program, Default::default())?;
    for function in &mut program {
        emit::fold(&mut function.body);
    }
    Ok(emit::emit(&program))
}

fn main() {
    let mode = std::env::args().nth(1);
    let input = match mode.as_deref() {
        Some("--source") => return print!("{}", source()),
        Some("--stdin") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            input
        }
        _ => source(),
    };
    match compile(&input) {
        Err(error) => println!("{error}"),
        Ok(code) if matches!(mode.as_deref(), Some("--stdin" | "--emit")) => print!("{code}"),
        Ok(code) => {
            let (mut hash, mut length) = (0u64, 0);
            for ch in code.chars() {
                hash = (31 * hash + ch as u64) % 1_000_000_007;
                length += 1;
            }
            println!("{hash} {length}");
        }
    }
}
