-- expect: accept
-- expect-type: x : number0 -> t1
-- expect-type: f : t0 -> t1
-- expect-type: g : t0 -> t1
module Main exposing (..)


x =
    \_ -> x 1


f a =
    g a


g =
    f
