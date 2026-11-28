-- nuni-test: grammar.expr.access
-- expect: accept
-- expect-type: r : { a : { b : number0 } }
-- expect-type: x : number0
-- expect-type: y : elm/core:List.List { b : number0 }
-- expect-resolved: r = ;
-- expect-resolved: x = app:Main.r ;
-- expect-resolved: y = app:Main.r,elm/core:List.map ;
module Main exposing (..)


r =
    { a = { b = 1 } }


x =
    r.a.b


y =
    List.map .a [ r ]
