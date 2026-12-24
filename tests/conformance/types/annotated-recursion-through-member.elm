-- elmx-test: types.let.annotation, types.def
-- expect: accept
-- regress: M4-ACC-F1
-- expect-type: f : t0 -> elm/core:Basics.Int
-- expect-type: h : t0 -> elm/core:Basics.Int
-- expect-resolved: f = app:Main.h ;
-- expect-resolved: h = app:Main.f ;
module Main exposing (..)


f : a -> Int
f x =
    if True then
        0

    else
        h [ x ]


h : b -> Int
h y =
    f y
