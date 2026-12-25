//! Lexes and parses files a number of times and prints the time of the best round, on one core and on several:
//! the counterpart of `programs/compiler`'s `parse`.
use std::time::Instant;
fn main() {
    let mut args = std::env::args().skip(1);
    let threads: usize = args.next().unwrap().parse().unwrap();
    let files: Vec<Vec<u8>> = args.map(|p| std::fs::read(p).unwrap()).collect();
    let mut best = f64::MAX;
    let mut nodes = 0;
    for _ in 0..10 {
        let texts: Vec<_> = files.iter().map(|f| nuni_syntax::SourceText::new(f.clone()).unwrap()).collect();
        let begun = Instant::now();
        let next = std::sync::atomic::AtomicUsize::new(0);
        nodes = std::thread::scope(|s| {
            let work = || {
                let mut n = 0;
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(t) = texts.get(i) else { return n };
                    let file = nuni_base::FileId(0);
                    let (tree, _) = nuni_syntax::parse(nuni_syntax::lex(t, file), file, Default::default());
                    n += std::hint::black_box(&tree).tokens.len();
                }
            };
            let all: Vec<_> = (0..threads)
                .map(|_| std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, work).unwrap())
                .collect();
            all.into_iter().map(|h| h.join().unwrap()).sum::<usize>()
        });
        best = best.min(begun.elapsed().as_secs_f64() * 1e3);
    }
    println!("{nodes} tokens, best {best:.2} ms");
}
