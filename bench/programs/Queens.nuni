module Main exposing (main)

-- N-queens: lists, closures and pattern matching.


safe : Int -> Int -> List Int -> Bool
safe queen distance queens =
    case queens of
        [] ->
            True

        q :: rest ->
            (queen /= q)
                && (queen /= q + distance)
                && (queen /= q - distance)
                && safe queen (distance + 1) rest


solve : Int -> Int -> List (List Int)
solve size row =
    if row == 0 then
        [ [] ]

    else
        solve size (row - 1)
            |> List.concatMap
                (\queens ->
                    List.range 1 size
                        |> List.filter (\q -> safe q 1 queens)
                        |> List.map (\q -> q :: queens)
                )


main : String
main =
    String.fromInt (List.length (solve 11 11))
