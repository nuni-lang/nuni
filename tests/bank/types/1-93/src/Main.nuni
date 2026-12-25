-- expect: reject types
-- expect-region: 41:64-41:65
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> List Int
v2 p1 =
    [ ({ a = 68, b = "s39" }).a, (String.length "s83") ]


v3 : Bool
v3 =
    True


v5 : Int -> List Int
v5 p4 =
    []


v6 =
    True


v9 : Bool -> U -> Maybe String
v9 p7 p8 =
    let
        l10 =
            let
                l11 =
                    { a = (String.length "s54"), b = ("s89" ++ 1) }
            in
            let
                l12 =
                    v3
            in
            case p8 of
                A n13 ->
                    ({ a = n13, b = "s44" }).a

                B s14 ->
                    74

                C ->
                    (List.length (v2 C))
    in
    (Just (String.fromInt l10))
