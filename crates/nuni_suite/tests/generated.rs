//! Reproduce a failure with NUNI_SEED=<seed> NUNI_CASES=1 cargo test -p nuni_suite --test generated.
//! Each seed starts its own stream, so long runs can be split into contiguous ranges.

use std::path::Path;

use nuni_base::rng::SplitMix64;
use nuni_driver::Roots;
use nuni_suite::backend::{Agreement, EVERY, build_seeded, checked, differential};
use nuni_suite::load;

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

    // A list element made of an Int, in code, and the Int read back from one.
    fn element(&mut self) -> (&'static str, &'static str) {
        match self.0.below(6) {
            0 => ("i + base.key", "v"),
            1 => ("i :: Tuple.first base.pair", "List.sum v"),
            2 => ("bump i base", "capture v 7"),
            3 => (
                "base.name ++ String.fromInt i",
                "String.foldl (\\c h -> 31 * h + Char.toCode c) 0 v",
            ),
            4 => ("capture (bump i base)", "v base.key"),
            _ => (
                "if modBy 3 i == 0 then Nothing else Just (bump i base)",
                "Maybe.withDefault (-1) (Maybe.map .key v)",
            ),
        }
    }

    // Use one element type per case. Project it back to Int only when observing
    // the lists, so closures are called and the original tails must stay live.
    fn list_cases(&mut self) -> String {
        let (item, observe) = self.element();
        let size = self.pick(&["3", "4", "7", "8", "9", "15", "16", "17", "31", "32", "33", "65"]);
        let keep = self.0.below(4);
        let cut = self.0.below(4);
        let front = self.pick(&["0", "1", "2", "3", "8", "17"]);
        let source = self.pick(&["suffix", "first", "longer", "original"]);
        let mut transform = |input: &str| {
            let mut expr = input.to_owned();
            for _ in 0..=self.0.below(2) {
                expr = match self.0.below(4) {
                    0 => format!("(List.map (\\v -> item (observe v + 1)) {expr})"),
                    1 => format!("(List.filter (\\v -> modBy 3 (observe v) /= 1) {expr})"),
                    2 => format!("(List.append {expr} kept)"),
                    _ => format!("(List.reverse {expr})"),
                };
            }
            expr
        };
        let shared = transform(source);
        let fresh = transform(&format!("(prefix item {size} [])"));
        format!(
            r#"prefix make n tail =
    if n <= 0 then tail else make n :: prefix make (n - 1) tail

listCases : Row -> List (List Int)
listCases base =
    let
        item i = {item}
        observe v = {observe}
        inspect values =
            case values of
                [ a, b ] -> [observe b, observe a]
                x :: y :: rest -> observe x :: observe y :: List.map observe rest
                _ -> List.map observe values
        shortTail values = List.drop (List.length values - {keep}) values
        kept = shortTail (prefix item 257 [])
        original = prefix item {size} kept
        suffix = List.drop {cut} original
        first = item 90 :: suffix
        longer = item 91 :: first
        sibling = item 92 :: suffix
        joined = prefix item {front} {source}
    in
    [ inspect {shared}, inspect {fresh}, inspect joined, inspect sibling
    , inspect longer, inspect first, inspect suffix, inspect original, inspect kept
    ]
"#
        )
    }

    // Lists made of earlier ones, one operation at a time. Only some are looked at in the end: a
    // list whose last use is an operation may be written in place, and those kept must not change.
    fn list_story(&mut self) -> String {
        let (item, observe) = self.element();
        // The most elements each list so far has.
        let mut sizes: Vec<usize> = Vec::new();
        let mut code = String::new();
        for step in 0..4 + self.0.below(9) {
            let (k, n) = (self.0.below(12) as i64 - 1, 1 + self.0.below(20));
            let made = if step < 2 {
                let size = [0, 1, 2, 5, 8, 9, 33, 70][self.0.below(8)];
                let make = match self.0.below(3) {
                    0 => format!("List.map item (List.range 1 {size})"),
                    1 => format!("List.reverse (List.map item (List.range 1 {size}))"),
                    _ => format!("prefix item {size} []"),
                };
                (make, size)
            } else {
                // Mostly the latest, so that chains of operations come up.
                let recent = |g: &mut Gen| {
                    if g.0.below(2) == 0 { sizes.len() - 1 } else { g.0.below(sizes.len()) }
                };
                let (a, b) = (recent(self), recent(self));
                let (x, y) = (format!("l{a}"), format!("l{b}"));
                let size = sizes[a];
                match self.0.below(23) {
                    0 => (format!("List.push (item {k}) {x}"), size + 1),
                    1 => (format!("item {k} :: {x}"), size + 1),
                    2 | 3 if size + sizes[b] < 400 => (format!("{x} ++ {y}"), size + sizes[b]),
                    4 => (format!("List.set {k} (item {n}) {x}"), size),
                    5 => (format!("List.map (\\v -> item (observe v + {k})) {x}"), size),
                    6 => (format!("List.filter (\\v -> modBy 3 (observe v) /= 1) {x}"), size),
                    7 => (format!("List.reverse {x}"), size),
                    8 => (format!("List.drop {k} {x}"), size),
                    9 => (format!("List.take {n} {x}"), size),
                    10 => (format!("List.sortBy (\\v -> modBy {n} (observe v)) {x}"), size),
                    11 => (
                        format!("List.sortWith (\\v w -> compare (observe w) (observe v)) {x}"),
                        size,
                    ),
                    12 => (format!("List.indexedMap (\\i v -> item (i + observe v)) {x}"), size),
                    13 => (
                        format!(
                            "List.filterMap (\\i -> List.get i {x}) [ {k}, 0, List.length {y} - 1, {n} ]"
                        ),
                        4,
                    ),
                    14 if 3 * (size + sizes[b]) < 400 => (
                        format!("List.concat (List.set 1 {y} (List.push {x} [ {y}, {x} ]))"),
                        2 * (size + sizes[b]),
                    ),
                    15 => (
                        format!("again {n} (\\xs -> List.push (item (List.length xs)) xs) {x}"),
                        size + n,
                    ),
                    16 => (
                        format!(
                            "again {n} (\\xs -> xs ++ [ item (List.length xs), item {k} ]) {x}"
                        ),
                        size + 2 * n,
                    ),
                    17 => (
                        format!(
                            "again {n} (\\xs -> List.push (item {k}) (item {n} :: List.drop 1 xs)) {x}"
                        ),
                        size + 2 * n,
                    ),
                    20 => (format!("ends (item {n}) {x}"), size),
                    21 => (format!("ends (item {n}) (List.reverse {x})"), size),
                    22 => (format!("swaps {x}"), size),
                    18 => (
                        format!(
                            "again {n} (\\xs -> List.set (List.length xs // 2) (item {k}) (List.map (\\v -> item (observe v + 1)) xs)) {x}"
                        ),
                        size,
                    ),
                    _ => (
                        format!(
                            "again {n} (List.filter (\\v -> observe v /= {k}) >> (::) (item {k})) {x}"
                        ),
                        size + n,
                    ),
                }
            };
            code.push_str(&format!("        l{step} = {}\n", made.0));
            sizes.push(made.1);
        }
        let last = sizes.len() - 1;
        let kept: Vec<String> = (0..=last)
            .filter(|&i| i == last || self.0.below(3) == 0)
            .map(|i| format!("List.map observe l{i}"))
            .collect();
        format!(
            r#"again : Int -> (a -> a) -> a -> a
again n f x =
    if n <= 0 then x else again (n - 1) f (f x)

ends : a -> List a -> List a
ends last xs =
    case xs of
        [] -> []
        v :: rest -> (if List.isEmpty rest then last else v) :: ends last rest

swaps : List a -> List a
swaps xs =
    case xs of
        v :: w :: rest -> w :: v :: swaps rest
        _ -> xs

type Nest = Nest Int (List Nest)

nests : Int -> List Nest -> List Nest
nests n seen =
    if n <= 0 then seen else nests (n - 1) (Nest n seen :: seen)

weight : List Nest -> Int
weight seen = List.sum (List.map (\(Nest n held) -> n + weight held) seen)

listStory : Row -> List (List Int)
listStory base =
    let
        item i = {item}
        observe v = {observe}
{code}    in
    [ [ weight (nests {} []) ], {} ]
"#,
            self.0.below(7),
            kept.join(", ")
        )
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
        let lists = self.list_cases();
        // Drawn last, so that a seed's program is otherwise what it was before there was this.
        let story = self.list_story();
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

{lists}
{story}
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
        , (ys, xs, (listCases base, listStory base))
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
    let start = setting("NUNI_SEED", 0);
    let count = setting("NUNI_CASES", 3);
    assert!(count > 0, "NUNI_CASES must be positive");
    // Reuse the same two binaries for long runs. Leave the current source on
    // disk even if a debug assertion fires in the middle of compilation.
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("generated-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..count {
        let seed = start.wrapping_add(i);
        let src = Gen(SplitMix64::new(seed)).program();
        eprintln!("NUNI_SEED={seed} NUNI_CASES=1 ({})", dir.display());
        std::fs::write(dir.join("Main.nuni"), &src).unwrap();
        let project = load::file(src.as_bytes().to_vec());
        let built = build_seeded(&project, Roots::Main, Some(seed));
        let Some(stages) = &built.stages else {
            let main = built.result.modules.iter().find(|m| m.package == 0).unwrap();
            panic!("seed {seed} rejected: {:?}\n{src}", main.diagnostics);
        };
        checked(stages).unwrap_or_else(|e| panic!("seed {seed}: {e:?}\n{src}"));
        let result = differential(stages, &dir, &EVERY);
        assert!(
            matches!(&result, Ok(Agreement::Agree(out)) if out.starts_with(b"ok ")),
            "seed {seed}: {result:?}\n{src}"
        );
    }
}

#[path = "common/format.rs"]
mod format;

#[test]
fn generated_programs_format() {
    nuni_base::on_big_stack(|| {
        let start = setting("NUNI_SEED", 0);
        for i in 0..setting("NUNI_CASES", 32) {
            let seed = start.wrapping_add(i);
            let src = Gen(SplitMix64::new(seed)).program();
            assert!(format::check(&format!("seed {seed}"), src.into_bytes()));
        }
    });
}
