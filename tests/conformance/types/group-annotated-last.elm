-- nuni-test: types.let.annotation, types.def
-- expect: accept
-- expect-type: g : t0 -> t0
-- expect-type: h : t0 -> t0
-- expect-resolved: g = app:Main.h ;
-- expect-resolved: h = app:Main.g ;
module Main exposing (..)


g : a -> a
g x =
    (\_ -> h x) (h 1)


h y =
    g y
