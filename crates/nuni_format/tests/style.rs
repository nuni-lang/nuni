//! Examples of the layout choices, including adjacency that matters to the parser.

use nuni_base::FileId;
use nuni_syntax::{ParseOptions, SourceText, lex, parse};

fn example(input: &str, expected: &str) {
    let read = |text: &SourceText| {
        let kernel = input.contains("\ninfix ");
        let opts = ParseOptions { kernel };
        let tree = parse(lex(text, FileId(0)), FileId(0), opts).0;
        assert!(tree.diagnostics.is_empty(), "{:?}", tree.diagnostics);
        tree
    };
    let before = SourceText::new(input.as_bytes().to_vec()).unwrap();
    let tree = read(&before);
    let out = nuni_format::format(&tree, before.bytes());
    assert_eq!(std::str::from_utf8(&out).unwrap(), expected);
    let after = SourceText::new(out).unwrap();
    let again = read(&after);
    assert!(nuni_format::equivalent(&tree, before.bytes(), &again, after.bytes()));
    assert_eq!(nuni_format::format(&again, after.bytes()), after.bytes());
}

#[test]
fn names_patterns_and_operators() {
    example(
        r"module A exposing(T ( .. ),f,(|>))
import B as C exposing(X(..))
import D
f (Just (x::xs) as y) {a,b}=(-a.x,f -b .key,(+) x 2)
g=\x->x-1",
        r"module A exposing (T(..), f, (|>))

import B as C exposing (X(..))
import D


f (Just (x :: xs) as y) { a, b } = ( -a.x, f -b .key, (+) x 2 )


g = \x -> x - 1
",
    );
}

#[test]
fn declarations_and_rows() {
    example(
        r"type T a=One a
 |Two
type alias R r=
 {r|x:Int, y:(Int,Int)}
f:R r -> Int
f r=r.x",
        r"type T a
    = One a
    | Two


type alias R r =
    { r | x : Int, y : ( Int, Int ) }


f : R r -> Int
f r = r.x
",
    );
    example(
        "f r={r|x=1,\n y=[2,\n 3]}",
        r"f r =
    { r
        | x = 1
        , y =
            [ 2
            , 3
            ]
    }
",
    );
}

#[test]
fn blocks_inside_blocks() {
    example(
        r"f x=
 let
  (a,b)=x
  c=1
 in case a of
  []->b
  y::ys->
    if y then c else if b then 2 else 3",
        r"f x =
    let
        ( a, b ) = x

        c = 1
    in
    case a of
        [] -> b

        y :: ys ->
            if y then c else if b then 2 else 3
",
    );
    example(
        "x=f (if a then\n 0 else if b then 1 else 2)",
        r"x =
    f
        (if a then
            0

         else if b then
            1

         else
            2
        )
",
    );
    example("x=let a=1 in a+1", "x = let a = 1 in a + 1\n");
}

#[test]
fn comments_and_literals_are_tokens() {
    example(
        "{-| Doc -}\nx= [1, -- one\n 2,{- nested {-hi-} -}3] -- end",
        r"{-| Doc -}
x =
    [ 1
    , -- one
      2
    , {- nested {-hi-} -} 3
    ] -- end
",
    );
    example(
        "y = [ {- note -} let\n                    x=2\n                 in x ]",
        "y =\n    [ {- note -}\n      let\n        x = 2\n      in\n      x\n    ]\n",
    );
    let literal = "\"\"\"a  \r\n   b\n-- c\n d\"\"\"";
    example(&format!("x={literal}"), &format!("x = {literal}\n"));
}

#[test]
fn kernel_syntax() {
    example(
        r"module A exposing(..)
infix left 5 (++)=append
append x y=x",
        r"module A exposing (..)


infix left 5 (++) = append


append x y = x
",
    );
}

#[test]
fn groups_and_pipelines() {
    example(
        "module A exposing (a,b,\n c)\na=\n f <| x\n  |> g 1 2\n  |> h",
        r"module A exposing
    ( a, b
    , c
    )


a =
    f <|
        x
            |> g 1 2
            |> h
",
    );
    example(
        "f x=if a\n && b then c else d",
        r"f x =
    if
        a
            && b
    then
        c

    else
        d
",
    );
}

