module Main exposing (main)

-- Sort one permutation, then walk the same list in order on every pass.


walks : Int -> List Int -> Int -> Int
walks remaining xs hash =
    if remaining == 0 then
        hash

    else
        walks (remaining - 1) xs (List.foldl (\x h -> 31 * h + x) hash xs)


main : String
main =
    List.range 0 131071
        |> List.map (\i -> modBy 131072 (i * 7919))
        |> List.sort
        |> (\xs -> walks 32 xs 1)
        |> String.fromInt
