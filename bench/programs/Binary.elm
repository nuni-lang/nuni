module Main exposing (main)

-- Two different walks keep construction from fusing with the consumer.


type Tree
    = Leaf
    | Node Tree Tree


make : Int -> Tree
make depth =
    -- A literal Node Leaf Leaf would put the bottom level in the constant pool.
    if depth < 0 then
        Leaf

    else
        Node (make (depth - 1)) (make (depth - 1))


count : Tree -> Int
count tree =
    case tree of
        Leaf ->
            0

        Node a b ->
            1 + count a + count b


terminals : Tree -> Int
terminals tree =
    case tree of
        Leaf ->
            0

        Node Leaf Leaf ->
            1

        Node a b ->
            terminals a + terminals b


loop : Int -> Int -> Int
loop n total =
    if n == 0 then
        total

    else
        let
            tree = make 16
        in
        loop (n - 1) (total + count tree + terminals tree)


main : String
main =
    String.fromInt (loop 100 0)
