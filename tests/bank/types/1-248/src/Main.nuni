-- expect: reject types
-- expect-region: 22:48-22:51
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> List Int
v2 p1 =
    let
        l3 =
            let
                l4 =
                    { a = 28, b = ({ a = (82 + "x"), b = "s65" }).b }
            in
            case (Just ("s33" ++ "s22")) of
                Just x5 ->
                    x5

                Nothing ->
                    (String.fromInt (l4).a)
    in
    if True then
        if (not (34 == 8)) then
            (List.map (\e6 -> ({ a = 48, b = "s4" }).a) [ 18, 11 ])

        else
            (List.map (\e7 -> 44) p1)

    else
        let
            l8 =
                (Just l3)
        in
        p1


v11 : U -> Bool -> R
v11 p9 p10 =
    case (A (6 + 64)) of
        A n12 ->
            case p9 of
                A n14 ->
                    { a = 17, b = "s39" }

                B s15 ->
                    { a = 61, b = ({ a = n12, b = "s46" }).b }

                C ->
                    { a = (String.length "s27"), b = "s1" }

        B s13 ->
            { a = ({ a = 80, b = s13 }).a, b = ("s95" ++ s13) }

        C ->
            if False then
                { a = 31, b = ({ a = 91, b = "s88" }).b }

            else
                { a = 27, b = (String.fromInt 7) }


v16 : String
v16 =
    "s13"


v18 p17 =
    { a = ({ a = 36, b = v16 }).a, b = v16 }


v19 =
    ((String.length "s15") == ({ a = 31, b = v16 }).a)


v21 p20 =
    ((String.length v16) + (String.length v16))


v24 p22 p23 =
    p23
