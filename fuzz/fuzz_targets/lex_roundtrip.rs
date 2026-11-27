//! I1: the tokens tile any input exactly (each non-empty, in order, the sentinel equal to the
//! length), and the significant view indexes real, non-trivia tokens.
#![no_main]

use libfuzzer_sys::fuzz_target;
use nuni_base::FileId;
use nuni_syntax::{SourceText, lex};

fuzz_target!(|data: &[u8]| {
    let data = data.to_vec();
    nuni_base::on_big_stack(move || {
        let text = SourceText::new(data).expect("fuzz inputs are small");
        let lexed = lex(&text, FileId(0));
        let t = &lexed.tokens;
        t.verify(text.len()).expect("I1");
        let rebuilt: Vec<u8> = (0..t.len() as u32)
            .flat_map(|i| {
                let (s, e) = t.range(i);
                text.bytes()[s as usize..e as usize].to_vec()
            })
            .collect();
        assert_eq!(rebuilt, text.bytes(), "the tokens reproduce the input");
        for (k, &i) in t.sig.iter().enumerate() {
            assert!(!t.kind[i as usize].is_trivia());
            assert_eq!(t.kind[i as usize], t.sig_kind[k]);
        }
    });
});
