-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> U -> Bool
v3 p1 p2 =
    if False then
        case C of
            A n4 ->
                ((String.length "s75") == ({ a = n4, b = "s57" }).a)

            B s5 ->
                False

            C ->
                (not (True && False))

    else
        case p2 of
            A n6 ->
                False

            B s7 ->
                False

            C ->
                True


v8 : R
v8 =
    { a = 96, b = ({ a = 94, b = "s8" }).b }


v9 : Int
v9 =
    case (Just ("s0" ++ "s31")) of
        Just x10 ->
            let
                l11 =
                    (x10 ++ ({ v8 | a = 10 }).b)
            in
            case (Just "s54") of
                Just x12 ->
                    (({ v8 | a = 41 }).a + ({ a = 70, b = "s19" }).a)

                Nothing ->
                    (List.length (73 :: []))

        Nothing ->
            88


v13 : Bool
v13 =
    if ((v8).a == 49) then
        let
            l14 =
                ((String.length "s80") ) < v9)
        in
        case (B ({ a = 65, b = "s55" }).b) of
            A n15 ->
                (50 < (53 + 44))

            B s16 ->
                l14

            C ->
                l14

    else
        False


v17 : Bool
v17 =
    case Nothing of
        Just x18 ->
            (v3 Nothing (A 31))

        Nothing ->
            let
                l19 =
                    (List.length [ v9, 36 ])
            in
            (v3 (Just "s48") (A 83))
