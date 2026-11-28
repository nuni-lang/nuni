-- nuni-test: layout.case, layout.indent
-- expect: accept
-- expect-type: f : elm/core:Basics.Int -> elm/core:String.String
-- expect-resolved: f = elm/core:Basics.gt ; elm/core:Basics.gt(_,_)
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
