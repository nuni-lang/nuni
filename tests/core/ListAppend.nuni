module Main exposing (main)

-- `++` adds to a list no one else holds, and must leave every other one as it was.


type alias R = { name : String, n : Int }

mk : Int -> R
mk i = { name = String.fromInt (i * 7), n = i }

show : List R -> String
show xs = String.fromInt (List.length xs) ++ " " ++ String.concat (List.map (\x -> x.name ++ ":" ++ String.fromInt x.n ++ " ") xs)

fresh : Int -> List R
fresh n = List.reverse (List.map mk (List.range 1 n))

grow : Int -> List R -> List R
grow n xs = if n == 0 then xs else grow (n - 1) (xs ++ [ mk n ])

mine : List a -> List a -> List a
mine xs ys =
    case xs of
        x :: rest -> x :: mine rest ys
        [] -> ys

swapped : List a -> List a -> List a
swapped xs ys =
    case xs of
        x :: rest -> x :: swapped ys rest
        [] -> ys

both : List a -> List a -> List a
both xs ys =
    case xs of
        x :: rest -> x :: x :: both rest ys
        [] -> ys

main : String
main =
    let
        a = fresh 3
        b = fresh 5
        t = List.drop 2 b
        ab = a ++ b
        ba = b ++ a
        g = grow 6 a
        g2 = grow 3 t
    in
    String.join "\n"
        [ show ab, show ba, show (a ++ a), show (t ++ a), show (a ++ t), show ([] ++ a), show (a ++ []), show g, show g2
        , show (mine a b), show (mine b t), show (swapped a b), show (both a t), show (grow 2 []), show (mk 9 :: a ++ mk 8 :: t)
        , show (List.concat [ a, b, t ]), show a, show b, show t, show ab
        , String.fromInt (List.sum (List.append (List.range 1 10) [ 5 ])), Debug.toString (List.foldl (\i acc -> acc ++ [ i, i ]) [] [ 1, 2, 3 ]) ]
