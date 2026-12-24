module Main exposing (main)


type Token
    = Num Int
    | Word String
    | Pair Token Token


classify : List Int -> String
classify xs =
    case xs of
        [] ->
            "empty"

        [ 0 ] ->
            "zero"

        [ x ] ->
            "one " ++ String.fromInt x

        [ 1, 2 ] ->
            "one-two"

        1 :: _ :: rest ->
            "from one, then " ++ String.fromInt (List.length rest)

        _ :: _ ->
            "other"


token : Token -> String
token t =
    case t of
        Num 0 ->
            "nought"

        Num n ->
            String.fromInt n

        Word "" ->
            "blank"

        Word w ->
            w

        Pair (Num a) (Num b) ->
            String.fromInt (a + b)

        Pair a b ->
            "(" ++ token a ++ " " ++ token b ++ ")"


firstTwo : List String -> String
firstTwo xs =
    case xs of
        (a :: b :: _) as all ->
            a ++ b ++ String.fromInt (List.length all)

        _ ->
            "short"


main : String
main =
    classify []
        ++ ", "
        ++ classify [ 0 ]
        ++ ", "
        ++ classify [ 7 ]
        ++ ", "
        ++ classify [ 1, 2 ]
        ++ ", "
        ++ classify [ 1, 5, 6, 7 ]
        ++ ", "
        ++ classify [ 2, 3 ]
        ++ " | "
        ++ token (Num 0)
        ++ " "
        ++ token (Word "")
        ++ " "
        ++ token (Pair (Num 2) (Num 3))
        ++ " "
        ++ token (Pair (Word "a") (Pair (Num 0) (Word "b")))
        ++ " | "
        ++ firstTwo [ "x", "y", "z" ]
        ++ " "
        ++ firstTwo [ "x" ]
