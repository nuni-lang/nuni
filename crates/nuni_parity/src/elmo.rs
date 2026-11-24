//! A decoder for elm 0.19.1's `.elmo` files, and the Check R resolution digest
//! (milestone 3 plan, "Check R").
//!
//! An `.elmo` is one module's `Opt.LocalGraph` (`builder/src/Build.hs`, written with
//! `File.writeBinary`), in the `Data.Binary` encoding [`crate::elmbin`] describes. The decoder
//! follows the `Binary` instances of `AST/Optimized.hs`, `Optimize/DecisionTree.hs` and
//! `Elm/Kernel.hs` at tag 0.19.1, tag by tag, and keeps only what the digest needs: global
//! references, calls, and every other expression's children.
//!
//! **The digest** of a top-level definition is `G ; O`:
//! - `G`, the sorted set of globals its own expression references (constructors through
//!   `VarEnum`/`VarBox`, the members of its cycle through `VarCycle`, `Debug` functions through
//!   `VarDebug`), without the definition itself (a self tail call is a `TailCall`, with no
//!   global, in Elm's output);
//! - `O`, the sorted multiset of its operator trees: one per operator call (a call whose callee
//!   is an infix operator's target or `Basics.negate`) that is not itself a direct argument of
//!   an operator call, printed nested as `callee(arg,arg)` with `_` for any other argument.
//!
//! Sorting makes Elm's reorderings irrelevant (record and update fields come sorted by name,
//! `let` groups in SCC order, `case` branches as decision trees); nesting keeps precedence and
//! associativity. Decoding recurses: run it on a 64 MiB thread ([`nuni_base::on_big_stack`]);
//! nesting deeper than [`MAX_DEPTH`] is an error.

use std::collections::BTreeSet;

use crate::elmbin::{Canonical, DecodeError, PkgName, Reader};

type Result<T> = std::result::Result<T, DecodeError>;

/// The deepest expression nesting decoded: what the 64 MiB decoding stack holds with a wide
/// margin (a 60,000-deep chain overflowed it). Deeper input is a [`DecodeError`]. The digest and
/// dropping an [`Expr`] are iterative, so they run on any thread.
pub const MAX_DEPTH: u32 = 20_000;

/// `Opt.Global`: a module and a name.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Global {
    /// The defining module.
    pub home: Canonical,
    /// The name.
    pub name: String,
}

impl Global {
    /// `pkg:Mod.name`, the parity form (an application's package prints as `app`).
    pub fn parity_name(&self) -> String {
        format!("{}:{}.{}", self.home.pkg.parity_name(), self.home.module, self.name)
    }
}

/// An `Opt.Expr`, reduced to what the digest reads.
// No derives: `Clone`, `PartialEq` and `Debug` would recurse over a deep tree.
pub enum Expr {
    /// A reference to a global (`VarGlobal`, `VarEnum`, `VarBox`, `VarCycle`, `VarDebug`).
    Global(Global),
    /// `Call f args`.
    Call(Box<Expr>, Vec<Expr>),
    /// Any other expression, with its subexpressions.
    Other(Vec<Expr>),
}

impl Drop for Expr {
    // Iterative, so a deep expression never overflows the stack of the thread that drops it.
    fn drop(&mut self) {
        fn take(e: &mut Expr, stack: &mut Vec<Expr>) {
            match e {
                Expr::Global(_) => {}
                Expr::Call(f, args) => {
                    stack.push(std::mem::replace(&mut **f, Expr::Other(Vec::new())));
                    stack.append(args);
                }
                Expr::Other(kids) => stack.append(kids),
            }
        }
        let mut stack = Vec::new();
        take(self, &mut stack);
        while let Some(mut e) = stack.pop() {
            take(&mut e, &mut stack);
        }
    }
}

/// A top-level value definition of the module.
pub struct Def {
    /// The definition.
    pub global: Global,
    /// Its expression (the body; a function's parameters are dropped).
    pub expr: Expr,
}

struct Decoder<'a> {
    r: Reader<'a>,
    depth: u32,
}

