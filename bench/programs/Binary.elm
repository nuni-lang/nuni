module Main exposing (main)

-- Binary trees made, walked and dropped: allocation.


type Tree
    = Leaf
    | Node Tree Tree


make : Int -> Tree
make depth =
    if depth == 0 then
        Node Leaf Leaf

    else
        Node (make (depth - 1)) (make (depth - 1))


count : Tree -> Int
count tree =
    case tree of
        Leaf ->
            0

        Node a b ->
            1 + count a + count b


loop : Int -> Int -> Int
loop n total =
    if n == 0 then
        total

    else
        loop (n - 1) (total + count (make 16))


main : String
main =
    String.fromInt (loop 100 0)
