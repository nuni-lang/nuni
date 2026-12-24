-- expect: accept
-- expect-type: v10 : { a : number0, b : elm/core:String.String }
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v20 : app:Main.U -> app:Main.U
-- expect-type: v21 : elm/core:Basics.Int
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v7 : elm/core:Basics.Bool -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v9 : app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v10 = elm/core:String.fromInt ;
-- expect-resolved: v11 = app:Main.A,app:Main.C,app:Main.v10,app:Main.v3,app:Main.v9,elm/core:Basics.add,elm/core:Basics.lt,elm/core:List.cons,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_) elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v20 = app:Main.A,app:Main.v11,elm/core:List.length ;
-- expect-resolved: v21 = app:Main.A,app:Main.v10,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,elm/core:Basics.add(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v3 = elm/core:Basics.and ; elm/core:Basics.and(_,_)
-- expect-resolved: v7 = elm/core:Basics.add,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v9 = app:Main.v3,elm/core:Basics.lt,elm/core:Maybe.Just ; elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | 
      B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> Bool -> List Int
v3 p1 p2 =
    if p2 then
        []

    else
        let
            l4 =
                (p2 && False)
        in
        []


v7 : Bool -> String -> Bool
v7 p5 p6 =
    ((String.length "s63") < (13 + 12))


v9 : U -> List Int
v9 p8 =
    (v3 (Just "s68") (83 < 59))


v10 =
    { a = 18, b = (String.fromInt 94) }


v11 : List Int
v11 =
    case (A (37 + 5)) of
        A n12 ->
            case Nothing of
                Just x14 ->
                    []

                Nothing ->
                    [ (54 + 75), (v10).a ]

        B s13 ->
            case C of
                A n15 ->
                    (n15 :: [])

                B s16 ->
                    []

                C ->
                    (v9 C)

        C ->
            case C of
                A n17 ->
                    (v3 (Just "s71") (n17 < 90))

                B s18 ->
                    []

                C ->
                    (v9 C)


v20 : U -> U
v20 p19 =
    (A (List.length v11))


v21 : Int
v21 =
    let
        l22 =
            (A 50)
    in
    case (A ({ v10 | a = 41 }).a) of
        A n23 ->
            case (A (String.length "s62")) of
                A n25 ->
                    (String.length ("s88" ++ "s19"))

                B s26 ->
                    48

                C ->
                    ((v10).a + 49)

        B s24 ->
            let
                l27 =
                    ((String.length s24) < 75)
            in
            (String.length ({ a = 70, b = "s55" }).b)

        C ->
            ((List.length []) + (33 + 48))
