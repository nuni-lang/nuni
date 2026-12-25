-- elmx-test: types.deriving, types.deriving.context
-- expect: accept
module Derive exposing (..)


type Tree a
    = Leaf
    | Node (Tree a) a (Tree a)
    deriving (Eq, Ord)


type Pair a b
    = Pair a b
    deriving (Eq)


same =
    (Node Leaf 1 Leaf) == Leaf


order =
    compare (Node Leaf 1.5 Leaf) Leaf


pairs x =
    (Pair x 1) == (Pair x 2)
