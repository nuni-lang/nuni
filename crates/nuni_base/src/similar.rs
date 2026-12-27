//! Names close to one that was not found, for "did you mean".

/// The most names suggested.
const SHOWN: usize = 3;

/// The names among `known` that `name` may be a slip of, the closest first: at most a third of
/// its letters differ, are missing, are extra or are swapped with the next. If there is none, those it may be short for.
pub fn similar<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let wanted: Vec<char> = name.chars().take(64).collect();
    let most = (wanted.len() / 3).max(1);
    // What it may be short for, as `args` for `arguments`: all its letters come there, in this order and from the first.
    let mut short: Vec<&str> = Vec::new();
    let mut close: Vec<(usize, &str)> = known
        .into_iter()
        .inspect(|k| {
            let mut letters = k.chars();
            if wanted.len() > 2 && k.starts_with(wanted[0]) && wanted.iter().all(|&w| letters.any(|c| c == w)) {
                short.push(k);
            }
        })
        .filter(|k| *k != name && k.len().abs_diff(name.len()) <= 4 * most)
        .filter_map(|k| {
            let d = distance(&wanted, &k.chars().take(64).collect::<Vec<_>>());
            // One letter for another says nothing.
            (d <= most && d < wanted.len()).then_some((d, k))
        })
        .collect();
    close.sort_unstable();
    close.dedup();
    if close.is_empty() {
        close = short.into_iter().map(|k| (0, k)).collect();
    }
    let best = close.first().map_or(0, |c| c.0);
    close.into_iter().filter(|c| c.0 <= best + 1).take(SHOWN).map(|c| c.1).collect()
}

/// The edits between two words, a swap of neighbours counting once; a letter's case is free
/// unless nothing else differs.
fn distance(a: &[char], b: &[char]) -> usize {
    let same = |x: char, y: char| x == y || x.to_lowercase().eq(y.to_lowercase());
    let mut before = vec![0; b.len() + 1];
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let change = usize::from(!same(a[i - 1], b[j - 1]));
            row[j] = (last[j] + 1).min(row[j - 1] + 1).min(last[j - 1] + change);
            if i > 1 && j > 1 && same(a[i - 1], b[j - 2]) && same(a[i - 2], b[j - 1]) {
                row[j] = row[j].min(before[j - 2] + 1);
            }
        }
        before = std::mem::replace(&mut last, row);
    }
    last[b.len()].max(usize::from(a != b))
}

/// "did you mean" `names`?
pub fn did_you_mean(names: &[impl AsRef<str>]) -> Option<String> {
    let mut names: Vec<String> = names.iter().map(|n| format!("`{}`", n.as_ref())).collect();
    let last = names.pop()?;
    Some(if names.is_empty() {
        format!("Did you mean {last}?")
    } else {
        format!("Did you mean {} or {last}?", names.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slip_finds_its_name() {
        let known = ["name", "age", "names", "username", "lenght", "toString"];
        assert_eq!(similar("nme", known), ["name"]);
        assert_eq!(similar("nmae", known), ["name"]);
        assert_eq!(similar("length", known), ["lenght"]);
        assert_eq!(similar("tostring", known), ["toString"]);
        assert!(similar("x", ["y", "z"]).is_empty());
        assert_eq!(similar("args", ["arguments", "all", "get"]), ["arguments"]);
        assert_eq!(similar("usrnam", known), ["username"]);
        assert!(similar("sr", ["string"]).is_empty());
        assert!(similar("colour", known).is_empty());
    }

    #[test]
    fn names_are_listed_in_words() {
        assert_eq!(did_you_mean(&[] as &[&str]), None);
        assert_eq!(did_you_mean(&["a"]).unwrap(), "Did you mean `a`?");
        assert_eq!(did_you_mean(&["a", "b", "c"]).unwrap(), "Did you mean `a`, `b` or `c`?");
    }
}
