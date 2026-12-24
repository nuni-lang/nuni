-- expect: accept
-- expect-type: v2 : app:Main.U -> app:Main.U
-- expect-type: v8 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v9 : app:Main.U
-- expect-resolved: v2 = app:Main.B,app:Main.C,elm/core:Maybe.Nothing ;
-- expect-resolved: v8 = elm/core:Maybe.Just ;
-- expect-resolved: v9 = app:Main.A,app:Main.B,app:Main.C,app:Main.v2,elm/core:Basics.add,elm/core:Basics.lt,elm/core:List.length ; elm/core:Basics.add(_,_) elm/core:Basics.lt(_,_)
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
    case C of
        A n3 ->
            (B ({ a = 73, b = "s87" }).b)

        B s4 ->
            let
                l5 =
                    (B "s11")
            in
            case Nothing of
                Just x6 ->
                    l5

                Nothing ->
                    C

        C ->
            case Nothing of
                Just x7 ->
                    (B "s71")

                Nothing ->
                    p1


v8 =
    (Just ({ a = 95, b = "s25" }).b)


v9 : U
v9 =
    if ((List.length []) < (List.length [])) then
        case (v2 (B "s9")) of
            A n10 ->
                (A n10)

            B s11 ->
                C

            C ->
                C

    else
        (A (34 + 8))
