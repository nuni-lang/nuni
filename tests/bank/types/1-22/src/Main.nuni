-- expect: reject types
-- expect-region: 28:40-28:41
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> Int -> Bool
v3 p1 p2 =
    case (Just ("s80" ++ "s53")) of
        Just x4 ->
            case (A p2) of
                A n5 ->
                    (p2 < (68 + n5))

                B s6 ->
                    ((not True) && False)

                C ->
                    ((True && True) && 1)

        Nothing ->
            let
                l7 =
                    (B ("s5" ++ "s95"))
            in
            ((89 < p2) && (53 < 44))


v10 p8 p9 =
    (String.fromInt p9)


v12 : U -> Maybe String
v12 p11 =
    Nothing


v14 p13 =
    case (v12 p13) of
        Just x15 ->
            (v3 { a = 79, b = "s8" } (String.length "s25"))

        Nothing ->
            if ((String.length "s78") == 3) then
                True

            else
                ((69 == 27) && (v3 { a = 65, b = "s14" } 76))


v18 : R -> U -> Bool
v18 p16 p17 =
    (v14 (B "s97"))


v21 : Int -> Int -> Bool
v21 p19 p20 =
    (v3 { a = p19, b = "s72" } (String.length "s62"))


v22 =
    { a = 90, b = (String.fromInt 12) }
