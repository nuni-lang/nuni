module Main exposing (main)


fib : Int -> Int
fib n =
    if n < 2 then
        n

    else
        fib (n - 1) + fib (n - 2)


factorial : Int -> Int
factorial n =
    if n <= 1 then
        1

    else
        n * factorial (n - 1)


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


sumTo : Int -> Int -> Int
sumTo n acc =
    if n == 0 then
        acc

    else
        sumTo (n - 1) (acc + n)


main : String
main =
    String.fromInt (fib 20)
        ++ " "
        ++ String.fromInt (factorial 15)
        ++ " "
        ++ (if isEven 100 then
                "even"

            else
                "odd"
           )
        ++ " "
        ++ String.fromInt (sumTo 100000 0)
