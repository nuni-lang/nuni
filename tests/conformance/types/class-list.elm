-- nuni-test: types.class
-- expect: accept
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
