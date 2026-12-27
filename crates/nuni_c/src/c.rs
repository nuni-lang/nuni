//! Low printed as C: the runtime, then the program, one
//! translation unit.
//!
//! A Low variable is a C local of its layout's type, `int64_t`, `double` or `nuni_w`, all
//! declared at the top of their function; a block is a label, a jump assigns the target's
//! parameters (through temporaries when there are several, as a self tail call may swap them)
//! and `goto`s it, and a switch is a C `switch` of `goto`s, so C nests no deeper than one
//! switch.
//! A function of several results returns a `struct` of them, one type per sequence of layouts
//! (`nu_r` and a letter each); the caller reads its variables from it.
//! A function a closure is made of gets an info record (its code, arity and which arguments
//! are pointer-like) and a wrapper with the closures' calling convention: the closure, then
//! its arguments as an array of words. Where values are words (an object's
//! fields, a closure's arguments and result), a `double` is held by its bits, never converted
//! ([`to_word`], [`from_word`]); a `Float` constant is written as its bits, so it is exact.
//! String literals, Low's constants and closures that capture nothing are static objects
//! (`rc == 0`); top-level values are made immortal once initialized.
//!
//! Every name derived from the program starts with `nu_` and a kind letter and number, so it
//! is injective and meets no C keyword, libc or runtime (`nuni_`) name; a bounded part of the
//! source name follows, for reading.

use std::fmt::Write;

use nuni_base::NO_NAME;
use nuni_base::hash::FxHashSet as HashSet;
use nuni_base::{Idx, IndexVec, Interner, Symbol};
use nuni_core::layout::{MAX_CTORS, MAX_POINTERS};
use nuni_core::{Layout, LayoutId, Prim, Site, StrId};
use nuni_low::{Atom, BlockId, Cell, Const, ConstKind, End, Func, FuncId, GlobalId, Low, Op, Stmt, Top, VarId, pointers};

/// The runtime, its interface first, in the order the translation unit needs it.
pub const RUNTIME: [&str; 18] = [
    include_str!("../../../runtime/include/nuni.h"),
    include_str!("../../../runtime/src/trap.c"),
    include_str!("../../../runtime/src/where.c"),
    include_str!("../../../runtime/src/memory.c"),
    include_str!("../../../runtime/src/alloc.c"),
    include_str!("../../../runtime/src/rc.c"),
    include_str!("../../../runtime/src/list.c"),
    include_str!("../../../runtime/src/double.c"),
    include_str!("../../../runtime/src/runtime.c"),
    include_str!("../../../runtime/src/host.c"),
    include_str!("../../../runtime/src/text.c"),
    include_str!("../../../runtime/src/transfer.c"),
    include_str!("../../../runtime/src/process.c"),
    include_str!("../../../runtime/src/json.c"),
    include_str!("../../../runtime/src/copy.c"),
    include_str!("../../../runtime/src/cells.c"),
    include_str!("../../../runtime/src/cores.c"),
    include_str!("../../../runtime/src/streams.c"),
];

/// What a program that uses SQLite starts with: it has to be linked.
pub const SQLITE_MARK: &str = "#define NUNI_SQLITE\n";

/// The runtime's part for SQLite, after the rest.
const SQLITE: &str = include_str!("../../../runtime/src/sqlite.c");

/// What a program that uses `Crypto` starts with: Monocypher has to be linked.
pub const CRYPTO_MARK: &str = "#define NUNI_CRYPTO\n";

/// The runtime's part for that.
const CRYPTO: &str = include_str!("../../../runtime/src/crypto.c");

/// What a program that uses `Tls` starts with: OpenSSL has to be linked.
pub const TLS_MARK: &str = "#define NUNI_TLS\n";

/// The runtime's part for that.
const TLS: &str = include_str!("../../../runtime/src/tls.c");

/// What a program that uses `Compress` for gzip and its like starts with: libdeflate and zlib-ng have to be linked.
pub const DEFLATE_MARK: &str = "#define NUNI_DEFLATE\n";

/// The same for zstd.
pub const ZSTD_MARK: &str = "#define NUNI_ZSTD\n";

/// The runtime's part for both.
const COMPRESS: &str = include_str!("../../../runtime/src/compress.c");

/// How much of a source name a C name carries.
const NAME_CHARS: usize = 64;

/// Whether a C name may have this character of a source name: the letters of ASCII and of the alphabets that every C compiler knows, and digits.
fn in_c(c: char) -> bool {
    c.is_ascii_alphanumeric() || (c.is_alphabetic() && matches!(c, 'À'..='ɏ' | 'Ά'..='ԯ'))
}

/// What a program that maps lists on all cores starts with: its counts have a test more.
const TEAM_MARK: &str = "#define NUNI_TEAM\n";

/// The runtime's part for that.
const TEAM: &str = include_str!("../../../runtime/src/parallel.c");

/// What a program that uses `Task.compute` starts with, besides that.
const COMPUTE_MARK: &str = "#define NUNI_COMPUTE\n";

/// The runtime's part for that.
const COMPUTE: &str = include_str!("../../../runtime/src/compute.c");

/// What a program that uses `Udp` starts with.
const UDP_MARK: &str = "#define NUNI_UDP\n";

/// The runtime's part for that.
const UDP: &str = include_str!("../../../runtime/src/udp.c");

/// The parts of the runtime only some programs have.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Uses {
    /// SQLite, which then has to be linked.
    pub sqlite: bool,
    /// `Crypto`, which needs Monocypher linked.
    pub crypto: bool,
    /// `Tls`, which needs OpenSSL linked.
    pub tls: bool,
    /// gzip and its like, which need libdeflate and zlib-ng linked.
    pub deflate: bool,
    /// zstd, which has to be linked.
    pub zstd: bool,
    /// `List.parallelMap`, or `Task.compute`, which has the same marks.
    pub team: bool,
    /// `Task.compute`.
    pub compute: bool,
    /// `Udp`.
    pub udp: bool,
}

impl Uses {
    /// Those of `low`.
    pub(crate) fn of(low: &Low) -> Uses {
        let mut uses = Uses::default();
        for s in low.funcs.iter().flat_map(|f| f.stmts.iter()) {
            if let Stmt::Let { op: Op::Prim(p, _), .. } = s {
                uses.sqlite |= p.sqlite();
                uses.crypto |= p.crypto();
                uses.tls |= p.tls();
                uses.deflate |= p.deflate();
                uses.zstd |= p.zstd();
                uses.compute |= *p == Prim::HostCompute;
                uses.udp |= *p == Prim::HostBind;
                uses.team |= matches!(p, Prim::ListParts | Prim::HostCompute);
            }
        }
        uses
    }

