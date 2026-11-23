//! I4: the SIMD lexer and its scalar twin produce exactly the same lexing.
#![no_main]

use libfuzzer_sys::fuzz_target;
use nuni_base::FileId;
use nuni_syntax::{SourceText, lex, lex_scalar};

fuzz_target!(|data: &[u8]| {
    let data = data.to_vec();
    nuni_base::on_big_stack(move || {
        let text = SourceText::new(data).expect("fuzz inputs are small");
        lex(&text, FileId(0)).same_as(&lex_scalar(&text, FileId(0))).expect("I4");
    });
});
