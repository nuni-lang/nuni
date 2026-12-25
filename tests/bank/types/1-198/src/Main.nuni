-- expect: accept
-- expect-type: v11 : elm/core:Maybe.Maybe t0 -> app:Main.U
-- expect-type: v18 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:String.String -> t0 -> app:Main.U
-- expect-type: v7 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-resolved: v11 = app:Main.B,app:Main.C,elm/core:String.fromInt ;
-- expect-resolved: v18 = app:Main.v3,app:Main.v7,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
-- expect-resolved: v3 = app:Main.B,elm/core:String.fromInt ;
-- expect-resolved: v7 = app:Main.C,elm/core:Basics.not ;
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
    let
        l4 =
            (B p1)
    in
    (B (String.fromInt 73))


v7 p5 p6 =
    case C of
        A n8 ->
            True

        B s9 ->
            False

        C ->
            (not True)


v11 p10 =
    let
        l12 =
            case p10 of
                Just x13 ->
                    { a = 53, b = (String.fromInt 25) }

                Nothing ->
                    { a = 38, b = "s28" }
    in
    case (B "s25") of
        A n14 ->
            C

        B s15 ->
            (B "s85")

        C ->
            C


v18 : Maybe String -> Int -> Maybe String
v18 p16 p17 =
    if (v7 (v3 "s20" Nothing) { a = 55, b = "s77" }) then
        (Just ({ a = 5, b = "s40" }).b)

    else
        case p16 of
            Just x19 ->
                (Just "s44")

            Nothing ->
                p16
