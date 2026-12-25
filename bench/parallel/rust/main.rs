#[path = "../../compiler/rust/emit.rs"]
mod emit;
#[path = "../../compiler/rust/infer.rs"]
mod infer;
#[path = "../../compiler/rust/syntax.rs"]
mod syntax;

use infer::Type::{Arrow, Generic, List};
use rayon::prelude::*;
use std::collections::HashMap;
use std::io::{self, Read};
use std::rc::Rc;

// Closed signatures in the shared table. Only a module's own types need Rc.
#[derive(Clone, Copy)]
enum Signature {
    Identity,
    Wrap,
}

fn compile(file: &str, shared: &HashMap<String, Signature>) -> syntax::Result<String> {
    let (names, source) = file.split_once('\t').unwrap();
    let mut program = syntax::parse(&syntax::lex(source)?)?;
    let mut imports = HashMap::new();
    for name in names.split_whitespace() {
        let a = Rc::new(Generic(0));
        let result = match shared[name] {
            Signature::Identity => a.clone(),
            Signature::Wrap => Rc::new(List(a.clone())),
        };
        imports.insert(name, Arrow(a, result));
    }
    syntax::resolve(&mut program, imports.keys().copied().collect())?;
    infer::check(&program, imports)?;
    for function in &mut program {
        emit::fold(&mut function.body);
    }
    Ok(emit::emit(&program))
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mut shared = HashMap::new();
    for i in 0..4096 {
        shared.insert(format!("id{i}"), Signature::Identity);
        shared.insert(format!("wrap{i}"), Signature::Wrap);
    }
    let files: Vec<_> = input.split("\n\n").collect();
    let code: Vec<_> = files.par_iter().map(|file| compile(file, &shared).unwrap()).collect();
    print!("{}", code.concat());
}
