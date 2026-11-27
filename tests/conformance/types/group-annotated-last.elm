-- nuni-test: types.let.annotation, types.def
-- expect: accept
module Main exposing (..)


g : a -> a
g x =
    (\_ -> h x) (h 1)


h y =
    g y
