//! Whether one normalized type is an instance of another: the stripped corpus's independent
//! check on the definitions Elm's types cannot judge (the `ill-typed-recursive-group` rule).
//! An annotation Elm accepted on the pristine sources must be an instance of the principal
//! type elmx infers once annotations are stripped; a type more specific than the annotation
//! means elmx lost generality (which recheck, judging elmx's types against its own rules,
//! cannot see).

use std::collections::HashMap;

use crate::normtype::{Class, NType, NVar};

/// Whether `specific` is `general` with its variables replaced (consistently; a constrained
/// variable only by what its class admits, an extension variable by the extra fields).
pub fn is_instance(general: &NType, specific: &NType) -> bool {
    Matcher::default().go(general, specific)
}

/// [`is_instance`], with the first pair that does not match when it is not one.
pub fn mismatch(general: &NType, specific: &NType) -> Option<String> {
    let mut m = Matcher::default();
    if m.go(general, specific) { None } else { m.first.or_else(|| Some("(the whole type)".into())) }
}

#[derive(Default)]
struct Matcher {
    subst: HashMap<NVar, NType>,
    /// The innermost pair that failed first.
    first: Option<String>,
}

impl Matcher {
    fn go(&mut self, g: &NType, s: &NType) -> bool {
        let ok = self.go_here(g, s);
        if !ok && self.first.is_none() {
            self.first = Some(match g {
                NType::Var(v) => match self.subst.get(v) {
                    Some(t) => format!("{g} (already {t}) against {s}"),
                    None => format!("{g} against {s}"),
                },
                _ => format!("{g} against {s}"),
            });
        }
        ok
    }

    fn go_here(&mut self, g: &NType, s: &NType) -> bool {
        match (g, s) {
            (NType::Var(v), _) => self.bind(*v, s),
            (NType::Con(a, xs), NType::Con(b, ys)) => {
                a == b && xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.go(x, y))
            }
            (NType::Fn(a, b), NType::Fn(c, d)) => self.go(a, c) && self.go(b, d),
            (NType::Unit, NType::Unit) => true,
            (NType::Tuple(xs), NType::Tuple(ys)) => {
                xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.go(x, y))
            }
            (NType::Record(ge, gf), NType::Record(se, sf)) => {
                // Every general field in the specific record; the rest of it fills `ge`.
                let mut extra = Vec::new();
                let mut k = 0;
                for (name, t) in sf {
                    if gf.get(k).is_some_and(|(n, _)| n == name) {
                        if !self.go(&gf[k].1.clone(), t) {
                            return false;
                        }
                        k += 1;
                    } else {
                        extra.push((name.clone(), t.clone()));
                    }
                }
                if k != gf.len() {
                    return false;
                }
                match (ge, se) {
                    (None, _) => extra.is_empty() && se.is_none(),
                    // `{ v | }` with no fields is `v` itself.
                    (Some(r), Some(v)) if extra.is_empty() => self.bind(*r, &NType::Var(*v)),
                    (Some(r), _) => self.bind(*r, &NType::Record(*se, extra)),
                }
            }
            _ => false,
        }
    }

    fn bind(&mut self, v: NVar, s: &NType) -> bool {
        if let Some(t) = self.subst.get(&v) {
            return t == s;
        }
        if !admits(v.class, s) {
            return false;
        }
        self.subst.insert(v, s.clone());
        true
    }
}

/// Whether a variable of `class` may stand for `t` (`types.class`; a variable of the specific
/// side stands for itself, admitted when its class is at least as narrow).
fn admits(class: Option<Class>, t: &NType) -> bool {
    let Some(class) = class else { return true };
    let con = |t: &NType| match t {
        NType::Con(n, xs) => Some((n.rsplit(':').next().unwrap_or(n).to_owned(), xs.clone())),
        _ => None,
    };
    match (class, t) {
        (_, NType::Var(w)) => match (class, w.class) {
            (c, Some(d)) if c == d => true,
            (Class::Comparable, Some(Class::Number | Class::CompAppend)) => true,
            (Class::Appendable, Some(Class::CompAppend)) => true,
            _ => false,
        },
        (Class::Number, t) => {
            matches!(con(t), Some((n, xs)) if xs.is_empty() && (n == "Basics.Int" || n == "Basics.Float"))
        }
        (Class::Comparable, NType::Tuple(xs)) => {
            xs.iter().all(|x| admits(Some(Class::Comparable), x))
        }
        (Class::Comparable, t) => match con(t) {
            Some((n, xs)) if xs.is_empty() => {
                ["Basics.Int", "Basics.Float", "Char.Char", "String.String"].contains(&n.as_str())
            }
            Some((n, xs)) if n == "List.List" => admits(Some(Class::Comparable), &xs[0]),
            _ => false,
        },
        (Class::Appendable, t) => {
            matches!(con(t), Some((n, xs)) if (n == "String.String" && xs.is_empty()) || n == "List.List")
        }
        (Class::CompAppend, t) => match con(t) {
            Some((n, xs)) if n == "String.String" && xs.is_empty() => true,
            Some((n, xs)) if n == "List.List" => admits(Some(Class::Comparable), &xs[0]),
            _ => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::is_instance;
    use crate::normtype::parse;

    fn inst(g: &str, s: &str) -> bool {
        is_instance(&parse(g).unwrap(), &parse(s).unwrap())
    }

    #[test]
    fn instances_bind_variables_consistently() {
        assert!(inst("t0 -> t0", "elm/core:Basics.Int -> elm/core:Basics.Int"));
        assert!(!inst("t0 -> t0", "elm/core:Basics.Int -> elm/core:String.String"));
        assert!(inst("t0 -> t1", "t0 -> t0"));
        // A type more specific than the annotation is not general enough.
        assert!(!inst("t0 -> t0", "t0 -> t1"));
        assert!(inst("number0", "elm/core:Basics.Float"));
        assert!(!inst("number0", "elm/core:String.String"));
        assert!(inst("comparable0", "elm/core:List.List elm/core:Char.Char"));
        assert!(inst("comparable0", "number0"));
        assert!(!inst("number0", "t0"));
    }

    #[test]
    fn records_fill_their_extension_with_the_extra_fields() {
        let i = "elm/core:Basics.Int";
        // The extension stands for the extra fields, not the whole record.
        assert!(!inst(
            &format!("{{ t0 | a : {i} }} -> t0"),
            &format!("{{ a : {i}, b : {i} }} -> {{ a : {i}, b : {i} }}")
        ));
        assert!(inst(
            &format!("{{ t0 | a : {i} }} -> {i}"),
            &format!("{{ a : {i}, b : {i} }} -> {i}")
        ));
        assert!(inst(&format!("{{ t0 | a : {i} }} -> {i}"), &format!("{{ t1 | a : {i} }} -> {i}")));
        assert!(!inst(&format!("{{ a : {i} }} -> {i}"), &format!("{{ a : {i}, b : {i} }} -> {i}")));
        // An extension met as a plain variable first, then as an empty extension.
        assert!(inst(&format!("t0 -> {{ t0 | a : {i} }}"), &format!("t0 -> {{ t0 | a : {i} }}")));
        assert!(!inst(
            &format!("{{ t0 | a : {i}, b : {i} }} -> {i}"),
            &format!("{{ a : {i} }} -> {i}")
        ));
    }
}
