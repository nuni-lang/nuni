-- elmx-test: types.class
-- expect: accept
-- expect-type: f : t0 -> t0
-- expect-type: g : elm/core:List.List t0
-- expect-type: h : t0 -> t0
-- expect-type: k : elm/core:List.List (t0, t1)
-- expect-type: t : (t0, elm/core:String.String)
-- expect-resolved: f = ;
-- expect-resolved: g = app:Main.f ;
-- expect-resolved: h = ;
-- expect-resolved: k = app:Main.h ;
-- expect-resolved: t = app:Main.f ;
module Main exposing (..)


f : comparable -> comparable
f x =
    x


g =
    f [ 1, 2 ]


t =
    f ( 1, "a" )


h : appendable -> appendable
h x =
    x


k =
    h [ ( 1, 2 ) ]
