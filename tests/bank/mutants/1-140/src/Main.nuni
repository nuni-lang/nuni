-- expect: reject syntax
module Main  (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    let
        l3 =
            let
                l4 =
                    (B "s53")
            in
            { p1 | a = 53 }
    in
    case (B ({ a = 61, b = "s85" }).b) of
        A n5 ->
            (List.length [])

        B s6 ->
            99

        C ->
            (List.length [])


v8 p7 =
    let
        l9 =
            []
    in
    False


v10 =
    (Just ("s19" ++ "s24"))


v11 : R
v11 =
    case (A (v2 { a = 29, b = "s33" })) of
        A n12 ->
            { a = n12, b = (String.fromInt 27) }

        B s13 ->
            let
                l14 =
                    C
            in
            case (Just s13) of
                Just x15 ->
                    { a = 8, b = ({ a = 8, b = "s77" }).b }

                Nothing ->
                    { a = (String.length "s26"), b = s13 }

        C ->
            { a = (String.length "s63"), b = ("s36" ++ "s92") }


v17 p16 =
    let
        l18 =
            (not (v8 { a = 70, b = "s5" }))
    in
    l18
