-- expect: accept
-- expect-type: v2 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : elm/core:Basics.Int
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-resolved: v2 = elm/core:String.length ;
-- expect-resolved: v3 = app:Main.C,elm/core:Maybe.Just,elm/core:String.length ;
-- expect-resolved: v7 = app:Main.v3,elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> List Int
v2 p1 =
    [ (String.length "s88"), 69 ]


v3 =
    case (Just ({ a = 63, b = "s6" }).b) of
        Just x4 ->
            case C of
                A n5 ->
                    ({ a = 46, b = x4 }).a

                B s6 ->
                    (String.length s6)

                C ->
                    (String.length ({ a = 39, b = "s73" }).b)

        Nothing ->
            ({ a = 44, b = "s80" }).a


v7 : Bool
v7 =
    (53 < v3)
