//! Measurements over the corpus: `bench parse` (the parser's speed on every included module)
//! and `bench oracle-phases` (the oracle phase profile). Logged, not gated.

use std::time::Duration;

use super::stage::Home;
use super::{Corpus, fetch, module_paths};

impl Corpus {
    /// `bench parse`: every included module loaded into memory first, then lexed and parsed on
    /// one thread (file-local interning included), `runs` times; reports the median run's
    /// totals over total time, and the lexer's share (architecture D4's rule).
    pub fn bench_parse(&self, runs: usize) -> Result<String, String> {
        use std::time::{Duration, Instant};
        let mut inputs = Vec::new();
        for m in self.members()? {
            let name = std::fs::read_to_string(m.dir.join("elm.json"))
                .ok()
                .and_then(|t| nuni_elm_project::parse_elm_json(&t).ok())
                .and_then(|e| e.name)
                .unwrap_or_else(|| "app".to_owned());
            let opts = nuni_driver::parse_options(&name);
            for p in &m.modules {
                let bytes = std::fs::read(m.dir.join(p)).map_err(|e| format!("{p}: {e}"))?;
                inputs
                    .push((nuni_syntax::SourceText::new(bytes).map_err(|e| e.to_string())?, opts));
            }
        }
        let bytes: usize = inputs.iter().map(|(t, _)| t.bytes().len()).sum();
        let lines: usize =
            inputs.iter().map(|(t, _)| t.bytes().iter().filter(|&&b| b == b'\n').count()).sum();
        let file = nuni_base::FileId(0);
        let mut samples: Vec<(Duration, Duration)> = Vec::new();
        for _ in 0..runs.max(1) {
            let (mut lex, mut parse) = (Duration::ZERO, Duration::ZERO);
            for (text, opts) in &inputs {
                let t0 = Instant::now();
                let lexed = nuni_syntax::lex(text, file);
                let t1 = Instant::now();
                let (tree, _) = nuni_syntax::parse(lexed, file, *opts);
                let t2 = Instant::now();
                std::hint::black_box(&tree);
                lex += t1 - t0;
                parse += t2 - t1;
            }
            samples.push((lex, parse));
        }
        samples.sort_by_key(|(l, p)| *l + *p);
        let (lex, parse) = samples[samples.len() / 2];
        let total = (lex + parse).as_secs_f64();
        Ok(format!(
            "bench parse: {} modules, {lines} lines, {:.1} MB; median of {runs} runs: lex {:.3} s + parse {:.3} s = {total:.3} s\n  {:.2}M lines/s, {:.1} MB/s; lexing is {:.1}% of lex+parse\n",
            inputs.len(),
            bytes as f64 / 1e6,
            lex.as_secs_f64(),
            parse.as_secs_f64(),
            lines as f64 / total / 1e6,
            bytes as f64 / total / 1e6,
            100.0 * lex.as_secs_f64() / total,
        ))
    }
}

impl Corpus {
    /// The oracle phase profile (milestone 2 plan): for each member `key`, the wall time of a
    /// full build, of a rebuild (`elm-stuff` kept), and of a full build where every module
    /// ends in a parse error. Logged, not gated.
    pub fn phase_profile(&self, keys: &[String]) -> Result<String, String> {
        let m = self.load()?;
        let meta = self.meta();
        let registry_dat = self.registry_dat(&m)?;
        let mut out = String::new();
        for k in keys {
            let e = m.packages.get(k).ok_or_else(|| format!("{k}: not in the manifest"))?;
            let dir = self.member_dir(k, e);
            let mut modules = module_paths(&dir)?;
            modules.sort();
            let name = format!("profile-{}", k.replace(['/', '@'], "_"));
            let home = Home::create(
                &self.cache.join("homes"),
                &self.cache,
                &self.cache.join("artifacts"),
                &registry_dat,
                &name,
                self.staged(&meta, &e.deps)?,
            )?;
            let timeout = Duration::from_secs(1800);
            let mut times = Vec::new();
            for (variant, broken) in [("full", false), ("parse-error", true)] {
                let work = self.cache.join("profile").join(&name).join(variant);
                let _ = std::fs::remove_dir_all(&work);
                for p in modules.iter().map(String::as_str).chain(["elm.json"]) {
                    let mut b = std::fs::read(dir.join(p)).map_err(|e| format!("{p}: {e}"))?;
                    if broken && p != "elm.json" {
                        b.extend_from_slice(b"\n)\n");
                    }
                    fetch::write_atomic(&work.join(p), &b)?;
                }
                // The time, and what Elm said: `ok`, or the report's type and title.
                let run = || {
                    self.oracle
                        .timed_in_place(&work, &home.dir, &modules, timeout)
                        .map(|(t, o)| {
                            let r = &o.report;
                            let what = match r.get("type").and_then(|t| t.as_str()) {
                                None => "ok".to_owned(),
                                Some("compile-errors") => format!(
                                    "{} modules with errors",
                                    r["errors"].as_array().map_or(0, Vec::len)
                                ),
                                Some(t) => format!("{t}: {}", r["title"].as_str().unwrap_or("")),
                            };
                            (t, what)
                        })
                        .map_err(|e| e.to_string())
                };
                times.push((variant, run()?));
                if !broken {
                    times.push(("rebuild", run()?));
                }
                let _ = std::fs::remove_dir_all(&work);
            }
            out.push_str(&format!("{k} ({} modules):", modules.len()));
            for (what, (t, said)) in times {
                out.push_str(&format!(" {what} {:.2} s ({said});", t.as_secs_f64()));
            }
            out.push('\n');
        }
        Ok(out)
    }
}
