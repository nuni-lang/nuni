-- nuni-test: layout.case
-- expect: reject syntax
module Main exposing (..)


f x =
    case x of
        0 ->
            "zero"

         _ ->
            "other"
