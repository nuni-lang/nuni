-- expect: reject types
-- expect-region: 38:35-38:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    "s18"


v2 =
    if True then
        case (B v1) of
            A n3 ->
                (String.length (String.fromInt n3))

            B s4 ->
                45

            C ->
                79

    else
        let
            l5 =
                []
        in
        if (18 < (String.length v1)) then
            case (Just (("s26" ++ 1) ++ "s91")) of
                Just x6 ->
                    (List.length [])

                Nothing ->
                    (String.length (v1 ++ v1))

        else
            (List.length [ 60, 67 ])


v7 : Bool
v7 =
    True


v8 =
    v7


v11 p9 p10 =
    let
        l12 =
            case (Just v1) of
                Just x13 ->
                    (B ({ a = v2, b = "s89" }).b)

                Nothing ->
                    C
    in
    (List.map (\e14 -> (String.length "s50")) [])
