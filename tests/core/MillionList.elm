module Main exposing (main)


-- Only the final two elements escape this call.
lastTwo : Int -> List Int
lastTwo n =
    let
        xs = List.range 1 n
    in
    List.drop (List.length xs - 2) xs


main : String
main =
    let
        kept = lastTwo 1000000
        ys = List.range 0 999999
    in
    Debug.toString (List.sum ys, List.drop 999997 ys, 42 :: kept)
