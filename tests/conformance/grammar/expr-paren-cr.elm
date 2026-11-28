-- nuni-test: grammar.expr.paren
-- expect: accept
-- expect-type: add : number0 -> number0 -> number0
-- expect-type: sub : number0 -> number0 -> number0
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
