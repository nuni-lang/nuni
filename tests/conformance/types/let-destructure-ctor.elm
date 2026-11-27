-- nuni-test: types.let.destructure
-- expect: accept
module Main exposing (..)


type Box e
    = Box { get : () -> List e }


mk : Box e
mk =
    Box { get = \_ -> [] }


h x =
    let
        (Box b) =
            mk
    in
    ( 1 :: b.get (), "s" :: (\u -> b.get u) () )
