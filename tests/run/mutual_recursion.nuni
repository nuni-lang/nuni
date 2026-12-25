module Main exposing (main)


isEven : Int -> Bool
isEven n =
    if n == 0 then
        True

    else
        isOdd (n - 1)


isOdd : Int -> Bool
isOdd n =
    if n == 0 then
        False

    else
        isEven (n - 1)


collatz : Int -> Int -> Int
collatz n steps =
    if n == 1 then
        steps

    else if modBy 2 n == 0 then
        collatz (n // 2) (steps + 1)

    else
        collatz (3 * n + 1) (steps + 1)


bool : Bool -> String
bool b =
    if b then
        "T"

    else
        "F"


main : String
main =
    let
        ping n =
            if n <= 0 then
                "ping"

            else
                pong (n - 1)

        pong n =
            if n <= 0 then
                "pong"

            else
                ping (n - 1)
    in
    bool (isEven 10)
        ++ bool (isOdd 7)
        ++ bool (isEven 7)
        ++ bool (isEven 1000)
        ++ " "
        ++ ping 4
        ++ " "
        ++ ping 5
        ++ " "
        ++ String.fromInt (collatz 27 0)
