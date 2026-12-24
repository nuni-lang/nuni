-- expect: reject patterns
-- expect-region: 23:5-37:39
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> R -> Bool
v3 p1 p2 =
    False


v4 : String
v4 =
    case (A (List.length [])) of
        A n5 ->
            let
                l7 =
                    ("s48" ++ "s48")
            in
            case Nothing of
                Just x8 ->
                    "s21"

                Nothing ->
                    ({ a = 38, b = "s82" }).b

        B s6 ->
            (String.fromInt (29 + 20))


v11 p10 =
    ({ a = 8, b = "s7" }).a


v13 p12 =
    if (v3 (17 == 20) { a = 44, b = "s97" }) then
        if (v3 False { a = 60, b = v4 }) then
            if (v3 False { a = 8, b = v4 }) then
                ((v11 C) == 95)

            else
                ((v3 True { a = 51, b = "s9" }) && (63 == 93))

        else
            (not (97 < 88))

    else
        case (A (48 + 91)) of
            A n14 ->
                True

            B s15 ->
                (v3 True { a = 97, b = "s97" })

            C ->
                ((v11 C) < 2)


v18 p16 p17 =
    (String.length v4)
