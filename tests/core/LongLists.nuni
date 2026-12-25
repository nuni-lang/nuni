module Main exposing (main)


main : String
main =
    let
        xs =
            List.range 1 100000

        ys =
            List.map2 (+) xs (List.reverse xs)

        sorted =
            List.sort (List.reverse xs)
    in
    String.join " "
        (List.map String.fromInt
            [ List.length (List.map identity xs)
            , List.foldr (+) 0 ys
            , List.sum (List.take 90000 sorted)
            , List.length (List.map5 (\a b c d e -> a + b + c + d + e) xs xs xs xs xs)
            , List.length (List.append xs xs)
            , String.length (String.filter Char.isAlpha (String.repeat 100000 "a0"))
            , String.length (String.map Char.toUpper (String.repeat 100000 "é"))
            ]
        )
