-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v16 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v21 : elm/core:String.String
-- expect-type: v8 : t0 -> { t1 | a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-resolved: v1 = app:Main.B,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.length ;
-- expect-resolved: v16 = app:Main.B,elm/core:Basics.not,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v21 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),elm/core:Basics.append(_,_))
-- expect-resolved: v8 = app:Main.A,app:Main.C,app:Main.v1,elm/core:Basics.and,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.lt(_,_)) elm/core:Basics.lt(_,_)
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
    case (B ({ a = 67, b = "s70" }).b) of
        A n2 ->
            44

        B s3 ->
            let
                l4 =
                    (List.length [ 4, 70 ])
            in
            (String.length s3)

        C ->
            case Nothing of
                Just x5 ->
                    (List.length [])

                Nothing ->
                    26


v8 p6 p7 =
    let
        l9 =
            let
                l10 =
                    C
            in
            case Nothing of
                Just x11 ->
                    "s79"

                Nothing ->
                    ({ p7 | a = v1 }).b
    in
    case (Just "s35") of
        Just x12 ->
            case (A ({ a = 94, b = "s49" }).a) of
                A n13 ->
                    (not (65 < n13))

                B s14 ->
                    True

                C ->
                    False

        Nothing ->
            case (Just (p7).b) of
                Just x15 ->
                    False

                Nothing ->
                    (False && (21 < v1))


v16 =
    case (B ({ a = 73, b = "s70" }).b) of
        A n17 ->
            ((String.length "s38") :: (List.map (\e19 -> 33) []))

        B s18 ->
            if (not False) then
                []

            else
                []

        C ->
            case Nothing of
                Just x20 ->
                    (91 :: [])

                Nothing ->
                    []


v21 =
    (("s36" ++ "s86") ++ ("s35" ++ "s96"))
