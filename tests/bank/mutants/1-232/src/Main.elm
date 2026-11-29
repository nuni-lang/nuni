-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    case Nothing of
        Just x2 ->
            if (False && (38 == 58)) then
                C

            else
                C

        Nothing ->
            case C of
                A n3 ->
                    (A (String.length "s19"))

                B s4 ->
                    C

                C ->
                    C


v6 p5 =
    case (Just "s25") of
        Just x7 ->
            { a = (p5 + 85), b = x7 }

        Nothing ->
            case Nothing of
                Just x8 ->
                    { a = (p5 + 34), b = "s55" }

                Nothing ->
                    { a = (String.length "s7"), b = ({ a = 4, b = "s26" }).b }


v9 : R
v9 =
    { a = ({ a = 53, b = "s63" }).a, b = ("s36" ++ "s92") }


v11 p10 =
    let
        l12 =
            (not True)
    in
    ((String.length "s6") < (List.length []))


v13 : Int
v13 =
    if ((True && False) && False) then
        if True then
            case (A 38) of
                A n14 ->
                    (String.length (String.fromInt 27))

                B s15 ->
                    1

                C ->
                    (List.length (80 :: []))

        else
            (v9).a

    else
        let
            l16 =
                []
        in
        if False then
            let
                l17 =
                    "s31"
            in
            (v9).a

        else
            let
                l18 =
                    { a = 4, b = "s13" }
            in
            (List.length [ 60, 67 ])


v19 : Bool
v19 =
    True


v20 =
    v19
