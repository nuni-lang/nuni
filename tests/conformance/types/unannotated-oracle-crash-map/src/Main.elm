-- nuni-test: types.let
-- expect: accept
-- ledger: unannotated-oracle-crash-map
module Main exposing (..)

-- Unannotated code (miyamoen/tree-with-zipper, annotations stripped and reduced) on which
-- elm 0.19.1 crashes (`Map.!: given key is not an element in the map`); nuni accepts it.

import Tree.Zipper


x =
    Tree.Zipper.map
