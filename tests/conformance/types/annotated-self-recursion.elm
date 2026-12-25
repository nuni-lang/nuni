-- elmx-test: types.let.annotation
-- expect: reject types
-- regress: M4-ACC-F1
-- expect-region: 10:11-10:16
module Main exposing (..)


f : a -> Int
f x =
    if True then
        0

    else
        f [ x ]
