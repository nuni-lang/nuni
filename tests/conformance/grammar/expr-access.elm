-- elmx-test: grammar.expr.access
-- expect: accept
-- expect-type: r : { a : { b : t0 } }
-- expect-type: x : t0
-- expect-type: y : elm/core:List.List { b : t0 }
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