impl Decoder<'_> {
    fn global(&mut self) -> Result<Global> {
        let home = self.r.canonical()?;
        let name = self.r.name("global name")?;
        Ok(Global { home, name })
    }

    /// `Elm.String` and `ByteString`: an `Int` length and the bytes (`Utf8.getVeryLong`).
    fn long_bytes(&mut self, what: &str) -> Result<()> {
        let n = self.r.count(what)?;
        self.r.take(n, what)?;
        Ok(())
    }

    fn region(&mut self) -> Result<()> {
        for _ in 0..4 {
            self.r.u16("region")?;
        }
        Ok(())
    }

    fn expr_list(&mut self) -> Result<Vec<Expr>> {
        let n = self.r.count("expression list")?;
        (0..n).map(|_| self.expr()).collect()
    }

    fn name_expr_map(&mut self) -> Result<Vec<Expr>> {
        let n = self.r.count("field map")?;
        (0..n)
            .map(|_| {
                self.r.name("field")?;
                self.expr()
            })
            .collect()
    }

    fn expr(&mut self) -> Result<Expr> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.r.err("expression nested too deeply");
        }
        let e = self.expr_inner();
        self.depth -= 1;
        e
    }

    fn expr_inner(&mut self) -> Result<Expr> {
        let none = || Ok(Expr::Other(Vec::new()));
        match self.r.u8("Opt.Expr tag")? {
            0 => {
                self.r.u8("Bool")?;
                none()
            }
            1 | 2 => {
                self.long_bytes("string literal")?;
                none()
            }
            3 => {
                self.r.int("Int")?;
                none()
            }
            4 => {
                self.r.name("Float")?;
                none()
            }
            5 => {
                self.r.name("VarLocal")?;
                none()
            }
            6 => Ok(Expr::Global(self.global()?)),
            7 => {
                let g = self.global()?;
                self.r.int("VarEnum index")?;
                Ok(Expr::Global(g))
            }
            8 => Ok(Expr::Global(self.global()?)),
            9 => Ok(Expr::Global(self.global()?)),
            10 => {
                // `VarDebug name home region maybe-unhandled`: the `Debug` function itself.
                let name = self.r.name("VarDebug")?;
                self.r.canonical()?;
                self.region()?;
                self.r.maybe("VarDebug unhandled", |r| r.name("VarDebug unhandled"))?;
                let debug = Canonical {
                    pkg: PkgName { author: "elm".into(), project: "core".into() },
                    module: "Debug".into(),
                };
                Ok(Expr::Global(Global { home: debug, name }))
            }
            11 => {
                self.r.name("VarKernel")?;
                self.r.name("VarKernel")?;
                none()
            }
            12 => Ok(Expr::Other(self.expr_list()?)),
            13 => {
                self.r.list("Function params", |r| r.name("param"))?;
                Ok(Expr::Other(vec![self.expr()?]))
            }
            14 => {
                let f = self.expr()?;
                let args = self.expr_list()?;
                Ok(Expr::Call(Box::new(f), args))
            }
            15 => {
                self.r.name("TailCall")?;
                let n = self.r.count("TailCall args")?;
                let args = (0..n)
                    .map(|_| {
                        self.r.name("TailCall arg")?;
                        self.expr()
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(Expr::Other(args))
            }
            16 => {
                let n = self.r.count("If branches")?;
                let mut kids = Vec::with_capacity(2 * n + 1);
                for _ in 0..n {
                    kids.push(self.expr()?);
                    kids.push(self.expr()?);
                }
                kids.push(self.expr()?);
                Ok(Expr::Other(kids))
            }
            17 => {
                let mut kids = vec![self.def()?.1];
                kids.push(self.expr()?);
                Ok(Expr::Other(kids))
            }
            18 => {
                self.r.name("Destructor")?;
                self.opt_path()?;
                Ok(Expr::Other(vec![self.expr()?]))
            }
            19 => {
                self.r.name("Case label")?;
                self.r.name("Case root")?;
                let mut kids = Vec::new();
                self.decider(&mut kids)?;
                let n = self.r.count("Case jumps")?;
                for _ in 0..n {
                    self.r.int("jump target")?;
                    kids.push(self.expr()?);
                }
                Ok(Expr::Other(kids))
            }
            20 => {
                self.r.name("Accessor")?;
                none()
            }
            21 => {
                let e = self.expr()?;
                self.r.name("Access field")?;
                Ok(Expr::Other(vec![e]))
            }
            22 => {
                let mut kids = vec![self.expr()?];
                kids.extend(self.name_expr_map()?);
                Ok(Expr::Other(kids))
            }
            23 => Ok(Expr::Other(self.name_expr_map()?)),
            24 => none(),
            25 => {
                let mut kids = vec![self.expr()?, self.expr()?];
                // `Maybe Expr`: a tag byte, then the third component.
                match self.r.u8("Tuple third")? {
                    0 => {}
                    1 => kids.push(self.expr()?),
                    t => return self.r.err(format!("bad Maybe tag {t}")),
                }
                Ok(Expr::Other(kids))
            }
            26 => self.r.err("GLSL shaders are not supported"),
            t => self.r.err(format!("unknown Opt.Expr tag {t}")),
        }
    }

    /// `Opt.Def`: its name and expression.
    fn def(&mut self) -> Result<(String, Expr)> {
        match self.r.u8("Opt.Def tag")? {
            0 => {
                let name = self.r.name("Def name")?;
                Ok((name, self.expr()?))
            }
            1 => {
                let name = self.r.name("TailDef name")?;
                self.r.list("TailDef params", |r| r.name("param"))?;
                Ok((name, self.expr()?))
            }
            t => self.r.err(format!("unknown Opt.Def tag {t}")),
        }
    }

    /// `Opt.Path` (destructuring).
    fn opt_path(&mut self) -> Result<()> {
        loop {
            match self.r.u8("Opt.Path tag")? {
                0 => {
                    self.r.int("Index")?;
                }
                1 => {
                    self.r.name("Field")?;
                }
                2 => {}
                3 => {
                    self.r.name("Root")?;
                    return Ok(());
                }
                t => return self.r.err(format!("unknown Opt.Path tag {t}")),
            }
        }
    }

    /// `DecisionTree.Path`.
    fn dt_path(&mut self) -> Result<()> {
        loop {
            match self.r.u8("DT.Path tag")? {
                0 => {
                    self.r.int("Index")?;
                }
                1 => {}
                2 => return Ok(()),
                t => return self.r.err(format!("unknown DT.Path tag {t}")),
            }
        }
    }

    /// `DecisionTree.Test` (a constructor test names a constructor, but patterns are not part
    /// of the digest).
    fn test(&mut self) -> Result<()> {
        match self.r.u8("DT.Test tag")? {
            0 => {
                self.r.canonical()?;
                self.r.name("IsCtor name")?;
                self.r.int("IsCtor index")?;
                self.r.int("IsCtor count")?;
                self.r.u8("CtorOpts")?;
            }
            1..=3 => {}
            4 | 5 => self.long_bytes("test literal")?,
            6 => {
                self.r.int("IsInt")?;
            }
            7 => {
                self.r.u8("IsBool")?;
            }
            t => return self.r.err(format!("unknown DT.Test tag {t}")),
        }
        Ok(())
    }

    /// `Opt.Decider Opt.Choice`, collecting its inline expressions.
    fn decider(&mut self, out: &mut Vec<Expr>) -> Result<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.r.err("decision tree nested too deeply");
        }
        match self.r.u8("Decider tag")? {
            0 => match self.r.u8("Choice tag")? {
                0 => out.push(self.expr()?),
                1 => {
                    self.r.int("Jump")?;
                }
                t => return self.r.err(format!("unknown Opt.Choice tag {t}")),
            },
            1 => {
                let n = self.r.count("Chain tests")?;
                for _ in 0..n {
                    self.dt_path()?;
                    self.test()?;
                }
                self.decider(out)?;
                self.decider(out)?;
            }
            2 => {
                self.dt_path()?;
                let n = self.r.count("FanOut tests")?;
                for _ in 0..n {
                    self.test()?;
                    self.decider(out)?;
                }
                self.decider(out)?;
            }
            t => return self.r.err(format!("unknown Opt.Decider tag {t}")),
        }
        self.depth -= 1;
        Ok(())
    }

    fn global_set(&mut self) -> Result<()> {
        let n = self.r.count("Set Global")?;
        for _ in 0..n {
            self.global()?;
        }
        Ok(())
    }

    /// `Opt.LocalGraph`: the module's value definitions.
    fn local_graph(&mut self) -> Result<Vec<Def>> {
        // `_l_main :: Maybe Main`.
        if self.r.u8("Maybe Main")? == 1 {
            match self.r.u8("Main tag")? {
                0 => {}
                1 => {
                    self.r.tipe(0)?;
                    self.expr()?;
                }
                t => return self.r.err(format!("unknown Opt.Main tag {t}")),
            }
        }
        let mut defs = Vec::new();
        let n = self.r.count("LocalGraph nodes")?;
        for _ in 0..n {
            let key = self.global()?;
            match self.r.u8("Opt.Node tag")? {
                0 => {
                    let expr = self.expr()?;
                    self.global_set()?;
                    defs.push(Def { global: key, expr });
                }
                1 => {
                    self.r.list("DefineTailFunc params", |r| r.name("param"))?;
                    let expr = self.expr()?;
                    self.global_set()?;
                    defs.push(Def { global: key, expr });
                }
                2 => {
                    self.r.int("Ctor index")?;
                    self.r.int("Ctor arity")?;
                }
                3 => {
                    self.r.int("Enum index")?;
                }
                4 => {}
                5 => {
                    self.global()?;
                }
                6 => {
                    // `Cycle names values defs deps`: each value and function is a definition.
                    self.r.list("Cycle names", |r| r.name("cycle name"))?;
                    let n = self.r.count("Cycle values")?;
                    for _ in 0..n {
                        let name = self.r.name("Cycle value")?;
                        let expr = self.expr()?;
                        defs.push(Def { global: Global { home: key.home.clone(), name }, expr });
                    }
                    let n = self.r.count("Cycle defs")?;
                    for _ in 0..n {
                        let (name, expr) = self.def()?;
                        defs.push(Def { global: Global { home: key.home.clone(), name }, expr });
                    }
                    self.global_set()?;
                }
                7 => {
                    self.r.u8("EffectsType")?;
                }
                8 => {
                    let n = self.r.count("Kernel chunks")?;
                    for _ in 0..n {
                        match self.r.u8("Chunk tag")? {
                            0 => self.long_bytes("JS chunk")?,
                            1 => {
                                self.r.canonical()?;
                                self.r.name("ElmVar")?;
                            }
                            2 => {
                                self.r.name("JsVar")?;
                                self.r.name("JsVar")?;
                            }
                            3 => {
                                self.r.name("ElmField")?;
                            }
                            4 | 5 => {
                                self.r.int("JsField/JsEnum")?;
                            }
                            6 | 7 => {}
                            t => return self.r.err(format!("unknown Kernel.Chunk tag {t}")),
                        }
                    }
                    self.global_set()?;
                }
                // Ports: their generated coders are not source definitions (a named rule).
                9 | 10 => {
                    self.expr()?;
                    self.global_set()?;
                }
                t => return self.r.err(format!("unknown Opt.Node tag {t}")),
            }
        }
        // `_l_fields :: Map Name Int`.
        let n = self.r.count("LocalGraph fields")?;
        for _ in 0..n {
            self.r.name("field")?;
            self.r.int("field count")?;
        }
        if self.r.remaining() != 0 {
            return self.r.err("trailing bytes after the LocalGraph");
        }
        Ok(defs)
    }
}

