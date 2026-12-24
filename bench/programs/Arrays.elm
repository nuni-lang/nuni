module Main exposing (main)

-- Grow a buffer, overwrite every third entry and read the whole result.


import Array exposing (Array)


build : Int -> Array Int -> Array Int
build n array =
    if n == 0 then
        array

    else
        build (n - 1) (Array.push n array)


update : Int -> Array Int -> Array Int
update i array =
    if i >= Array.length array then
        array

    else
        update (i + 3) (Array.set i (i * 7) array)


main : String
main =
    build 2000000 Array.empty
        |> update 0
        |> Array.foldl (+) 0
        |> String.fromInt
