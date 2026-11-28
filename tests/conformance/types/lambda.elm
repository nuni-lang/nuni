-- nuni-test: types.lambda
-- expect: accept
-- expect-type: apply : (t0 -> t1) -> t0 -> t1
-- expect-type: y : number0
-- expect-resolved: apply = ;
-- expect-resolved: y = app:Main.apply,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)


apply =
    \f x -> f x


y =
    apply (\n -> n + 1) 2
