-- expect: accept
-- expect-type: v2 : app:Main.U -> elm/core:String.String
-- expect-type: v7 : elm/core:List.List elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v8 : elm/core:Basics.Bool
-- expect-resolved: v2 = elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_)
-- expect-resolved: v7 = app:Main.C ;
-- expect-resolved: v8 = elm/core:Basics.and,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(_,_) elm/core:Basics.and(_,elm/core:Basics.lt(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> String
v2 p1 =
    case Nothing of
        Just x3 ->
            ({ a = 36, b = "s10" }).b

        Nothing ->
            case (Just "s17") of
                Just x4 ->
                    (x4 ++ ({ a = 49, b = "s32" }).b)

                Nothing ->
                    ({ a = 19, b = "s49" }).b


v7 : List Int -> R -> U
v7 p5 p6 =
    C


v8 : Bool
v8 =
    if (not (False && False)) then
        case (Just "s47") of
            Just x9 ->
                (False && (21 < 21))

            Nothing ->
                True

    else
        False
