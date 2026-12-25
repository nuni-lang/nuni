module Main exposing (main)

-- Lookups and validation: small `Maybe` and `Result` values going through many calls.

import Dict exposing (Dict)


type Problem
    = Missing Int
    | Negative Int


find : Int -> Dict Int Int -> Result Problem Int
find key prices =
    case Dict.get key prices of
        Nothing ->
            Err (Missing key)

        Just price ->
            if price < 0 then
                Err (Negative price)

            else
                Ok price


total : Dict Int Int -> Int -> Int -> Result Problem Int
total prices key left =
    if left == 0 then
        Ok 0

    else
        find key prices
            |> Result.andThen
                (\price -> Result.map (\rest -> modBy 1000003 (rest + price)) (total prices (key + 7) (left - 1)))


run : Dict Int Int -> Int -> Int -> Int -> Int
run prices n good bad =
    if n == 0 then
        good * 1000 + modBy 1000 bad

    else
        case total prices (modBy 1000 n) 5 of
            Ok sum ->
                run prices (n - 1) (modBy 1000003 (good + sum)) bad

            Err (Missing key) ->
                run prices (n - 1) good (bad + key)

            Err (Negative price) ->
                run prices (n - 1) good (bad - price)


main : String
main =
    let
        price i =
            if modBy 97 i == 0 then
                -i

            else
                i * 3
    in
    run (Dict.fromList (List.map (\i -> ( i, price i )) (List.range 1 1010))) 400000 0 0
        |> String.fromInt
