module Main exposing (main)


count : Int -> Int -> Int
count n acc =
    if n == 0 then
        acc

    else
        count (n - 1) (acc + 1)


main : String
main =
    let
        build n acc =
            if n == 0 then
                acc

            else
                build (n - 1) (acc + n)
    in
    String.fromInt (count 1000000 0) ++ " " ++ String.fromInt (build 1000000 0)
