module Main exposing (main)

-- Loops that count a list ask for its size; those that do anything else stay loops.

update : Int -> List Int -> List Int
update i xs =
    if i >= List.length xs then xs else update (i + 3) (List.set i (i * 7) xs)

mine : Int -> List a -> Int
mine n xs =
    case xs of
        [] -> n
        _ :: rest -> mine (n + 1) rest

evens : Int -> List Int -> Int
evens n xs =
    case xs of
        [] -> n
        x :: rest -> evens (if modBy 2 x == 0 then n + 1 else n) rest

twos : Int -> List Int -> Int
twos n xs =
    case xs of
        [] -> n
        _ :: rest -> twos (n + 2) rest

main : String
main =
    let
        xs = update 0 (List.reverse (List.range 1 2000))
        ys = 5 :: 6 :: List.drop 3 xs
        few = List.reverse [ 3, 4, List.length ys ]
    in
    [ List.sum xs, List.length xs, List.length ys, mine 10 ys, mine 0 [], evens 0 ys, twos 1 ys
    , List.sum few, List.length (List.filter (\x -> x > 9) xs) ]
        |> List.map String.fromInt |> String.join " "
