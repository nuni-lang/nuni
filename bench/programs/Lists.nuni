module Main exposing (main)

-- List pipelines: allocation, reuse and higher-order functions.


step : Int -> Int
step round =
    List.range 1 1000000
        |> List.map (\n -> n * 3 + round)
        |> List.filter (\n -> modBy 2 n == 0)
        |> List.foldl (+) 0


main : String
main =
    List.range 1 20
        |> List.map step
        |> List.sum
        |> String.fromInt
