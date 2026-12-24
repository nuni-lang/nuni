module Tree exposing
    (..)


type Tree a
    = Tree a (Forest a)


type alias Forest a =
    List (Tree a)


map predicate (Tree a forest) =
    Tree (predicate a) <| forestMap predicate forest


map2 predicate (Tree a1 f1) (Tree a2 f2) =
    Tree (predicate a1 a2) <| forestMap2 predicate f1 f2


forestMap predicate =
    List.map (map predicate)


forestMap2 predicate =
    List.map2 (map2 predicate)
