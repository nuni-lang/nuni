-- nuni-test: patterns.literal
-- expect: accept
-- expect-type: f : elm/core:Char.Char -> number0
-- expect-resolved: f = ;
module Main exposing (..)


f c =
    case c of
        '\u{0041}' ->
            1

        'A' ->
            2

        _ ->
            3
