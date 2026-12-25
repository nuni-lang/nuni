-- elmx-test: types.call
-- expect: accept
-- expect-type: add : t0 -> t0 -> t0
-- expect-type: inc : t0 -> t0
-- expect-type: x : t0
-- expect-type: z : t0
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
