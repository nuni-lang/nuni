-- nuni-test: types.let
-- expect: accept
-- ledger: unannotated-oracle-crash
module Main exposing (..)

-- Unannotated code (microelm/elm-peg, annotations stripped and reduced) on which elm 0.19.1
-- crashes (index out of bounds in Data.Vector); nuni accepts it.

import Peg.Parse


x =
    Peg.Parse.parseRule
