module Main exposing (main)

-- A red-black tree through elm/core's Dict: path copying, and in-place reuse when unshared.

import Dict exposing (Dict)


fill : Int -> Dict Int Int -> Dict Int Int
fill n dict =
    if n == 0 then
        dict

    else
        fill (n - 1) (Dict.insert (modBy 1000003 (n * 7919)) n dict)


main : String
main =
    fill 1000000 Dict.empty
        |> Dict.foldl (\k v acc -> modBy 1000000007 (acc + k * v)) 0
        |> String.fromInt
