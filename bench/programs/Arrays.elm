module Main exposing (main)

-- Grow a buffer, overwrite every third entry and read the whole result.


build : Int -> List Int -> List Int
build n xs =
    if n == 0 then
        xs

    else
        build (n - 1) (List.push n xs)


update : Int -> List Int -> List Int
update i xs =
    case List.get i xs of
        Nothing ->
            xs

        Just _ ->
            update (i + 3) (List.set i (i * 7) xs)


main : String
main =
    build 2000000 []
        |> update 0
        |> List.foldl (+) 0
        |> String.fromInt
