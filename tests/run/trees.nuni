module Main exposing (main)


type Tree
    = Leaf
    | Node Tree Int Tree


insert : Int -> Tree -> Tree
insert x t =
    case t of
        Leaf ->
            Node Leaf x Leaf

        Node l v r ->
            if x < v then
                Node (insert x l) v r

            else if x > v then
                Node l v (insert x r)

            else
                t


toList : Tree -> List Int
toList t =
    case t of
        Leaf ->
            []

        Node l v r ->
            toList l ++ [ v ] ++ toList r


depth : Tree -> Int
depth t =
    case t of
        Leaf ->
            0

        Node l _ r ->
            1 + max (depth l) (depth r)


size : Tree -> Int
size t =
    case t of
        Leaf ->
            0

        Node l _ r ->
            size l + 1 + size r


show : List Int -> String
show xs =
    "[" ++ List.foldr (\x acc -> String.fromInt x ++ (if acc == "]" then "" else ",") ++ acc) "]" xs


main : String
main =
    let
        small =
            List.foldl insert Leaf [ 5, 3, 8, 1, 4, 7, 9, 2, 6, 5 ]

        big =
            List.foldl insert Leaf (List.map (\i -> modBy 1000 (i * 7919)) (List.range 1 1000))
    in
    show (toList small)
        ++ " "
        ++ String.fromInt (depth small)
        ++ " "
        ++ String.fromInt (size big)
        ++ " "
        ++ String.fromInt (List.sum (toList big))