    /// The runtime with them as one text, their marks first.
    pub(crate) fn runtime(self) -> String {
        let mut text = String::new();
        let marks = [
            (self.sqlite, SQLITE_MARK),
            (self.crypto, CRYPTO_MARK),
            (self.tls, TLS_MARK),
            (self.deflate, DEFLATE_MARK),
            (self.zstd, ZSTD_MARK),
            (self.team, TEAM_MARK),
            (self.compute, COMPUTE_MARK),
            (self.udp, UDP_MARK),
        ];
        for (used, mark) in marks {
            text += if used { mark } else { "" };
        }
        text += &RUNTIME.concat();
        let parts = [
            (self.team, TEAM),
            (self.compute, COMPUTE),
            (self.udp, UDP),
            (self.sqlite, SQLITE),
            (self.crypto, CRYPTO),
            (self.tls, TLS),
            (self.deflate || self.zstd, COMPRESS),
        ];
        for (used, part) in parts {
            text += if used { part } else { "" };
        }
        text
    }
}

/// The C program of `low`: the runtime, the program, and `nuni_program`, which evaluates the
/// globals in order, and prints the first root as a string or, if it is the first step of a
/// `Task`, runs the rest of it. `names` resolves
/// the source names C names carry.
pub fn c(low: &Low, names: &Interner) -> String {
    let mut e = Emitter::new(low, names, "static ");
    e.out = Uses::of(low).runtime();
    e.program();
    e.out
}

/// The groups of functions that tail-call each other in a circle, and the group each function is in.
///
/// Such a group is a loop of the program and has to run in constant stack. A C compiler does not
/// promise that: gcc makes no jump of a call that returns more than two words, or that passes more
/// on the stack than its caller was given. So each group is one C function, its calls jumps.
fn circles(low: &Low) -> (Vec<Vec<FuncId>>, IndexVec<FuncId, Option<usize>>) {
    let calls: IndexVec<FuncId, Vec<FuncId>> = (low.funcs.iter())
        .map(|f| {
            let calls = f.blocks.iter_enumerated().flat_map(|(b, _)| {
                f.stmts(b).iter().enumerate().filter_map(move |(i, &s)| match s {
                    Stmt::Let { op: Op::Call(g, _), .. } if f.tail_call(b, i) => Some(g),
                    _ => None,
                })
            });
            calls.filter(|&g| low.funcs[g].ret == f.ret).collect()
        })
        .collect();
    let circles: Vec<Vec<FuncId>> = groups(&calls).into_iter().filter(|c| c.len() > 1).collect();
    let mut circle: IndexVec<FuncId, Option<usize>> = low.funcs.iter().map(|_| None).collect();
    for (k, members) in circles.iter().enumerate() {
        for &g in members {
            circle[g] = Some(k);
        }
    }
    (circles, circle)
}

/// The strongly connected parts of the graph `next` (Tarjan), on a stack of its own.
fn groups(next: &IndexVec<FuncId, Vec<FuncId>>) -> Vec<Vec<FuncId>> {
    let mut found: IndexVec<FuncId, u32> = next.iter().map(|_| 0).collect();
    let mut low = found.clone();
    let (mut count, mut open, mut groups) = (0, Vec::new(), Vec::new());
    for (root, _) in next.iter_enumerated() {
        let mut path = vec![(root, 0)];
        while let Some(&mut (g, ref mut k)) = path.last_mut() {
            if *k == 0 {
                if found[g] != 0 {
                    path.pop();
                    continue;
                }
                count += 1;
                (found[g], low[g]) = (count, count);
                open.push(g);
            } else {
                // Back from a callee, or at one met before: `u32::MAX` once its group is known.
                low[g] = low[g].min(low[next[g][*k - 1]]);
            }
            match next[g].get(*k) {
                Some(&h) => {
                    *k += 1;
                    if found[h] == 0 {
                        path.push((h, 0));
                    }
                }
                None => {
                    if low[g] == found[g] {
                        let at = open.iter().rposition(|&h| h == g).expect("an open function");
                        let group = open.split_off(at);
                        for &h in &group {
                            low[h] = u32::MAX;
                        }
                        groups.push(group);
                    }
                    path.pop();
                }
            }
        }
    }
    groups
}

/// Whether closures are made of a function, and whether one is static.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Closed {
    No,
    Built,
    Static,
}

/// What the names of the program's parts are told apart by.
#[derive(Default)]
pub(crate) struct Ids {
    pub(crate) funcs: IndexVec<FuncId, String>,
    pub(crate) globals: IndexVec<GlobalId, String>,
    pub(crate) strings: Vec<String>,
    /// Each constant as an expression whose address it is.
    pub(crate) consts: Vec<String>,
}

impl Ids {
    /// Their numbers: for one translation unit.
    fn dense(low: &Low, pool: &[usize]) -> Ids {
        Ids {
            funcs: low.funcs.iter_enumerated().map(|(g, _)| g.0.to_string()).collect(),
            globals: low.globals.iter_enumerated().map(|(k, _)| k.0.to_string()).collect(),
            strings: (0..low.strings.len()).map(|k| k.to_string()).collect(),
            consts: pool.iter().map(|at| format!("nu_pool[{at}]")).collect(),
        }
    }
}

pub(crate) struct Emitter<'a> {
    pub(crate) low: &'a Low,
    names: &'a Interner,
    pub(crate) out: String,
    pub(crate) ids: Ids,
    /// `static `, or nothing if other translation units see the names.
    linkage: &'static str,
    /// The functions that make the top-level values.
    once: HashSet<FuncId>,
    pub(crate) closed: IndexVec<FuncId, Closed>,
    /// The groups of functions that are one C function, and each function's ([`circles`]).
    pub(crate) circles: Vec<Vec<FuncId>>,
    pub(crate) circle: IndexVec<FuncId, Option<usize>>,
    /// The member of a group being written, whose labels are told from the others' by its number.
    within: Option<FuncId>,
    /// Each constant's word in `nu_pool`, and after them the pool's size.
    pool: Vec<usize>,
    /// Of the function being written, the object and the slot each variable is read from, and the
    /// object each token is the memory of.
    read: Vec<Option<(VarId, u32)>>,
    taken: Vec<Option<VarId>>,
    /// The variables of the function being written that are a list's block, given with its position
    /// by one operation.
    lists: HashSet<VarId>,
}

