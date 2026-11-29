-- expect: reject types
-- expect-region: 32:42-32:45
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> R
v2 p1 =
    { a = (String.length p1), b = p1 }


v3 =
    let
        l4 =
            ({ a = 88, b = "s82" }).b
    in
    case (A ({ a = 14, b = l4 }).a) of
        A n5 ->
            16

        B s6 ->
            if ((List.length []) < ({ a = 36, b = l4 }).a) then
                ((String.length "s14") + "x")

            else
                45

        C ->
            ((String.length "s15") + ({ a = 31, b = l4 }).a)


v8 p7 =
    ((v2 "s64")).a
