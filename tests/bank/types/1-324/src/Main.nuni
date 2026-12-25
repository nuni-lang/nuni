-- expect: reject types
-- expect-region: 31:25-31:28
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> Bool -> R
v3 p1 p2 =
    case (A (6 + 64)) of
        A n4 ->
            case p1 of
                A n6 ->
                    { a = 17, b = "s39" }

                B s7 ->
                    { a = 61, b = ({ a = n4, b = "s46" }).b }

                C ->
                    { a = (String.length "s27"), b = "s1" }

        B s5 ->
            { a = (79 + "x"), b = s5 }

        C ->
            if (not (45 < 28)) then
                { a = ({ a = 3, b = "s60" }).a, b = ({ a = 25, b = "s91" }).b }

            else
                { a = 89, b = ({ a = 89, b = "s7" }).b }


v8 : String
v8 =
    "s13"


v10 p9 =
    { a = ({ a = 36, b = v8 }).a, b = v8 }


v11 =
    ((String.length "s15") == ({ a = 31, b = v8 }).a)


v13 p12 =
    ((String.length v8) + (String.length v8))


v16 p14 p15 =
    p15


v17 =
    case C of
        A n18 ->
            if v11 then
                [ n18, (String.length "s71") ]

            else
                []

        B s19 ->
            let
                l20 =
                    (Just "s4")
            in
            [ (String.length "s89"), 14 ]

        C ->
            (List.map (\e21 -> ({ a = 2, b = "s86" }).a) [])
