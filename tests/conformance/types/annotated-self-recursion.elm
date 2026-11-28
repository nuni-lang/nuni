-- nuni-test: types.let.annotation
-- expect: reject types
-- regress: M4-ACC-F1
module Main exposing (..)


f : a -> Int
f x =
    if True then
        0

    else
        f [ x ]
