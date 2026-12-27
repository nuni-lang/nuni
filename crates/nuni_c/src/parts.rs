//! Low printed as C in parts, each compiled on its own and kept while its text stays the same:
//! development builds, where little of a program changes between two of them.
//!
//! A part has the functions of one source module, or some of a large one's. What a part says does
//! not depend on what else the program holds: a function is named by where it comes from and its
//! layouts, a string or a constant by its content, and a part declares just what it uses. One
//! more part has the data, the top-level values and the start. The runtime is compiled apart from
//! programs ([`Runtime`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use nuni_base::hash::{FxHashMap as HashMap, hash_bytes};
use nuni_base::{Interner, NO_NAME, Symbol};
use nuni_low::{Func, FuncId, Low};

use crate::c::{Closed, Emitter, Uses};

/// The header parts include, by the name they include it by.
pub const HEADER: &str = "nuni_runtime.h";

/// About how much C a part has: a module with more is several.
const PART_BYTES: usize = 48 << 10;

/// The runtime, for programs in parts.
pub struct Runtime {
    /// What parts see of it: its types, inline functions and declarations.
    pub header: String,
    /// All of it, as a translation unit.
    pub source: String,
    /// The parts it has that not all have.
    pub uses: Uses,
}

/// A program in parts.
#[derive(Debug)]
pub struct Parts {
    /// The parts of the runtime it needs that not all do.
    pub uses: Uses,
    /// The translation units.
    pub units: Vec<String>,
}

/// `low` in parts; `names` resolves the source names C names carry.
pub fn parts(low: &Low, names: &Interner) -> Parts {
    let mut e = Emitter::new(low, names, "");
    e.ids.funcs = functions(low, names);
    e.ids.globals = low.globals.iter().map(|g| e.ids.funcs[g.init].clone()).collect();
    e.ids.strings = distinct((0..low.strings.len()).map(|k| {
        let bytes = low.strings.get(nuni_core::StrId(k as u32));
        format!("{:x}", hash_bytes(bytes))
    }));

    // What each name stands for, for the parts that use it.
    let mut known: HashMap<String, String> = HashMap::default();
    let mut data = String::new();
    // A constant's fields are constants before it, so their names are known.
    e.ids.consts.clear();
    let mut used: HashMap<String, u32> = HashMap::default();
    for c in low.consts.iter() {
        let words = e.constant(c);
        let id = again(&mut used, format!("{:x}", hash_bytes(words.as_bytes())));
        known.insert(format!("nu_d{id}"), format!("extern nuni_w nu_d{id}[];\n"));
        writeln!(data, "nuni_w nu_d{id}[] = {{{words}}};").unwrap();
        e.ids.consts.push(format!("nu_d{id}"));
    }
    for k in 0..low.strings.len() {
        e.string(k);
        let id = &e.ids.strings[k];
        known.insert(format!("nu_s{id}"), format!("extern nuni_w nu_s{id}[];\n"));
    }
    let strings = std::mem::take(&mut e.out);
    let mut values = String::new();
    for (k, _) in low.globals.iter_enumerated() {
        let (name, value) = (e.global_name(k), e.global(k));
        known.insert(name, format!("extern {value};\n"));
        writeln!(values, "{value};").unwrap();
    }

    // Each function's C, by module and by name.
    let mut modules: BTreeMap<(String, String, String), Vec<(FuncId, String)>> = BTreeMap::new();
    for (g, f) in low.funcs.iter_enumerated() {
        let id = &e.ids.funcs[g];
        known.insert(e.func_name(g), format!("{};\n", e.signature(g)));
        if f.ret.len() > 1 {
            known.entry(e.results(f)).or_insert_with(|| e.results_struct(f));
        }
        if e.closed[g] != Closed::No {
            let wrapper = e.wrapper_name(g);
            known.insert(wrapper.clone(), format!("nuni_w {wrapper}(nuni_w, const nuni_w *);\n"));
            known.insert(format!("nu_i{id}"), format!("extern const nuni_info nu_i{id};\n"));
            known.insert(format!("nu_k{id}"), format!("extern nuni_static_closure nu_k{id};\n"));
        }
    }
    for (g, f) in low.funcs.iter_enumerated() {
        // A group of functions is with its first.
        let mut home = f;
        match e.circle[g] {
            Some(k) if e.circles[k][0] == g => e.circle(k),
            Some(k) => home = &low.funcs[e.circles[k][0]],
            None => e.func(g),
        }
        if e.closed[g] != Closed::No {
            e.wrapper(g);
            e.closure(g);
        }
        let home = home.site.home;
        let name = |s| text(names, s).to_owned();
        let home = (name(home.author), name(home.project), name(home.module));
        modules.entry(home).or_default().push((g, std::mem::take(&mut e.out)));
    }

    let mut units = Vec::new();
    let unit = |body: String, data: bool| {
        let mut declared = BTreeSet::new();
        let mut wanted: Vec<&str> = vec![&body];
        while let Some(text) = wanted.pop() {
            for name in idents(text) {
                if let Some((name, line)) = known.get_key_value(name)
                    && declared.insert((!name.starts_with("nu_r"), name, line))
                {
                    wanted.push(line);
                }
            }
        }
        // The types first. Strings and constants have a type each, which others do not see: the
        // part that defines them does so before their use.
        let own = |name: &str| data && (name.starts_with("nu_s") || name.starts_with("nu_d"));
        let lines = declared.iter().filter(|d| !own(d.1)).map(|d| d.2.as_str());
        format!("#include \"{HEADER}\"\n{}{body}", lines.collect::<String>())
    };
    for functions in modules.into_values() {
        let size: usize = functions.iter().map(|f| f.1.len()).sum();
        // A power of two, so that a function moves only when the module has doubled.
        let count = size.div_ceil(PART_BYTES).next_power_of_two();
        let mut split: Vec<BTreeMap<&str, &str>> = vec![BTreeMap::new(); count];
        for (g, text) in &functions {
            let id = e.ids.funcs[*g].as_str();
            split[hash_bytes(id.as_bytes()) as usize % count].insert(id, text);
        }
        let bodies = split.into_iter().filter(|part| !part.is_empty());
        units.extend(bodies.map(|part| unit(part.into_values().collect(), false)));
    }
    e.header_widths();
    e.start();
    units.push(unit([strings, data, values, e.out].concat(), true));
    Parts { uses: Uses::of(low), units }
}

