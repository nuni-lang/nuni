-- expect: reject types
-- expect-region: 35:73-35:76
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> String -> Int
v3 p1 p2 =
    (List.length [])


v5 p4 =
    True


v8 : Bool -> List Int -> R
v8 p6 p7 =
    let
        l9 =
            []
    in
    case (B "s5") of
        A n10 ->
            let
                l12 =
                    ((v3 { a = n10, b = "s69" } "s61") :: [ n10, (n10 + "x") ])
            in
            let
                l13 =
                    (String.fromInt n10)
            in
            case (B (l13 ++ l13)) of
                A n14 ->
                    { a = n10, b = l13 }

                B s15 ->
                    { a = n10, b = l13 }

                C ->
                    { a = n10, b = (String.fromInt 92) }

        B s11 ->
            if True then
                { a = 54, b = ("s73" ++ "s69") }

            else
                { a = (v3 { a = 65, b = "s76" } "s82"), b = (String.fromInt 16) }

        C ->
            if p6 then
                { a = 97, b = "s61" }

            else
                { a = 64, b = "s3" }


v16 =
    let
        l17 =
            { a = (v3 { a = 30, b = "s37" } "s7"), b = ("s90" ++ "s92") }
    in
    ((List.length []) == 86)


v20 p18 p19 =
    let
        l21 =
            (B p18)
    in
    (B (String.fromInt 73))


v24 p22 p23 =
    case C of
        A n25 ->
            v16

        B s26 ->
            if v16 then
                v16

            else
                (v5 (v20 s26 Nothing))

        C ->
            case C of
                A n27 ->
                    (n27 < 85)

                B s28 ->
                    (not (v5 C))

                C ->
                    v16


v30 p29 =
    let
        l31 =
            if True then
                (v20 ("s8" ++ "s20") (Just "s49"))

            else
                (B ({ a = 48, b = "s41" }).b)
    in
    (Just ("s18" ++ "s11"))
