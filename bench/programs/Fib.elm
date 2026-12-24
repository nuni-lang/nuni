module Main exposing (main)

-- Calls and integer arithmetic.


fib : Int -> Int
fib n =
    if n < 2 then
        n

    else
        fib (n - 1) + fib (n - 2)


main : String
main =
    String.fromInt (fib 40)
