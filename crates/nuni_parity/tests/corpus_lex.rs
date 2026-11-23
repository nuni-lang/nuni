//! The lexer on the whole corpus (milestone 2, checkpoints 2 and 3): I1 and I4 (the SIMD and
//! scalar lexers agree) on every module, and no Syntax diagnostic from the lexer in any module
//! whose syntax the oracle accepted.
//!
//! Needs the fetched and built corpus (`nuni_parity corpus …`); without it the test skips
//! visibly, and `NUNI_REQUIRE_ORACLE=1` turns the skip into a failure.

use nuni_base::{FileId, Phase};
use nuni_parity::corpus::Corpus;

#[test]
fn the_corpus_lexes_and_tiles() {
    let Some(oracle) = nuni_parity::testing::oracle_or_skip(
        nuni_parity::oracle::default_cache_root().expect("a cache root"),
    ) else {
        return;
    };
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let corpus = Corpus { repo, cache: oracle.root.join("corpus"), oracle };
    let members = match corpus.members() {
        Ok(m) if !m.is_empty() && corpus.cache.join("src").exists() => m,
        _ => {
            assert!(!nuni_parity::oracle_required_env(), "NUNI_REQUIRE_ORACLE=1 but no corpus");
            eprintln!("SKIPPED: the corpus is not fetched");
            return;
        }
    };
    let (mut files, mut clean, mut problems) = (0usize, 0usize, Vec::new());
    let mut core_checked = 0usize;
    let (mut simd_time, mut scalar_time, mut bytes_total) =
        (std::time::Duration::ZERO, std::time::Duration::ZERO, 0usize);
    for m in &members {
        let clean_set: std::collections::HashSet<&String> = m.syntax_clean().into_iter().collect();
        for path in &m.modules {
            let bytes = std::fs::read(m.dir.join(path)).expect("a corpus file");
            let text = nuni_syntax::SourceText::new(bytes).expect("under 4 GiB");
            let t0 = std::time::Instant::now();
            let lexed = nuni_syntax::lex(&text, FileId(0));
            simd_time += t0.elapsed();
            let t0 = std::time::Instant::now();
            let scalar = nuni_syntax::lex_scalar(&text, FileId(0));
            scalar_time += t0.elapsed();
            bytes_total += text.bytes().len();
            files += 1;
            if let Err(e) = lexed.tokens.verify(text.bytes().len() as u32) {
                problems.push(format!("{} {path}: I1: {e}", m.key));
            }
            if let Err(e) = lexed.same_as(&scalar) {
                problems.push(format!("{} {path}: I4: {e}", m.key));
            }
            // The parser on every corpus module: I2 (exact reprint) and I3 (a well-formed tree).
            // Expressions beyond milestone 1 are not parsed yet, so diagnostics are not checked.
            let opts = nuni_driver::parse_options(m.key.split('@').next().unwrap_or(""));
            let (tree, _) = nuni_syntax::parse(scalar, FileId(0), opts);
            if tree.print(text.bytes()) != text.bytes() {
                problems.push(format!("{} {path}: I2: the tree does not reprint the file", m.key));
            }
            if let Err(e) = tree.verify() {
                problems.push(format!("{} {path}: I3: {e}", m.key));
            }
            // elm/core's headers (effect modules among them) and infix declarations parse
            // cleanly as a kernel package. (Its effects are checked once expressions parse.)
            if m.key.starts_with("elm/core@") {
                core_checked += 1;
                if let Some(bad) = dirty_header_or_infix(&tree) {
                    problems.push(format!("{} {path}: {bad}", m.key));
                }
                // A wrong kernel flag would parse `infix …` as a value declaration: every line
                // of the source that starts with `infix ` must be an `InfixDecl`.
                let want = text
                    .bytes()
                    .split(|&b| b == b'\n')
                    .filter(|l| l.starts_with(b"infix "))
                    .count();
                let got = tree
                    .children(tree.root())
                    .into_iter()
                    .filter(|&c| tree.node(c).kind == nuni_syntax::SyntaxKind::InfixDecl)
                    .count();
                if want != got {
                    problems.push(format!(
                        "{} {path}: {want} infix lines, {got} InfixDecl nodes",
                        m.key
                    ));
                }
            }
            if clean_set.contains(path) {
                clean += 1;
                if let Some(d) = lexed.diagnostics.iter().find(|d| d.phase == Phase::Syntax) {
                    problems.push(format!(
                        "{} {path}: {} at {}: {}",
                        m.key, d.code.0, d.primary.start, d.message
                    ));
                }
            }
        }
    }
    assert!(core_checked > 10, "elm/core was not checked ({core_checked} modules)");
    eprintln!("lexed {files} corpus modules, {clean} syntax-clean per the oracle");
    eprintln!(
        "{bytes_total} bytes: lex (SIMD scans) {simd_time:?}, lex_scalar {scalar_time:?} (time only meaningful in --release)"
    );
    assert!(files > 10_000, "only {files} corpus modules");
    // Guards against a drifted cache key, which would leave no outcome and check nothing.
    assert!(clean > 10_000, "only {clean} modules have oracle verdicts");
    assert!(
        problems.is_empty(),
        "{} problems, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(10)]
    );
}

/// A problem inside a `ModuleHeader` or `InfixDecl`: an `Error` or `Missing` node, or a
/// diagnostic whose span lies in one.
fn dirty_header_or_infix(tree: &nuni_syntax::SyntaxTree) -> Option<String> {
    use nuni_syntax::SyntaxKind;
    for c in tree.children(tree.root()) {
        let kind = tree.node(c).kind;
        if kind != SyntaxKind::ModuleHeader && kind != SyntaxKind::InfixDecl {
            continue;
        }
        let n = tree.node(c);
        let first = c.0 + 1 - n.subtree_size;
        if (first..c.0).any(|i| {
            matches!(
                tree.node(nuni_syntax::NodeId(i)).kind,
                SyntaxKind::Error | SyntaxKind::Missing
            )
        }) {
            return Some(format!("{kind:?} has an error node"));
        }
        let (s, e) =
            (tree.tokens.start[n.first_token as usize], tree.tokens.start[n.end_token as usize]);
        if let Some(d) =
            tree.diagnostics.iter().find(|d| d.primary.start >= s && d.primary.start < e)
        {
            return Some(format!("{kind:?}: {}", d.message));
        }
    }
    None
}
