-- expect: reject types
-- expect-region: 35:20-35:21
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    (List.map (\e4 -> (List.length [])) (55 :: []))


v5 : Maybe String
v5 =
    (Just "s55")


v6 : Bool
v6 =
    let
        l7 =
            (v3 (23 == 0) (B "s42"))
    in
    let
        l8 =
            { a = (List.length []), b = ("s87" ++ "s37") }
    in
    ((92 == 78) && 1)


v10 p9 =
    { a = (String.length "s30"), b = ({ a = 89, b = "s1" }).b }


v11 =
    if True then
        let
            l12 =
                (A 64)
        in
        case l12 of
            A n13 ->
                ((n13 == 94) && v6)

            B s14 ->
                (v6 && (True && False))

            C ->
                v6

    else
        v6
