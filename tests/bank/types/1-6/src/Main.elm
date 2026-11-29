-- expect: accept
-- expect-type: v1 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v9 : elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v1 = elm/core:Basics.eq,elm/core:Maybe.Nothing ; elm/core:Basics.eq(_,_)
-- expect-resolved: v3 = app:Main.A,app:Main.v1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v9 = app:Main.B,app:Main.v3,elm/core:Basics.append,elm/core:List.cons,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:List.cons(_,elm/core:List.cons(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Maybe String
v1 =
    if (({ a = 41, b = "s14" }).a == 46) then
        Nothing

    else
        Nothing


v3 p2 =
    case v1 of
        Just x4 ->
            53

        Nothing ->
            case (A p2) of
                A n5 ->
                    (19 + n5)

                B s6 ->
                    p2

                C ->
                    p2


v9 : Bool -> List Int -> R
v9 p7 p8 =
    let
        l10 =
            []
    in
    case (B "s5") of
        A n11 ->
            let
                l13 =
                    ((v3 n11) :: (44 :: p8))
            in
            { a = 68, b = ({ a = n11, b = "s53" }).b }

        B s12 ->
            let
                l14 =
                    (B s12)
            in
            { a = (List.length l10), b = "s16" }

        C ->
            case Nothing of
                Just x15 ->
                    { a = 32, b = ("s25" ++ "s25") }

                Nothing ->
                    { a = (String.length "s78"), b = "s3" }
