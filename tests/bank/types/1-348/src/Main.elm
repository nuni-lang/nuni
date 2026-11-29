-- expect: reject types
-- expect-region: 22:38-22:39
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    case (B ({ a = 46, b = "s25" }).b) of
        A n3 ->
            (B "s52")

        B s4 ->
            (A ({ a = 80, b = (s4 ++ 1) }).a)

        C ->
            (A ({ a = 45, b = "s45" }).a)


v5 =
    let
        l6 =
            ({ a = 91, b = "s88" }).b
    in
    27


v8 : Int -> R
v8 p7 =
    let
        l9 =
            False
    in
    { a = (String.length "s86"), b = ({ a = 93, b = "s48" }).b }


v10 : String
v10 =
    "s45"


v13 p11 p12 =
    if (v5 < (v5 + 83)) then
        (v5 < v5)

    else
        case (B (v10 ++ v10)) of
            A n14 ->
                False

            B s15 ->
                True

            C ->
                True
