//! Reproduce a failure with ELMX_SEED=<seed> ELMX_CASES=1 cargo test -p elmx_suite --test generated.
//! Each seed starts its own stream, so long runs can be split into contiguous ranges.

use std::path::Path;

use elmx::toolchain::Profile;
use elmx_base::rng::SplitMix64;
use elmx_driver::Roots;
use elmx_suite::backend::{Agreement, build_seeded, checked, differential};
use elmx_suite::load;

struct Gen(SplitMix64);

impl Gen {
    fn pick<'a>(&mut self, choices: &[&'a str]) -> &'a str {
        choices[self.0.below(choices.len())]
    }

    // Every nonterminal takes a depth. A function can apply a smaller
    // function, but none of the generated lambdas can refer to itself.
    fn int(&mut self, depth: usize) -> String {
        if depth == 0 {
            return match self.0.below(6) {
                0 => "base.key".into(),
                1 => "(Char.toCode base.mark)".into(),
                2 => "(String.length base.name)".into(),
                3 => "(round base.cost)".into(),
                _ => self.0.below(1000).to_string(),
            };
        }
        let d = depth - 1;
        match self.0.below(7) {
            0 => format!("({} {})", self.fun(d), self.int(d)),
            1 => format!("(Maybe.withDefault {} (List.head {}))", self.int(d), self.list(d)),
            2 => format!("(List.foldl (+) {} {})", self.int(d), self.list(d)),
            3 => format!("(Tuple.first ({}, {}))", self.int(d), self.row(d)),
            _ => format!("({} {} {})", self.int(d), self.pick(&["+", "-", "*", "//"]), self.int(d)),
        }
    }

    fn fun(&mut self, depth: usize) -> String {
        if depth == 0 {
            return self
                .pick(&[
                    "identity",
                    "negate",
                    "(mix base.key)",
                    "(\\x -> x + String.length base.name)",
                ])
                .into();
        }
        let d = depth - 1;
        match self.0.below(6) {
            0 => format!("(mix {})", self.int(d)),
            1 => format!("(twice {})", self.fun(d)),
            2 => format!("({} >> {})", self.fun(d), self.fun(d)),
            3 => {
                format!("(if base.key < {} then {} else {})", self.int(d), self.fun(d), self.fun(d))
            }
            4 => format!("(capture {})", self.row(d)),
            _ => format!("(Maybe.withDefault {} (Just {}))", self.fun(d), self.fun(d)),
        }
    }

    fn list(&mut self, depth: usize) -> String {
        if depth == 0 {
            return self.pick(&["[]", "[base.key]", "[3, 1, base.key, 2]"]).into();
        }
        let d = depth - 1;
        match self.0.below(5) {
            0 => format!("(List.map {} {})", self.fun(d), self.list(d)),
            1 => format!("(List.filter (\\v -> v < base.key) {})", self.list(d)),
            2 => format!("({} ++ {})", self.list(d), self.list(d)),
            3 => format!("(build {} {} [])", self.fun(d), self.0.below(8)),
            _ => format!("({} :: {})", self.int(d), self.list(d)),
        }
    }

    fn row(&mut self, depth: usize) -> String {
        if depth == 0 {
            return "base".into();
        }
        let d = depth - 1;
        match self.0.below(4) {
            0 => format!("(bump {} {})", self.int(d), self.row(d)),
            1 => format!(
                "{{ base | name = base.name ++ String.fromInt {}, key = {} }}",
                self.int(d),
                self.int(d)
            ),
            2 => format!(
                "{{ base | cost = toFloat {} / 8, mark = {} }}",
                self.int(d),
                self.pick(&["'A'", "'é'", "'🍋'"])
            ),
            _ => format!("{{ base | pair = ({}, Just base.name) }}", self.list(d)),
        }
    }

    fn tree(&mut self, depth: usize) -> String {
        if depth == 0 || self.0.below(4) == 0 {
            return match self.0.below(4) {
                0 => "Stop".into(),
                1 => "(Leaf Nothing)".into(),
                _ => format!("(Leaf (Just {}))", self.row(2)),
            };
        }
        let left = self.tree(depth - 1);
        let right = self.tree(depth - 1);
        format!("(Node {left} (Wrap {}) {right})", self.fun(2))
    }

    fn program(&mut self) -> String {
        let key = self.0.below(50);
        let name = self.pick(&["", "é", "abc", "🍋中"]);
        let mark = self.pick(&["λ", "a", "🍋"]);
        let cost = self.0.below(20);
        let shared = self.tree(3);
        let f = self.fun(3);
        let g = self.fun(2);
        let row = self.row(3);
        let list = self.list(4);
        let n = 1 + self.0.below(12);
        let arg = self.int(3);
        let op = self.pick(&["+", "-", "*"]);
        let branch = self.pick(&[
            "Node r (Wrap f) l",
            "Node l (Wrap (twice f)) l",
            "r",
            "Node l (Wrap f) r",
        ]);
        let other = self.pick(&["shared", "rebuild shared", "Leaf (Just changed)"]);
        format!(
            r#"module Main exposing (main)

type alias Row =
    {{ key : Int, cost : Float, name : String, mark : Char, pair : (List Int, Maybe String) }}

type Box a = Wrap a

type Tree = Stop | Leaf (Maybe Row) | Node Tree (Box (Int -> Int)) Tree

mix : Int -> Int -> Int
mix a b = a {op} b

twice : (a -> a) -> a -> a
twice f x = f (f x)

bump : Int -> Row -> Row
bump n row =
    {{ row | key = n + row.key, cost = row.cost + 0.5, name = String.cons row.mark row.name }}

capture : Row -> Int -> Int
capture row x =
    x + row.key + round row.cost + String.length row.name + List.sum (Tuple.first row.pair)

build : (Int -> Int) -> Int -> List Int -> List Int
build f n acc =
    if n <= 0 then acc else build f (n - 1) (f n :: acc)

walk : (Int -> Int) -> List Int -> List Int
walk f xs =
    case xs of
        [] -> []
        h :: t -> f h :: walk f t

rebuild : Tree -> Tree
rebuild tree =
    case tree of
        Stop -> Stop
        Leaf item -> Leaf (Maybe.map (bump 3) item)
        Node l (Wrap f) r -> {branch}

score : Tree -> Int
score tree =
    case tree of
        Stop -> 1
        Leaf Nothing -> 2
        Leaf (Just row) -> capture row (Char.toCode row.mark)
        Node l (Wrap f) r -> mix (f (score l)) (score r)

run : Row -> String
run base =
    let
        shared = {shared}
        changed = {row}
        tree = Node shared (Wrap {f}) ({other})
        saved = (tree, shared)
        xs = build (mix {arg}) {n} {list}
        ys = walk {g} xs
        result = score (rebuild tree)
    in
    "ok " ++ Debug.toString
        ( (result, score (Tuple.first saved), score (Tuple.second saved))
        , (changed, base)
        , (ys, xs)
        )

main : String
main =
    run {{ key = {key}, name = "{name}", mark = '{mark}', cost = {cost}.125, pair = ([{key}, 7], Nothing) }}
"#
        )
    }
}

