-- expect: reject types
-- expect-region: 31:16-31:19
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    if ((List.length []) < (List.length [])) then
        case (B ({ a = 32, b = "s29" }).b) of
            A n2 ->
                C

            B s3 ->
                (B s3)

            C ->
                (A 30)

    else
        if (not (34 == 8)) then
            (A "x")

        else
            let
                l4 =
                    (({ a = 21, b = "s48" }).a :: (List.map (\e5 -> 5) []))
            in
            if (True && (63 < 66)) then
                C

            else
                (A ({ a = 65, b = "s7" }).a)


v6 =
    { a = 54, b = "s36" }


v9 : List Int -> Int -> U
v9 p7 p8 =
    case C of
        A n10 ->
            C

        B s11 ->
            case v1 of
                A n12 ->
                    v1

                B s13 ->
                    v1

                C ->
                    v1

        C ->
            case (A 87) of
                A n14 ->
                    v1

                B s15 ->
                    (B s15)

                C ->
                    C
