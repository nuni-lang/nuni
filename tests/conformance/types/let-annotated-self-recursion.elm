-- elmx-test: types.let.annotation
-- expect: reject types
-- regress: M4-ACC-F1
-- expect-region: 11:23-11:26
module Main exposing (..)


g : Int
g =
    let
        f : a -> Int
        f x =
            let
                _ =
                    f "s"
            in
            0
    in
    f 1