fn setting(name: &str, default: u64) -> u64 {
    match std::env::var(name) {
        Ok(s) => s.parse().unwrap_or_else(|_| panic!("{name} must be an unsigned integer")),
        Err(_) => default,
    }
}

#[test]
fn generated_programs_agree() {
    let start = setting("ELMX_SEED", 0);
    let count = setting("ELMX_CASES", 3);
    assert!(count > 0, "ELMX_CASES must be positive");
    // Reuse the same two binaries for long runs. Leave the current source on
    // disk even if a debug assertion fires in the middle of compilation.
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("generated-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..count {
        let seed = start.wrapping_add(i);
        let src = Gen(SplitMix64::new(seed)).program();
        eprintln!("ELMX_SEED={seed} ELMX_CASES=1 ({})", dir.display());
        std::fs::write(dir.join("Main.elm"), &src).unwrap();
        let project = load::file(src.as_bytes().to_vec());
        let built = build_seeded(&project, Roots::Main, Some(seed));
        let Some(stages) = &built.stages else {
            let main = built.result.modules.iter().find(|m| m.package == 0).unwrap();
            panic!("seed {seed} rejected: {:?}\n{src}", main.diagnostics);
        };
        checked(stages).unwrap_or_else(|e| panic!("seed {seed}: {e:?}\n{src}"));
        let result = differential(stages, &dir, &[Profile::Normal, Profile::Sanitize]);
        assert!(
            matches!(&result, Ok(Agreement::Agree(out)) if out.starts_with(b"ok ")),
            "seed {seed}: {result:?}\n{src}"
        );
    }
}