/// Reads an `.elmo`: the module's top-level value definitions (`Define`, `DefineTailFunc`
/// and the members of each `Cycle`), in the file's order.
pub fn read_elmo(bytes: &[u8]) -> Result<Vec<Def>> {
    let mut d = Decoder { r: Reader { buf: bytes, pos: 0 }, depth: 0 };
    d.local_graph()
}

/// The digest `G ; O` of `def`, whose operator targets are `targets` (each a function's
/// parity name, `pkg:Mod.name`, plus `elm/core:Basics.negate`).
pub fn digest(def: &Def, targets: &BTreeSet<String>) -> String {
    let me = def.global.parity_name();
    let is_op = |e: &Expr| match e {
        Expr::Call(f, _) => matches!(&**f, Expr::Global(g) if targets.contains(&g.parity_name())),
        _ => false,
    };
    // An operator tree, printed iteratively: `callee(arg,arg)`, `_` for non-operator arguments.
    fn tree(root: &Expr, is_op: &dyn Fn(&Expr) -> bool) -> String {
        enum Step<'e> {
            Visit(&'e Expr),
            Text(&'static str),
        }
        let mut out = String::new();
        let mut steps = vec![Step::Visit(root)];
        while let Some(s) = steps.pop() {
            match s {
                Step::Text(t) => out.push_str(t),
                Step::Visit(e) => match e {
                    Expr::Call(f, args) if is_op(e) => {
                        let Expr::Global(g) = &**f else { unreachable!("an operator call") };
                        out.push_str(&g.parity_name());
                        out.push('(');
                        // Pushed in reverse, so they print in order.
                        steps.push(Step::Text(")"));
                        for (i, a) in args.iter().enumerate().rev() {
                            steps.push(if is_op(a) { Step::Visit(a) } else { Step::Text("_") });
                            if i > 0 {
                                steps.push(Step::Text(","));
                            }
                        }
                    }
                    _ => out.push('_'),
                },
            }
        }
        out
    }
    let mut globals = BTreeSet::new();
    let mut trees = Vec::new();
    // (expression, whether it is a direct argument of an operator call)
    let mut stack: Vec<(&Expr, bool)> = vec![(&def.expr, false)];
    while let Some((e, direct)) = stack.pop() {
        if is_op(e) && !direct {
            trees.push(tree(e, &is_op));
        }
        match e {
            Expr::Global(g) => {
                let name = g.parity_name();
                if name != me {
                    globals.insert(name);
                }
            }
            Expr::Call(f, args) => {
                let op = is_op(e);
                stack.push((f, false));
                stack.extend(args.iter().map(|a| (a, op)));
            }
            Expr::Other(kids) => stack.extend(kids.iter().map(|k| (k, false))),
        }
    }
    trees.sort();
    format!("{} ; {}", globals.into_iter().collect::<Vec<_>>().join(","), trees.join(" "))
}

/// The operator targets one package's interfaces declare: the parity name of each binop's
/// function, from an `artifacts.dat` (the package's own interfaces; `pkg` is its parity name,
/// such as `elm/core`). `elm/core:Basics.negate` (unary minus) is always included.
pub fn artifacts_targets(dat: &[u8], pkg: &str) -> Result<BTreeSet<String>> {
    let (ifaces, _) = crate::elmbin::read_artifacts_ifaces(dat)?;
    let mut out = BTreeSet::from(["elm/core:Basics.negate".to_owned()]);
    for (module, iface) in ifaces {
        if let crate::elmbin::DependencyInterface::Public(i) = iface {
            out.extend(i.binops.into_iter().map(|(_, b)| format!("{pkg}:{module}.{}", b.func)));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An `.elmo` with one definition `f` whose body nests `depth` calls of `Basics.add`.
    fn nested(depth: usize) -> Vec<u8> {
        fn name(out: &mut Vec<u8>, s: &str) {
            out.push(s.len() as u8);
            out.extend_from_slice(s.as_bytes());
        }
        fn global(out: &mut Vec<u8>, author: &str, project: &str, module: &str, n: &str) {
            name(out, author);
            name(out, project);
            name(out, module);
            name(out, n);
        }
        let mut b = vec![0u8]; // no main
        b.extend_from_slice(&1i64.to_be_bytes()); // one node
        global(&mut b, "author", "project", "Main", "f");
        b.push(0); // Define
        for _ in 0..depth {
            b.push(14); // Call
            b.push(6); // VarGlobal
            global(&mut b, "elm", "core", "Basics", "add");
            b.extend_from_slice(&1i64.to_be_bytes()); // one argument
        }
        b.push(24); // Unit
        b.extend_from_slice(&0i64.to_be_bytes()); // no dependencies
        b.extend_from_slice(&0i64.to_be_bytes()); // no fields
        b
    }

    #[test]
    fn nesting_up_to_the_limit_decodes_and_beyond_it_is_an_error() {
        let ok = nested(MAX_DEPTH as usize - 1);
        let defs = nuni_base::on_big_stack(|| read_elmo(&ok)).expect("at the limit");
        let targets = BTreeSet::from(["elm/core:Basics.add".to_owned()]);
        // The digest and the drop run on this (small) test thread: both are iterative.
        let d = digest(&defs[0], &targets);
        assert!(d.starts_with("elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add("));
        drop(defs);
        let deep = nested(MAX_DEPTH as usize + 1);
        let Err(err) = nuni_base::on_big_stack(|| read_elmo(&deep)) else {
            panic!("decoding past the limit must fail");
        };
        assert!(err.to_string().contains("nested too deeply"), "{err}");
    }
}
