-- elmx-test: grammar.expr.paren
-- expect: accept
-- expect-type: acc : { t0 | x : t1 } -> t1
-- expect-type: add : number0 -> number0 -> number0
-- expect-type: n : number0
-- expect-type: sub : number0 -> number0 -> number0
-- expect-type: t : (number0, elm/core:String.String)
-- expect-type: u : ()
-- expect-resolved: acc = ;
-- expect-resolved: add = elm/core:Basics.add ;
-- expect-resolved: n = elm/core:Basics.negate ; elm/core:Basics.negate(_)
-- expect-resolved: sub = elm/core:Basics.sub ;
-- expect-resolved: t = ;
-- expect-resolved: u = ;
module Main exposing (..)


u =
    ()


add =
    (+)


sub =
    (-)


t =
    ( 1, "a" )


n =
    (-1)


acc =
    (.x)
