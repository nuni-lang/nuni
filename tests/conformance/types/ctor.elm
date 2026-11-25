-- nuni-test: types.ctor
-- expect: accept
module Main exposing (..)


type T a
    = T a
    | U


x =
    T 1


y : T String
y =
    U


z =
    ( T "a", T 1.5 )