/// The text of `name`, none for what the compiler made.
fn text(names: &Interner, name: Symbol) -> &str {
    if name == NO_NAME { "" } else { names.resolve(name) }
}

/// A name for each function that stays while the rest of the program changes: its module, its own
/// name and its layouts, and a number among those that are alike in all three.
fn functions(low: &Low, names: &Interner) -> nuni_base::IndexVec<FuncId, String> {
    let shape = |f: &Func| {
        let mut key = String::new();
        for s in [f.site.home.author, f.site.home.project, f.site.home.module, f.site.name] {
            key.push_str(text(names, s));
            key.push('/');
        }
        let params = f.params(nuni_low::BlockId::ENTRY).iter().map(|&v| f.vars[v].layout);
        for l in params.chain(f.ret.iter().copied()) {
            write!(key, "{:?}", low.layouts[l]).unwrap();
        }
        write!(key, "{}", f.captured).unwrap();
        format!("{:x}", hash_bytes(key.as_bytes()))
    };
    distinct(low.funcs.iter().map(shape)).into_iter().collect()
}

/// The keys, those that come again with a number.
fn distinct(keys: impl Iterator<Item = String>) -> Vec<String> {
    let mut used = HashMap::default();
    keys.map(|key| again(&mut used, key)).collect()
}

fn again(used: &mut HashMap<String, u32>, key: String) -> String {
    let n = used.entry(key.clone()).or_insert(0);
    *n += 1;
    if *n == 1 { key } else { format!("{key}_{n}") }
}