#[test]
fn a_chain_breaks_before_its_loosest_operators() {
    example(
        r"f c d =
    c == 1 && d
    || c + 2 == 2
g c =
    '0' <= c && c <= '9'
      || String.contains x ('a' :: c
         ++ b)
h x = x ++ 1
  ++ 2 |> i <| x
  == 2 && y",
        r"f c d =
    c == 1 && d
        || c + 2 == 2


g c =
    '0' <= c && c <= '9'
        || String.contains x
            ('a'
                :: c
                ++ b
            )


h x =
    x ++ 1
        ++ 2
        |> i <|
        x
            == 2
            && y
",
    );
}

#[test]
fn module_and_section_comments() {
    example(
        "module A exposing(..)\n-- About A.\n\nimport B\nx=1\n-- NEXT\ny=2",
        "module A exposing (..)\n\n-- About A.\n\nimport B\n\n\nx = 1\n\n\n\n-- NEXT\n\n\ny = 2\n",
    );
}

#[test]
fn multiline_operands() {
    example("x=a+\n b", "x =\n    a\n        + b\n");
    example(
        "x=a ++ [1,\n 2]",
        "x =\n    a\n        ++\n            [ 1\n            , 2\n            ]\n",
    );
}

#[test]
fn a_let_must_start_to_the_left_of_its_definitions() {
    example(
        r"x = [ {- a comment -} (let
                             a=1
                        in a) ]
y = foo
   |> (let
          a=1
        in a) arg
z = [ -(let
          a=1
        in a) ]",
        r"x =
    [ {- a comment -}
      (let
        a = 1
       in
       a
      )
    ]


y =
    foo
        |>
            (let
                a = 1
             in
             a
            ) arg


z =
    [ -(let
            a = 1
        in
        a
       )
    ]
",
    );
}

#[test]
fn classes_instances_and_contexts() {
    example(
        r"class Eq a=>Shape a where
  area:a->Float
  {- The unit. -}
  unit:a->a
  unit x=x
instance (Eq a,Shape a) => Shape (List a) where
 area xs=
  List.sum (List.map area xs)
 -- Nothing to do.
 unit xs = xs
type Level=Low
 |High deriving(Ord)
type One = One deriving(Ord)
f:(Eq a,Ord a)=>a->a
f x=x
g : Ord a =>
 a
 -> a
g x=x",
        r"class Eq a => Shape a where
    area : a -> Float

    {- The unit. -}
    unit : a -> a
    unit x = x


instance (Eq a, Shape a) => Shape (List a) where
    area xs =
        List.sum (List.map area xs)

    -- Nothing to do.
    unit xs = xs


type Level
    = Low
    | High
    deriving (Ord)


type One = One deriving (Ord)


f : (Eq a, Ord a) => a -> a
f x = x


g :
    Ord a =>
    a
    -> a
g x = x
",
    );
}

#[test]
fn the_lines_of_a_do() {
    example(
        r"f x=do
       a<-Just 1 -- note
       -- alone
       b <- case x of
         1 -> Just 2
         _ -> Nothing


       let c = 3
       if c == b then Nothing
       else Just (a+b)
g=h<|do Just 1
i=do
   (x,_)  <-
      j
   let y = x in if y
    then k
    else [ do l,
     m ]
n=do
  (a -- why
   )
  [1,
   2]",
        r"f x =
    do
        a <- Just 1 -- note
        -- alone
        b <-
            case x of
                1 -> Just 2

                _ -> Nothing

        let c = 3
        if c == b then
            Nothing

        else
            Just (a + b)


g =
    h <|
        do
            Just 1


i =
    do
        ( x, _ ) <-
            j
        let
            y = x
        in
        if y then
            k

        else
            [ do
                l
            , m
            ]


n =
    do
        (
            a -- why
        )
        [ 1
        , 2
        ]
",
    );
}
