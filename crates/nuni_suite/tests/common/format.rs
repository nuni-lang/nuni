//! Formatting preserves the whole walk except whitespace, and reaches a fixed point.

use nuni_base::FileId;
use nuni_syntax::{ParseOptions, SourceText, lex, parse};

pub fn check(label: &str, bytes: Vec<u8>) -> bool {
    let text = SourceText::new(bytes).unwrap();
    for opts in [ParseOptions::default(), ParseOptions { kernel: true, package: true }] {
        let read = |source: &SourceText| parse(lex(source, FileId(0)), FileId(0), opts).0;
        let tree = read(&text);
        let src = text.bytes();
        if !tree.diagnostics.is_empty() {
            assert_eq!(nuni_format::format(&tree, src), src, "{label}");
            continue;
        }
        let after = SourceText::new(nuni_format::format(&tree, src)).unwrap();
        let again = read(&after);
        let out = after.bytes();
        assert!(
            again.diagnostics.is_empty() && nuni_format::equivalent(&tree, src, &again, out),
            "{label}: changed syntax or comment: {:?}\n{}",
            again.diagnostics,
            String::from_utf8_lossy(out)
        );
        let twice = nuni_format::format(&again, out);
        assert!(
            out == twice,
            "{label}: not stable\n{}\n---\n{}",
            String::from_utf8_lossy(out),
            String::from_utf8_lossy(&twice)
        );
        return true;
    }
    false
}