/// The C type of a layout.
fn ty(layout: Layout) -> &'static str {
    match layout {
        Layout::Int => "int64_t",
        Layout::Float => "double",
        Layout::Ptr => "nuni_w",
        Layout::Slot => "nuni_w *",
    }
}

/// C expression `e`, of `layout`, as a word: a `double` by its bits.
fn to_word(layout: Layout, e: &str) -> String {
    match layout {
        Layout::Float => format!("nuni_float_word({e})"),
        Layout::Int | Layout::Ptr | Layout::Slot => format!("(nuni_w){e}"),
    }
}

/// Word `e` as a value of `layout`: a `double` from its bits.
fn from_word(layout: Layout, e: &str) -> String {
    match layout {
        Layout::Float => format!("nuni_word_float({e})"),
        Layout::Int | Layout::Ptr | Layout::Slot => format!("({}){e}", ty(layout)),
    }
}

/// A `Float`'s bits as a C constant word.
fn float_bits(bits: u64) -> String {
    format!("UINT64_C(0x{bits:016x})")
}

/// `bytes` as a C string literal: printable ASCII but `"`, `\` and `?` (no trigraphs) as is,
/// every other byte an octal escape.
fn string_literal(bytes: &[u8]) -> String {
    let mut s = String::from("\"");
    for &b in bytes {
        match b {
            0x20..=0x7e if !matches!(b, b'"' | b'\\' | b'?') => s.push(b as char),
            _ => write!(s, "\\{b:03o}").unwrap(),
        }
    }
    s.push('"');
    s
}

impl<'a> Emitter<'a> {
    /// Of `low`, its names dense.
    pub(crate) fn new(low: &'a Low, names: &'a Interner, linkage: &'static str) -> Self {
        let mut pool = vec![0];
        for c in low.consts.iter() {
            let header = if matches!(c.kind, ConstKind::List(..)) { 4 } else { 1 };
            pool.push(pool.last().expect("a start") + header + c.fields.len());
        }
        let mut closed: IndexVec<FuncId, Closed> = low.funcs.iter().map(|_| Closed::No).collect();
        for f in low.funcs.iter() {
            for s in &f.stmts {
                if let Stmt::Let { op: Op::Closure(g, captures), .. } = *s {
                    let fresh = if captures.len == 0 { Closed::Static } else { Closed::Built };
                    closed[g] = closed[g].max(fresh);
                }
            }
        }
        let (circles, circle) = circles(low);
        Emitter {
            low,
            names,
            out: String::new(),
            ids: Ids::dense(low, &pool),
            linkage,
            once: low.globals.iter().map(|g| g.init).collect(),
            closed,
            pool,
            circles,
            circle,
            within: None,
            read: Vec::new(),
            taken: Vec::new(),
            lists: HashSet::default(),
        }
    }

    fn layout(&self, f: &Func, v: VarId) -> Layout {
        self.low.layouts[f.vars[v].layout]
    }

    /// A C name: `nu_`, `kind`, `id`, and where it is from as `$Module$name`, which a program that stops says
    /// (runtime/src/where.c).
    fn name(&self, kind: char, id: impl std::fmt::Display, site: &Site) -> String {
        self.named(kind, id, &[site.home.module, site.name])
    }

    /// The same of any `names`.
    fn named(&self, kind: char, id: impl std::fmt::Display, names: &[Symbol]) -> String {
        let mut s = format!("nu_{kind}{id}");
        for &name in names.iter().filter(|&&name| name != NO_NAME) {
            s.push('$');
            s.extend(self.names.resolve(name).chars().take(NAME_CHARS).map(|c| match c {
                '.' => '$',
                c if in_c(c) => c,
                _ => '_',
            }));
        }
        s
    }

    pub(crate) fn func_name(&self, g: FuncId) -> String {
        self.name('f', &self.ids.funcs[g], &self.low.funcs[g].site)
    }

    /// The function that a closure of `g` has: it takes its arguments as words.
    pub(crate) fn wrapper_name(&self, g: FuncId) -> String {
        self.name('c', &self.ids.funcs[g], &self.low.funcs[g].site)
    }

    /// A call of function `g`.
    fn call(&self, g: FuncId, args: &[String]) -> String {
        format!("{}({})", self.func_name(g), args.join(", "))
    }

    pub(crate) fn global_name(&self, k: GlobalId) -> String {
        self.name('g', &self.ids.globals[k], &self.low.globals[k].site)
    }

    fn var(&self, f: &Func, v: VarId) -> String {
        self.named('v', v.0, &[f.vars[v].name])
    }

    fn atom(&self, f: &Func, a: Atom) -> String {
        match a {
            Atom::Var(v) => self.var(f, v),
            _ => self.literal(a),
        }
    }

    /// Atom `a` of `f` as a word.
    fn word(&self, f: &Func, a: Atom) -> String {
        match a {
            Atom::Var(v) => to_word(self.layout(f, v), &self.var(f, v)),
            _ => self.word_literal(a),
        }
    }

    /// A literal or constant atom as a constant word.
    fn word_literal(&self, a: Atom) -> String {
        match a {
            Atom::Float(bits) => float_bits(bits),
            _ => format!("(nuni_w){}", self.literal(a)),
        }
    }

    /// A literal or constant atom as a C expression, constant but for a `Float`'s.
    fn literal(&self, a: Atom) -> String {
        match a {
            Atom::Var(_) => unreachable!("a variable is not a literal"),
            Atom::Float(bits) => from_word(Layout::Float, &float_bits(bits)),
            Atom::Int(i64::MIN) => "INT64_MIN".into(),
            Atom::Int(i) => format!("INT64_C({i})"),
            Atom::Imm(k) => format!("(nuni_w)UINT64_C({})", (u64::from(k) << 1) | 1),
            Atom::Str(s) => format!("(nuni_w)&nu_s{}", self.ids.strings[s.0 as usize]),
            Atom::Const(k) => format!("(nuni_w)&{}", self.ids.consts[k.index()]),
            Atom::Hole => "NUNI_HOLE".into(),
            Atom::NoToken => "0".into(),
        }
    }

    /// `T name(params)`, the function's C signature. What makes a top-level value, `main` too, stays a function of its own, called once:
    /// without that a small program may be one function of the runtime, and could not say where it stopped.
    pub(crate) fn signature(&self, g: FuncId) -> String {
        let f = &self.low.funcs[g];
        let params: Vec<String> = f
            .params(BlockId::ENTRY)
            .iter()
            .map(|&v| format!("{} {}", ty(self.layout(f, v)), self.var(f, v)))
            .collect();
        let params = if params.is_empty() { "void".into() } else { params.join(", ") };
        let once = if self.once.contains(&g) { "__attribute__((noinline)) " } else { "" };
        format!("{}{once}{} {}({params})", self.linkage, self.returned(f), self.func_name(g))
    }

