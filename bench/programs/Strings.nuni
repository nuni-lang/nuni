module Main exposing (main)

-- Building, splitting and joining text.


main : String
main =
    List.range 1 1000000
        |> List.map String.fromInt
        |> String.join ","
        |> String.split ","
        |> List.map String.length
        |> List.sum
        |> String.fromInt
