-- nuni-test: grammar.pattern.literal
-- expect: accept
-- expect-type: f : () -> (t0, t1) -> { t2 | x : t3, y : t4 } -> t0
-- expect-type: g : app:Main.Wrap -> elm/core:Basics.Int
-- expect-resolved: f = ;
-- expect-resolved: g = ;
module Main exposing (..)


type Wrap
    = Wrap Int


f ( ) (( a, _ ) as pair) { x, y } =
    a


g (Wrap w) =
    w