    /// The C type `f` returns.
    fn returned(&self, f: &Func) -> String {
        match f.ret[..] {
            [one] => ty(self.low.layouts[one]).into(),
            _ => format!("struct {}", self.results(f)),
        }
    }

    /// The tag of the struct of `f`'s results.
    pub(crate) fn results(&self, f: &Func) -> String {
        let letter = |&l: &LayoutId| match self.low.layouts[l] {
            Layout::Int => 'i',
            Layout::Float => 'f',
            Layout::Ptr => 'p',
            Layout::Slot => 's',
        };
        format!("nu_r{}", f.ret.iter().map(letter).collect::<String>())
    }

    fn program(&mut self) {
        let low = self.low;
        self.out.push_str("\n/* The program. */\n\n");
        self.header_widths();
        let mut declared = HashSet::default();
        for f in low.funcs.iter().filter(|f| f.ret.len() > 1) {
            let name = self.results(f);
            if declared.insert(name.clone()) {
                let results = self.results_struct(f);
                self.out.push_str(&results);
            }
        }
        for (g, _) in low.funcs.iter_enumerated() {
            let signature = self.signature(g);
            writeln!(self.out, "{signature};").unwrap();
            if self.closed[g] != Closed::No {
                writeln!(self.out, "static nuni_w {}(nuni_w, const nuni_w *);", self.wrapper_name(g)).unwrap();
            }
        }
        for k in 0..low.strings.len() {
            self.string(k);
        }
        if !low.consts.is_empty() {
            // One array, not an object each: gcc recurses through a chain of objects that
            // refer to each other, and crashes on a list literal of a million.
            let words = self.pool[low.consts.len()];
            writeln!(self.out, "static nuni_w nu_pool[{words}] = {{").unwrap();
            for c in low.consts.iter() {
                self.out.push_str("    ");
                let words = self.constant(c);
                self.out.push_str(&words);
                self.out.push_str(",\n");
            }
            self.out.push_str("};\n");
        }
        for (g, _) in low.funcs.iter_enumerated() {
            self.closure(g);
        }
        for (k, _) in low.globals.iter_enumerated() {
            let value = self.global(k);
            writeln!(self.out, "static {value};").unwrap();
        }
        for k in 0..self.circles.len() {
            self.circle(k);
        }
        for (g, _) in low.funcs.iter_enumerated() {
            self.func(g);
            if self.closed[g] != Closed::No {
                self.wrapper(g);
            }
        }
        self.start();
    }

    /// The widths of an object's header, which the compiler and the runtime share.
    pub(crate) fn header_widths(&mut self) {
        writeln!(
            self.out,
            "_Static_assert(NUNI_MAX_CTORS == {MAX_CTORS} && NUNI_MAX_POINTERS == {MAX_POINTERS}, \
             \"the compiler's header widths are the runtime's\");"
        )
        .unwrap();
    }

    /// The type of `f`'s results, of which it has several.
    pub(crate) fn results_struct(&self, f: &Func) -> String {
        let mut s = format!("struct {} {{", self.results(f));
        for (i, &l) in f.ret.iter().enumerate() {
            write!(s, " {} r{i};", ty(self.low.layouts[l])).unwrap();
        }
        s + " };\n"
    }

    /// String `k`'s object.
    pub(crate) fn string(&mut self, k: usize) {
        let bytes = self.low.strings.get(StrId(k as u32));
        writeln!(
            self.out,
            "{}struct {{ nuni_w h; nuni_w len; char b[{}]; }} nu_s{} = \
             {{NUNI_STATIC_HDR(NUNI_STRING, 0, 0), {}, {}}};",
            self.linkage,
            bytes.len() + 1,
            self.ids.strings[k],
            bytes.len(),
            string_literal(bytes)
        )
        .unwrap();
    }

    /// Constant `c`'s words.
    pub(crate) fn constant(&self, c: &Const) -> String {
        let mut s = match c.kind {
            ConstKind::Con(tag) => {
                let layout = |a: &Atom| a.layout(|_| unreachable!("a constant holds no variable"));
                let scan = pointers(c.fields.iter().map(layout));
                format!("NUNI_STATIC_HDR(NUNI_CON, {tag}, {scan})")
            }
            ConstKind::List(Cell { width, pointers }, next) => {
                let (n, next) = (c.fields.len() / width as usize, self.word_literal(next));
                format!("NUNI_STATIC_LIST({width}, {pointers}, {n}, {next})")
            }
        };
        for &a in &c.fields {
            write!(s, ", {}", self.word_literal(a)).unwrap();
        }
        s
    }

    /// What the closures of `g` share, and the one that captures nothing, if there are any.
    pub(crate) fn closure(&mut self, g: FuncId) {
        if self.closed[g] == Closed::No {
            return;
        }
        let (f, id, linkage) = (&self.low.funcs[g], &self.ids.funcs[g], self.linkage);
        let args = &f.params(BlockId::ENTRY)[f.captured as usize..][..f.arity()];
        let pointer: Vec<&str> = args
            .iter()
            .map(|&p| if self.layout(f, p) == Layout::Ptr { "1" } else { "0" })
            .collect();
        let wrapper = self.wrapper_name(g);
        writeln!(
            self.out,
            "{linkage}const nuni_info nu_i{id} = {{{wrapper}, {}, {}, (const uint8_t[]){{{}}}}};",
            f.arity(),
            f.captured,
            pointer.join(", ")
        )
        .unwrap();
        if self.closed[g] == Closed::Static {
            writeln!(
                self.out,
                "{linkage}nuni_static_closure nu_k{id} = \
                 {{NUNI_STATIC_HDR(NUNI_CLOSURE, 0, 0), &nu_i{id}}};"
            )
            .unwrap();
        }
    }

    /// The declaration of top-level value `k`.
    pub(crate) fn global(&self, k: GlobalId) -> String {
        let g = &self.low.globals[k];
        let params = if g.recursive { "(void)" } else { "" };
        format!("{} {}{params}", ty(self.low.layouts[g.layout]), self.global_name(k))
    }

    fn read_global(&self, k: GlobalId) -> String {
        let mut name = self.global_name(k);
        if self.low.globals[k].recursive {
            name.push_str("()");
        }
        name
    }

