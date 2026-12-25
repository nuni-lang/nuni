//! Format all repository modules and the bank's seeded programs.

use std::path::Path;

use elmx_suite::bank::Generator;

#[path = "common/format.rs"]
mod format;
use format::check;

fn visit(dir: &Path, total: &mut usize, clean: &mut usize) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            if !matches!(entry.file_name().to_str(), Some("target" | ".git")) {
                visit(&path, total, clean);
            }
        } else if path.extension().is_some_and(|ext| ext == "elm") {
            *total += 1;
            *clean +=
                usize::from(check(&path.display().to_string(), std::fs::read(&path).unwrap()));
        }
    }
}

#[test]
fn repository() {
    elmx_base::on_big_stack(|| {
        let (mut total, mut clean) = (0, 0);
        visit(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."), &mut total, &mut clean);
        eprintln!("{clean} of {total} modules parsed");
        assert!(clean > 2000);
    });
}

#[test]
fn generated() {
    elmx_base::on_big_stack(|| {
        let (mut total, mut clean) = (0, 0);
        for generator in Generator::ALL {
            for i in 0..200 {
                for (path, src) in generator.program(42, i).modules {
                    total += 1;
                    clean +=
                        usize::from(check(&format!("{generator:?} {i} {path}"), src.into_bytes()));
                }
            }
        }
        eprintln!("{clean} of {total} generated modules parsed");
        assert!(clean >= 800);
    });
}

#[test]
fn long_chains() {
    elmx_base::on_big_stack(|| {
        for (shape, size) in elmx_suite::backend::ADVERSARIAL {
            let (src, _) = shape.program(size);
            assert!(check(&format!("{shape:?}"), src.into_bytes()));
        }
    });
}
