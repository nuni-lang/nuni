-- nuni-test: patterns.destructure
-- expect: accept
-- expect-type: f : (elm/core:Basics.Int, elm/core:Basics.Int) -> app:Main.Wrap -> elm/core:Basics.Int
-- expect-resolved: f = elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)


type Wrap
    = Wrap Int


f p q =
    let
        ( a, b ) =
            p

        (Wrap c) =
            q
    in
    a + b + c
