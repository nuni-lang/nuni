-- nuni-test: types.let.destructure
-- expect: accept
-- expect-type: h : t0 -> (elm/core:List.List number1, elm/core:List.List elm/core:String.String)
-- expect-type: mk : app:Main.Box t0
-- expect-resolved: h = app:Main.mk,elm/core:List.cons ; elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: mk = app:Main.Box ;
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
