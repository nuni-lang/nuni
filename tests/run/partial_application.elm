module Main exposing (main)


add3 : Int -> Int -> Int -> Int
add3 a b c =
    a * 100 + b * 10 + c


apply : (a -> b) -> a -> b
apply f x =
    f x


twice : (a -> a) -> a -> a
twice f x =
    f (f x)


compose : (b -> c) -> (a -> b) -> a -> c
compose g f x =
    g (f x)


makeAdder : Int -> (Int -> Int)
makeAdder n =
    \x -> x + n


main : String
main =
    let
        p1 =
            add3 1

        p2 =
            p1 2

        p3 =
            add3 4 5

        show =
            String.fromInt
    in
    show (p2 3)
        ++ " "
        ++ show (p3 6)
        ++ " "
        ++ show (apply (add3 7 8) 9)
        ++ " "
        ++ show (twice (makeAdder 10) 1)
        ++ " "
        ++ show (compose (\x -> x * 2) (makeAdder 1) 5)
        ++ " "
        ++ show (List.foldl (+) 0 [ 1, 2, 3 ])
        ++ " "
        ++ List.foldr (++) "" [ "a", "b", "c" ]
        ++ " "
        ++ show (twice (twice ((*) 2)) 1)
        ++ " "
        ++ apply (++) "x" "y"