/// The program's names in C text, as often as they are there.
fn idents(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("nu_").filter_map(|(at, _)| {
        let part = |b: u8| b == b'_' || b == b'$' || b.is_ascii_alphanumeric() || !b.is_ascii();
        if at > 0 && part(text.as_bytes()[at - 1]) {
            return None;
        }
        let rest = &text[at..];
        let end = rest.bytes().position(|b| !part(b)).unwrap_or(rest.len());
        Some(&rest[..end])
    })
}

/// The runtime for programs in parts, with what `uses` says.
///
/// Its sources are written as part of one translation unit, where every name is `static`. Here
/// other units use its functions and data, so those are not, and the header declares them. A
/// function is a line that begins with `static` and all up to a brace in the first column.
pub fn split_runtime(uses: Uses) -> Runtime {
    let text = uses.runtime();
    let (mut header, mut source) = (String::new(), String::new());
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let own = line.starts_with("NUNI_OWN ");
        let main = line.starts_with("int main(");
        let shared = own || main || line.contains("static ") && !line.starts_with([' ', '#', '/', '\t']);
        if line.starts_with("#include <openssl/") {
            // Large, and only the runtime's own part for it needs it.
            source.push_str(line);
            source.push('\n');
            continue;
        }
        if !shared {
            for out in [&mut header, &mut source] {
                out.push_str(line);
                out.push('\n');
            }
            continue;
        }
        let mut item = line.to_owned();
        // A brace open at the end of a line closes in the first column.
        let mut last = line;
        let ends = |l: &str| l.ends_with(';') || l.ends_with('}') || l.contains("; /*") || l.contains("} /*");
        while !(ends(last) && (last.starts_with('}') || !item.contains("{\n") && !item.ends_with('{'))) {
            last = lines.next().expect("the item's end");
            item.push('\n');
            item.push_str(last);
        }
        item.push('\n');
        if item.starts_with("static inline") || item.contains("always_inline") {
            header.push_str(&item);
            source.push_str(&item);
            continue;
        }
        let item = match own {
            true => item.replacen("NUNI_OWN", "_Thread_local", 1),
            false => item.replacen("static ", "", 1),
        };
        source.push_str(&item);
        // Data is `type name…;` or `type name… = …;`, a function has its arguments first.
        let assigned = item.find(" = ").unwrap_or(item.len());
        let braced = item.find(" {").unwrap_or(item.len());
        let function = item.find('(').is_some_and(|at| at < assigned && at < braced);
        if main {
        } else if function {
            let end = item.find(" {\n").or_else(|| item.find(" { ")).unwrap_or(item.len());
            writeln!(header, "{};", item[..end].trim_end().trim_end_matches(';')).unwrap();
        } else if item.starts_with("const struct {") {
            // Of a type without a name: only its own file uses it.
        } else {
            let end = match braced < assigned {
                // `struct { … } name = …;`
                true => item.rfind("\n}").and_then(|at| Some(at + item[at..].find([';', '='])?)),
                false => item.find([';', '=']),
            };
            writeln!(header, "extern {};", item[..end.expect("its end")].trim_end()).unwrap();
        }
    }
    Runtime { header, source, uses }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_whole() {
        let text = "nu_f1a$List$map(nu_v0, (nuni_w)&nu_s12); xnu_f3; nu_r";
        assert_eq!(idents(text).collect::<Vec<_>>(), ["nu_f1a$List$map", "nu_v0", "nu_s12", "nu_r"]);
    }

    #[test]
    fn the_runtime_shares_its_functions_and_data() {
        for all in [false, true] {
            let runtime = split_runtime(Uses {
                sqlite: all,
                crypto: all,
                tls: all,
                deflate: all,
                zstd: all,
                team: all,
                compute: all,
                udp: all,
            });
            assert!(runtime.header.contains("\nextern int nuni_frozen;\n"));
            assert!(runtime.header.contains("\nvoid nuni_program(void);\n"));
            assert!(!runtime.header.contains("int main("));
            assert!(runtime.source.contains("int main("));
            // Nothing the two would have apart.
            let apart = |l: &&str| l.starts_with("static ") && !l.starts_with("static inline");
            let own: Vec<&str> = runtime.header.lines().filter(apart).collect();
            assert!(own.is_empty(), "{own:?}");
        }
    }
}
