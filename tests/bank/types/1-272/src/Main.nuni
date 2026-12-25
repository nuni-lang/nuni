-- expect: reject types
-- expect-region: 23:45-23:46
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
    let
        l3 =
            if True then
                (A (34 + 8))

            else
                (B ({ a = 55, b = ("s77" ++ 1) }).b)
    in
    (Just ({ a = 4, b = "s26" }).b)


v4 : R
v4 =
    { a = ({ a = 53, b = "s63" }).a, b = ("s36" ++ "s92") }


v6 p5 =
    let
        l7 =
            (not True)
    in
    ((String.length "s6") < (List.length []))


v8 : Int
v8 =
    if ((True && False) && False) then
        if True then
            case (B ("s38" ++ "s87")) of
                A n9 ->
                    n9

                B s10 ->
                    (String.length s10)

                C ->
                    (List.length (80 :: []))

        else
            (v4).a

    else
        let
            l11 =
                []
        in
        if False then
            let
                l12 =
                    "s31"
            in
            (v4).a

        else
            let
                l13 =
                    { v4 | a = 4 }
            in
            if (v6 (Just "s25")) then
                60

            else
                (48 + (String.length "s2"))


v14 =
    (v6 Nothing)


v17 p15 p16 =
    (String.fromInt 89)


v20 : Maybe String -> List Int -> Maybe String
v20 p18 p19 =
    if v14 then
        (Just ({ v4 | a = 40 }).b)

    else
        p18
