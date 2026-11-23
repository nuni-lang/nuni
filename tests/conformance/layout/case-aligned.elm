-- nuni-test: layout.case, layout.indent
-- expect: accept
module Main exposing (..)


f x =
    case x of
        0 ->
            "zero"

        n ->
            if n > 0 then
                "pos"

            else
                "neg"
