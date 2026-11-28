-- nuni-test: types.class
-- expect: accept
-- expect-type: f : comparable0 -> comparable0
-- expect-type: g : elm/core:List.List number0
-- expect-type: h : appendable0 -> appendable0
-- expect-type: k : elm/core:List.List (number0, number1)
-- expect-type: t : (number0, elm/core:String.String)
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