    fn initializer(&self, k: GlobalId) -> String {
        let g = &self.low.globals[k];
        let call = self.call(g.init, &[]);
        match self.low.layouts[g.layout] {
            Layout::Ptr => format!("nuni_immortal({call})"),
            Layout::Int | Layout::Float | Layout::Slot => call,
        }
    }

    /// `nuni_program`.
    pub(crate) fn start(&mut self) {
        let low = self.low;
        // Only recursive values need a getter. All initialization finishes on
        // the first thread before server cores can read these static locals.
        for (k, g) in low.globals.iter_enumerated().filter(|(_, g)| g.recursive) {
            let signature = self.global(k);
            let value = self.initializer(k);
            let typ = ty(low.layouts[g.layout]);
            writeln!(self.out, "
{}{signature} {{
    static int started, ready;
    static {typ} result;
    if (!ready) {{
        if (started) nuni_trap(\"stack\", 20);
        started = 1;
        nuni_circular++;
        result = {value};
        nuni_circular--;
        ready = 1;
    }}
    return result;
}}", self.linkage).unwrap();
        }
        writeln!(self.out, "\n{}void nuni_program(void) {{", self.linkage).unwrap();
        let root = low.roots.first().and_then(|r| match *r {
            Top::Global(k) => Some((k, low.layouts[low.globals[k].layout])),
            Top::Func(_) => None,
        });
        // The text to print, or the first step of a `Task`, an `Int`.
        let task = matches!(root, Some((_, Layout::Int)));
        if task {
            self.out.push_str("    nuni_host_init();\n");
        }
        for (k, global) in low.globals.iter_enumerated() {
            let name = self.global_name(k);
            if global.recursive {
                writeln!(self.out, "    {name}();").unwrap();
            } else {
                let value = self.initializer(k);
                writeln!(self.out, "    {name} = {value};").unwrap();
            }
        }
        if task {
            self.out.push_str("    nuni_host_run();\n");
        } else if let Some((k, _)) = root {
            writeln!(self.out, "    nuni_print_line({});", self.read_global(k)).unwrap();
        }
        self.out.push_str("}\n");
    }

    /// The variables of a group's function that bring member `g` its arguments: a `p` for each
    /// word, a `q` for each float.
    fn places(&self, g: FuncId) -> Vec<String> {
        let f = &self.low.funcs[g];
        let (mut words, mut floats) = (0, 0);
        let place = |&v: &VarId| {
            let (kind, n) = match self.layout(f, v) {
                Layout::Float => ('q', &mut floats),
                Layout::Int | Layout::Ptr | Layout::Slot => ('p', &mut words),
            };
            *n += 1;
            format!("{kind}{}", *n - 1)
        };
        f.params(BlockId::ENTRY).iter().map(place).collect()
    }

    /// Group `k` as one C function: which member to begin with, and the arguments of any.
    pub(crate) fn circle(&mut self, k: usize) {
        let members = self.circles[k].clone();
        let mut places: Vec<String> = members.iter().flat_map(|&g| self.places(g)).collect();
        places.sort_by_key(|p| (p.as_bytes()[0], p.len(), p.clone()));
        places.dedup();
        let params: Vec<String> = (places.iter())
            .map(|p| format!(", {} {p}", if p.starts_with('q') { "double" } else { "nuni_w" }))
            .collect();
        let returned = self.returned(&self.low.funcs[members[0]]);
        let circle = format!("nu_o{}", self.ids.funcs[members[0]]);
        writeln!(self.out, "\nstatic {returned} {circle}(int which{}) {{", params.concat()).unwrap();
        self.out.push_str("    switch (which) {");
        for (i, g) in members.iter().enumerate() {
            write!(self.out, " case {i}: goto f{};", self.ids.funcs[*g]).unwrap();
        }
        self.out.push_str(" default: nuni_internal(\"a group without its function\"); }\n");
        for &g in &members {
            let f = &self.low.funcs[g];
            writeln!(self.out, "f{}: {{", self.ids.funcs[g]).unwrap();
            for (&v, place) in f.params(BlockId::ENTRY).iter().zip(self.places(g)) {
                let layout = self.layout(f, v);
                let value = if layout == Layout::Float { place } else { from_word(layout, &place) };
                writeln!(self.out, "    {} {} = {value};", ty(layout), self.var(f, v)).unwrap();
            }
            self.within = Some(g);
            self.body(g);
            self.within = None;
        }
        self.out.push_str("}\n");
        for (i, &g) in members.iter().enumerate() {
            let f = &self.low.funcs[g];
            let own = self.places(g);
            let args = places.iter().map(|p| match own.iter().position(|o| o == p) {
                Some(at) => {
                    let v = f.params(BlockId::ENTRY)[at];
                    let layout = self.layout(f, v);
                    let var = self.var(f, v);
                    if layout == Layout::Float { var } else { to_word(layout, &var) }
                }
                None => "0".into(),
            });
            let args: String = args.map(|a| format!(", {a}")).collect();
            let signature = self.signature(g);
            writeln!(self.out, "\n{signature} {{\n    return {circle}({i}{args});\n}}").unwrap();
        }
    }

    /// Whether a tail call of `g` is a jump in the C function being written.
    fn jumps(&self, g: FuncId) -> bool {
        self.within.is_some_and(|f| self.circle[f] == self.circle[g])
    }

    /// The label of block `b` of the function being written.
    fn label(&self, b: BlockId) -> String {
        match self.within {
            Some(g) => format!("f{}b{}", self.ids.funcs[g], b.0),
            None => format!("b{}", b.0),
        }
    }

    pub(crate) fn func(&mut self, g: FuncId) {
        if self.circle[g].is_some() {
            return;
        }
        let signature = self.signature(g);
        writeln!(self.out, "\n{signature} {{").unwrap();
        self.body(g);
    }

    /// The variables and blocks of `g`, up to the brace that ends them.
    fn body(&mut self, g: FuncId) {
        let f = &self.low.funcs[g];
        let split = f.local_split();
        if split.is_some() {
            self.out.push_str("    nuni_fields fields_;\n");
        }
        self.lists = f.stmts.iter().filter_map(|&s| match s {
            Stmt::Let { var, op } if op.lists() => Some(var),
            _ => None,
        }).collect();
        self.read = vec![None; f.vars.len()];
        self.taken = vec![None; f.vars.len()];
        for s in &f.stmts {
            match *s {
                Stmt::Let { var, op: Op::Field(Atom::Var(of), place) } => {
                    self.read[var.0 as usize] = Some((of, place.slot));
                }
                Stmt::Let { var, op: Op::Take(of, _) } => self.taken[var.0 as usize] = Some(of),
                _ => {}
            }
        }
        let mut entry = vec![false; f.vars.len()];
        for &v in f.params(BlockId::ENTRY) {
            entry[v.0 as usize] = true;
        }
        for (v, _) in f.vars.iter_enumerated().filter(|&(v, _)| !entry[v.0 as usize]) {
            writeln!(self.out, "    {} {};", ty(self.layout(f, v)), self.var(f, v)).unwrap();
        }
        for (b, _) in f.blocks.iter_enumerated() {
            writeln!(self.out, "{}:;", self.label(b)).unwrap();
            let mut tail = None;
            for (i, &s) in f.stmts(b).iter().enumerate() {
                match s {
                    Stmt::Let { op: Op::Call(to, args), .. }
                        if (f.ret.len() > 1 || self.jumps(to)) && f.tail_call(b, i) =>
                    {
                        tail = Some((to, args));
                        break;
                    }
                    Stmt::Let { var, op: Op::Prim(_, args) } if Some(var) == split => {
                        let args = f.atoms(args);
                        let (sep, text) = (self.atom(f, args[0]), self.atom(f, args[1]));
                        writeln!(self.out, "    nuni_list r{0}_ = nuni_split_local({sep}, {text}, &fields_); {1} = r{0}_.block;",
                                 var.0, self.var(f, var)).unwrap();
                    }
                    Stmt::Let { var, op } => self.stmt(f, var, op),
                    Stmt::Dup(v) => {
                        writeln!(self.out, "    nuni_dup({});", self.var(f, v)).unwrap()
                    }
                    Stmt::Drop(v) if Some(v) == split => {
                        writeln!(self.out, "    nuni_fields_drop(&fields_, {});", self.var(f, v)).unwrap()
                    }
                    Stmt::Drop(v) => {
                        writeln!(self.out, "    nuni_drop({});", self.var(f, v)).unwrap()
                    }
                    Stmt::Free(v) => {
                        writeln!(self.out, "    nuni_free_token({});", self.var(f, v)).unwrap()
                    }
                    Stmt::Pass { block, at, cell, kept } => {
                        self.pass(f, block, at, cell, f.atoms(kept))
                    }
                    Stmt::Store { slot, value } => writeln!(
                        self.out,
                        "    *{} = {};",
                        self.var(f, slot),
                        self.word(f, value)
                    )
                    .unwrap(),
                }
            }
            match tail {
                Some((to, args)) if self.jumps(to) => {
                    self.out.push_str("   ");
                    for (&a, place) in f.atoms(args).iter().zip(self.places(to)) {
                        let float = place.starts_with('q');
                        let value = if float { self.atom(f, a) } else { self.word(f, a) };
                        write!(self.out, " {place} = {value};").unwrap();
                    }
                    writeln!(self.out, " goto f{};", self.ids.funcs[to]).unwrap();
                }
                Some((to, args)) => {
                    let args: Vec<String> = f.atoms(args).iter().map(|&a| self.atom(f, a)).collect();
                    let call = self.call(to, &args);
                    writeln!(self.out, "    return {call};").unwrap();
                }
                None => self.end(f, b),
            }
        }
        self.out.push_str("}\n");
    }

    /// Goes past the element at `at` of `block`, giving what is `kept` of it a reference.
    fn pass(&mut self, f: &Func, block: VarId, at: Atom, cell: Cell, kept: &[Atom]) {
        let (block, at) = (self.var(f, block), self.atom(f, at));
        let width = cell.width;
        let (mut last, mut shared) = (String::new(), String::new());
        for (i, &a) in kept.iter().enumerate() {
            match a {
                // What follows is most often in the same block: the reference stays as it is.
                Atom::Var(k) if i + 1 == kept.len() => {
                    write!(shared, " if ({0} != {block}) {{ nuni_dup({0}); nuni_unshare({block}); }}", self.var(f, k)).unwrap();
                }
                Atom::Var(k) => write!(shared, " nuni_dup({});", self.var(f, k)).unwrap(),
                _ => write!(last, " nuni_drop(nuni_list_item({block}, {at}, {i}, {width}));").unwrap(),
            }
        }
        if !matches!(kept.last(), Some(Atom::Var(_))) {
            write!(shared, " nuni_unshare({block});").unwrap();
        }
        writeln!(self.out, "    if (nuni_unique({block})) {{{last} nuni_list_pass({block}, {at}); }} else {{{shared} }}")
        .unwrap();
    }

    /// The list of block `block` from `at` on, as the runtime takes one.
    fn list(&self, f: &Func, block: Atom, at: Atom) -> String {
        format!("(nuni_list){{{}, {}}}", self.atom(f, block), self.atom(f, at))
    }

    /// `words` written from C expression `to` on.
    fn write_words(&self, line: &mut String, to: &str, words: &[String]) {
        for (i, a) in words.iter().enumerate() {
            write!(line, " {to}[{i}] = {a};").unwrap();
        }
    }

    /// `var = op;`
    fn stmt(&mut self, f: &Func, var: VarId, op: Op) {
        let v = self.var(f, var);
        let layout = self.layout(f, var);
        let atoms = |s| f.atoms(s).iter().map(|&a| self.atom(f, a)).collect::<Vec<_>>();
        let words = |s| f.atoms(s).iter().map(|&a| self.word(f, a)).collect::<Vec<_>>();
        let line = match op {
            Op::Prim(p, args) => {
                let info = p.info();
                let mut actual = Vec::new();
                let mut args = f.atoms(args).iter().copied();
                for param in info.params {
                    let a = args.next().expect("a checked primitive");
                    if param.is_list() {
                        let at = args.next().expect("a list's position");
                        actual.push(self.list(f, a, at));
                    } else {
                        actual.push(self.atom(f, a));
                    }
                }
                let call = format!("{}({})", info.helper, actual.join(", "));
                if op.lists() {
                    writeln!(self.out, "    nuni_list r{0}_ = {call}; {v} = r{0}_.block;", var.0).unwrap();
                    return;
                }
                // A helper of any result type gives a word.
                let value = if info.result.is_var() { from_word(layout, &call) } else { call };
                format!("{v} = {value};")
            }
            Op::Call(g, args) => {
                let callee = &self.low.funcs[g];
                let call = self.call(g, &atoms(args));
                match callee.ret.len() {
                    1 => format!("{v} = {call};"),
                    _ => {
                        let all = self.results(callee);
                        format!("struct {all} r{0}_ = {call}; {v} = r{0}_.r0;", var.0)
                    }
                }
            }
            Op::Result(call, _) if self.lists.contains(&call) => format!("{v} = r{}_.at;", call.0),
            Op::Result(call, k) => format!("{v} = r{}_.r{k};", call.0),
            Op::Item { block, at, slot, cell } => {
                let (block, at) = (self.atom(f, block), self.atom(f, at));
                let item = format!("nuni_list_item({block}, {at}, {slot}, {})", cell.width);
                format!("{v} = {};", from_word(layout, &item))
            }
            Op::Seek(block, at, i) => format!(
                "nuni_list r{0}_ = nuni_list_seek({1}, {2}); {v} = r{0}_.block;",
                var.0,
                self.list(f, block, at),
                self.atom(f, i)
            ),
            Op::Append(cell, args) => {
                let args = f.atoms(args);
                let (list, end) = (self.list(f, args[0], args[1]), self.list(f, args[2], args[3]));
                format!(
                    "nuni_list r{0}_ = nuni_list_append({list}, {end}, {1}, {2}); {v} = r{0}_.block;",
                    var.0, cell.width, cell.pointers
                )
            }
            Op::Set(cell, args) | Op::Push(cell, args) => {
                let args = f.atoms(args);
                let list = self.list(f, args[0], args[1]);
                let (call, words) = match op {
                    Op::Set(..) => (format!("nuni_list_set({list}, {},", self.atom(f, args[2])), &args[3..]),
                    _ => (format!("nuni_list_push({list},"), &args[2..]),
                };
                let words: Vec<String> = words.iter().map(|&a| self.word(f, a)).collect();
                format!(
                    "nuni_list r{0}_ = {call} (const nuni_w[]){{{1}}}, {2}, {3}); {v} = r{0}_.block;",
                    var.0,
                    words.join(", "),
                    cell.width,
                    cell.pointers
                )
            }
            Op::Lend(block, at) => {
                format!("{v} = nuni_list_lend({}, {});", self.atom(f, block), self.atom(f, at))
            }
            Op::More(block, at) => {
                format!("{v} = nuni_list_more({}, {});", self.atom(f, block), self.atom(f, at))
            }
            Op::Out { block, at, slot, cell } => {
                let (block, at) = (self.atom(f, block), self.atom(f, at));
                format!("{v} = nuni_list_item({block}, {at}, {slot}, {});", cell.width)
            }
            Op::Put(cell, args) => {
                let args = f.atoms(args);
                let (block, at) = (self.atom(f, args[0]), self.atom(f, args[1]));
                let words: Vec<String> = args[2..].iter().map(|&a| self.word(f, a)).collect();
                let mut line =
                    format!("{{ nuni_w *w_ = nuni_list_words({block}, {at}, {});", cell.width);
                self.write_words(&mut line, "w_", &words);
                line + &format!(" }} {v} = {at} + 1;")
            }
            Op::Cut(args) => {
                let args = f.atoms(args);
                let (block, to) = (self.atom(f, args[0]), self.atom(f, args[1]));
                let rest = self.list(f, args[2], args[3]);
                format!("nuni_list r{0}_ = nuni_list_cut({block}, {to}, {rest}); {v} = r{0}_.block;", var.0)
            }
            Op::Next(_, block, at) => {
                format!("{v} = nuni_list_next({}, {});", self.atom(f, block), self.atom(f, at))
            }
            Op::After(block, at) => {
                format!("{v} = nuni_list_after({}, {});", self.atom(f, block), self.atom(f, at))
            }
            Op::Cons(Cell { width, pointers }, args) => {
                let (elements, rest) = f.atoms(args).split_at(args.len as usize - 2);
                let mut line = format!(
                    "nuni_list r{0}_ = nuni_list_front({1}, {2}, {width}, {pointers}); {v} = r{0}_.block; \
                     {{ nuni_w *w_ = nuni_list_words({v}, r{0}_.at, {width});",
                    var.0,
                    self.list(f, rest[0], rest[1]),
                    elements.len() / width as usize
                );
                let elements: Vec<String> = elements.iter().map(|&a| self.word(f, a)).collect();
                self.write_words(&mut line, "w_", &elements);
                line + " }"
            }
            Op::Add(Cell { width, pointers }, args) => {
                let words = words(args);
                let mut line = "{ nuni_w *w_;".to_owned();
                let mut to = &words[0];
                for element in words[1..].chunks(width as usize) {
                    write!(line, " {v} = nuni_list_back({to}, &w_, {width}, {pointers});").unwrap();
                    self.write_words(&mut line, "w_", element);
                    to = &v;
                }
                line + " }"
            }
            Op::Built(args) => {
                let args = f.atoms(args);
                let (to, rest) = (self.atom(f, args[0]), self.list(f, args[1], args[2]));
                format!("nuni_list r{0}_ = nuni_list_end({to}, {rest}); {v} = r{0}_.block;", var.0)
            }
            Op::Apply(func, args) => {
                let call = format!("nuni_apply({}, {}, a_)", self.atom(f, func), args.len);
                format!(
                    "{{ const nuni_w a_[] = {{{}}}; {v} = {}; }}",
                    words(args).join(", "),
                    from_word(layout, &call)
                )
            }
            Op::Closure(g, captures) if captures.len == 0 => format!("{v} = (nuni_w)&nu_k{};", self.ids.funcs[g]),
            Op::Closure(g, captures) => {
                let callee = &self.low.funcs[g];
                let layouts = callee.params(BlockId::ENTRY).iter().map(|&p| self.layout(callee, p));
                let scan = pointers(layouts.take(captures.len as usize));
                let mut line =
                    format!("{v} = nuni_closure(&nu_i{}, {scan}, {});", self.ids.funcs[g], captures.len);
                for (i, a) in words(captures).iter().enumerate() {
                    write!(line, " NUNI_F({v})[{}] = {a};", 1 + i).unwrap();
                }
                line
            }
            Op::Con(tag, fields) => {
                let scan = pointers(f.atoms(fields).iter().map(|&a| self.low.atom_layout(f, a)));
                let mut line = format!("{v} = nuni_con({tag}, {scan}, {});", fields.len);
                for (i, a) in words(fields).iter().enumerate() {
                    write!(line, " NUNI_F({v})[{i}] = {a};").unwrap();
                }
                line
            }
            Op::Take(of, fields) => {
                let of = self.var(f, of);
                let (mut last, mut shared) = (String::new(), String::new());
                for (i, &a) in f.atoms(fields).iter().enumerate() {
                    match a {
                        Atom::Var(k) => write!(shared, " nuni_dup({});", self.var(f, k)).unwrap(),
                        _ => write!(last, " nuni_drop(NUNI_F({of})[{i}]);").unwrap(),
                    }
                }
                format!(
                    "if (nuni_unique({of})) {{{last} {v} = {of}; }} else {{{shared} \
                     nuni_unshare({of}); {v} = 0; }}"
                )
            }
            Op::Reuse { token, tag, fields, header } => {
                let scan = pointers(f.atoms(fields).iter().map(|&a| self.low.atom_layout(f, a)));
                let object = self.taken[token.0 as usize];
                let token = self.var(f, token);
                let set = if header { format!(" nuni_reuse({v}, {tag}, {scan});") } else { String::new() };
                let mut line = format!(
                    "if ({token}) {{ {v} = {token};{set} }} else {v} = nuni_con({tag}, {scan}, {});",
                    fields.len
                );
                // What the object had there already is written only into new memory, if that is a
                // cache line or more: for less, the stores cost less than telling the two apart.
                let had: Vec<bool> = (f.atoms(fields).iter().enumerate())
                    .map(|(i, &a)| object.is_some() && matches!(a, Atom::Var(k) if self.read[k.0 as usize] == object.map(|o| (o, i as u32))))
                    .collect();
                if had.iter().filter(|&&h| h).count() >= 8 {
                    let write = |all: bool| -> String {
                        (words(fields).iter().enumerate())
                            .filter(|&(i, _)| all || !had[i])
                            .map(|(i, a)| format!(" NUNI_F({v})[{i}] = {a};"))
                            .collect()
                    };
                    return writeln!(
                        self.out,
                        "    if ({token}) {{ {v} = {token};{set}{} }} else {{ {v} = nuni_con({tag}, {scan}, {});{} }}",
                        write(false),
                        fields.len,
                        write(true)
                    )
                    .unwrap();
                }
                for (i, a) in words(fields).iter().enumerate() {
                    write!(line, " NUNI_F({v})[{i}] = {a};").unwrap();
                }
                line
            }
            Op::Field(of, place) => {
                let field = format!("NUNI_F({})[{}]", self.atom(f, of), place.slot);
                format!("{v} = {};", from_word(layout, &field))
            }
            Op::Tag(of, None) => format!("{v} = nuni_tag({});", self.atom(f, of)),
            Op::Tag(of, Some(k)) => format!("{v} = nuni_tag_or({}, {k});", self.atom(f, of)),
            Op::Sole(of) => format!("{v} = nuni_sole({});", self.atom(f, of)),
            Op::Root => format!("nuni_w r{0}_; {v} = &r{0}_;", var.0),
            Op::Filled(root) => format!("{v} = *{};", self.atom(f, root)),
            Op::Slot(of, slot) => format!("{v} = &NUNI_F({})[{slot}];", self.var(f, of)),
            Op::Global(k) => format!("{v} = {};", self.read_global(k)),
            Op::Fail => format!("{v} = {};", from_word(layout, "nuni_fail()")),
        };
        writeln!(self.out, "    {line}").unwrap();
    }

    fn end(&mut self, f: &Func, b: BlockId) {
        let line = match f.blocks[b].end {
            End::Return(results) => match f.atoms(results) {
                &[a] => format!("return {};", self.atom(f, a)),
                all => {
                    let all: Vec<String> = all.iter().map(|&a| self.atom(f, a)).collect();
                    format!("return (struct {}){{{}}};", self.results(f), all.join(", "))
                }
            },
            End::Jump(to, args) => {
                let params = f.params(to);
                let args = f.atoms(args);
                let mut line = String::new();
                if let [p] = params {
                    write!(line, "{} = {}; ", self.var(f, *p), self.atom(f, args[0])).unwrap();
                } else if !params.is_empty() {
                    line.push_str("{ ");
                    for (i, (&p, &a)) in params.iter().zip(args).enumerate() {
                        write!(line, "{} t{i}_ = {}; ", ty(self.layout(f, p)), self.atom(f, a))
                            .unwrap();
                    }
                    for (i, &p) in params.iter().enumerate() {
                        write!(line, "{} = t{i}_; ", self.var(f, p)).unwrap();
                    }
                    line.push_str("} ");
                }
                write!(line, "goto {};", self.label(to)).unwrap();
                line
            }
            End::Switch { on, arms, default } => {
                let mut line = format!("switch ({}) {{", self.atom(f, on));
                for &(k, to) in f.arms(arms) {
                    write!(line, " case {}: goto {};", self.literal(Atom::Int(k)), self.label(to)).unwrap();
                }
                match default {
                    Some(to) => write!(line, " default: goto {}; }}", self.label(to)).unwrap(),
                    None => {
                        line.push_str(" default: nuni_internal(\"a switch without its value\"); }")
                    }
                }
                line
            }
        };
        writeln!(self.out, "    {line}").unwrap();
    }

    /// The closure entry of function `g`: its captures loaded from the closure, which it
    /// consumes (`nuni_take_captures`), and its arguments from the array.
    pub(crate) fn wrapper(&mut self, g: FuncId) {
        let f = &self.low.funcs[g];
        let params = f.params(BlockId::ENTRY);
        let captured = f.captured as usize;
        let args: Vec<String> = params
            .iter()
            .enumerate()
            .map(|(i, &p)| {
                if i >= captured + f.arity() {
                    return self.literal(Atom::NoToken);
                }
                let word = match i.checked_sub(captured) {
                    None => format!("k[{i}]"),
                    Some(j) => format!("a[{j}]"),
                };
                from_word(self.layout(f, p), &word)
            })
            .collect();
        writeln!(self.out, "\n{}nuni_w {}(nuni_w self, const nuni_w *a) {{", self.linkage, self.wrapper_name(g)).unwrap();
        if captured > 0 {
            let loads: Vec<String> = (1..=captured).map(|i| format!("NUNI_F(self)[{i}]")).collect();
            writeln!(self.out, "    const nuni_w k[] = {{{}}};", loads.join(", ")).unwrap();
        }
        let call = self.call(g, &args);
        writeln!(
            self.out,
            "    nuni_take_captures(self);\n    return {};\n}}",
            to_word(self.low.layouts[f.ret[0]], &call)
        )
        .unwrap();
    }
}
