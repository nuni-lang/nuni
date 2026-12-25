-- expect: reject patterns
-- expect-region: 22:5-35:18
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> String
v2 p1 =
    "s8"


v5 p3 p4 =
    case (B ({ a = 40, b = "s18" }).b) of
        B s7 ->
            let
                l8 =
                    []
            in
            if (({ a = 35, b = s7 }).a == (List.length p3)) then
                "s34"

            else
                (p4).b

        C ->
            "s64"


v10 p9 =
    C
