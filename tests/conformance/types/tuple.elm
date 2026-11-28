-- nuni-test: types.tuple
-- expect: accept
-- expect-type: t : (elm/core:Basics.Int, elm/core:String.String)
-- expect-type: u : (elm/core:Basics.Float, elm/core:Char.Char, ())
-- expect-resolved: t = ;
-- expect-resolved: u = ;
module Main exposing (..)


t : ( Int, String )
t =
    ( 1, "a" )


u =
    ( 1.5, 'c', () )
