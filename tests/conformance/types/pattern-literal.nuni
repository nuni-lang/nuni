-- nuni-test: types.pattern.literal
-- expect: accept
-- expect-type: f : elm/core:Basics.Int -> elm/core:String.String
-- expect-type: g : elm/core:Char.Char -> elm/core:String.String
-- expect-resolved: f = ;
-- expect-resolved: g = ;
module Main exposing (..)


f n =
    case n of
        1 ->
            "one"

        _ ->
            "many"


g c =
    case c of
        'a' ->
            "x"

        _ ->
            "y"
