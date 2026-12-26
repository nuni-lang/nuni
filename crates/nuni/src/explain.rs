//! `nuni explain`: the page of an error (`docs/errors.md`).

use std::process::ExitCode;

use nuni_base::similar::{did_you_mean, similar};

use super::{Output, USAGE};

const PAGES: &str = include_str!("../../../docs/errors.md");

/// A page: its code, its title and its text.
struct Page<'a> {
    code: &'a str,
    title: &'a str,
    text: &'a str,
}

pub(super) fn command(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    if args.is_empty() || args[0].starts_with('-') {
        return Err(format!("explain: the code of an error or its title\n{USAGE}"));
    }
    let wanted = args.join(" ").to_uppercase();
    let code = wanted.len() == 4 && wanted.bytes().all(|b| b.is_ascii_digit());
    let pages = || {
        PAGES.split("\n## ").skip(1).filter_map(|page| {
            let (head, text) = page.split_once('\n')?;
            let (code, title) = head.split_once(' ')?;
            Some(Page { code, title, text: text.trim() })
        })
    };
    let found = pages().find(|p| p.code == wanted || p.title == wanted);
    // A code that shares a page is named in it.
    let found = found.or_else(|| pages().find(|p| code && covers(p, &wanted)));
    let Some(page) = found else {
        let like = did_you_mean(&similar(&wanted, pages().map(|p| p.title)));
        errln!(
            o,
            "explain: no error is called {wanted}{}",
            like.map(|l| format!(". {l}")).unwrap_or_default()
        );
        return Ok(ExitCode::FAILURE);
    };
    outln!(o, "{} ({})\n", page.title, page.code);
    for line in page.text.lines() {
        match line {
            "```nuni" | "```" => {}
            _ if line.len() > WIDTH => out!(o, "{}", folded(line)),
            _ => outln!(o, "{line}"),
        }
    }
    Ok(ExitCode::SUCCESS)
}

const WIDTH: usize = 88;

/// Whether the text of `page` names `code`, alone or in `9002 to 9006`.
fn covers(page: &Page, code: &str) -> bool {
    let range = page.text.split(" to ").collect::<Vec<_>>();
    let within = range.windows(2).any(|w| {
        let from = w[0].get(w[0].len().saturating_sub(4)..).unwrap_or("");
        let to = w[1].get(..4).unwrap_or("");
        let number = |s: &str| s.parse::<u32>().ok().filter(|_| s.len() == 4);
        match (number(from), number(to), number(code)) {
            (Some(from), Some(to), Some(code)) => (from..=to).contains(&code),
            _ => false,
        }
    });
    within || page.text.contains(code)
}

/// A paragraph in lines of at most [`WIDTH`].
fn folded(text: &str) -> String {
    let (mut out, mut width) = (String::new(), 0);
    for word in text.split(' ') {
        let long = word.chars().count();
        if width > 0 && width + 1 + long > WIDTH {
            out.push('\n');
            width = 0;
        } else if width > 0 {
            out.push(' ');
            width += 1;
        }
        out.push_str(word);
        width += long;
    }
    out.push('\n');
    out
}
