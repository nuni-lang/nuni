-- elmx-test: grammar.expr.paren
-- expect: accept
-- expect-type: add : t0 -> t0 -> t0
-- expect-type: sub : t0 -> t0 -> t0
-- expect-type: u : ()
-- expect-resolved: add = elm/core:Basics.add ;
-- expect-resolved: sub = elm/core:Basics.sub ;
-- expect-resolved: u = ;
module Main exposing (..)


u =
    ()


add =
    (+)


sub =
    (-)
