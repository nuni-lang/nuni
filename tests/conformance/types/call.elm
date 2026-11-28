-- nuni-test: types.call
-- expect: accept
-- expect-type: add : number0 -> number0 -> number0
-- expect-type: inc : number0 -> number0
-- expect-type: x : number0
-- expect-type: z : number0
-- expect-resolved: add = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: inc = app:Main.add ;
-- expect-resolved: x = app:Main.add ;
-- expect-resolved: z = app:Main.inc ;
module Main exposing (..)


add a b =
    a + b


x =
    add 1 2


inc =
    add 1


z =
    inc 3
