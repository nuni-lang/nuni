-- elmx-test: patterns.argument
-- expect: accept
-- expect-type: f : (elm/core:Basics.Int, t0) -> { t1 | z : elm/core:Basics.Int } -> app:Main.Wrap -> () -> elm/core:Basics.Int
-- expect-resolved: f = elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)


type Wrap
    = Wrap Int


f ( x, _ ) { z } (Wrap w) () =
    x + z + w
