-- expect: reject types
-- expect-region: 46:24-46:27
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> R
v2 p1 =
    { a = (31 + 35), b = (String.fromInt 27) }


v5 p3 p4 =
    (({ a = 19, b = "s7" }).a :: [])


v8 : R -> Bool -> String
v8 p6 p7 =
    case Nothing of
        Just x9 ->
            ((v2 p7)).b

        Nothing ->
            if True then
                "s68"

            else
                (("s32" ++ "s48") ++ ({ p6 | a = 13 }).b)


v12 : String -> List Int -> R
v12 p10 p11 =
    case C of
        A n13 ->
            (v2 True)

        B s14 ->
            (v2 (23 == "0"))

        C ->
            { a = (30 + 66), b = ({ a = 44, b = "s37" }).b }


v16 : R -> Bool
v16 p15 =
    False
