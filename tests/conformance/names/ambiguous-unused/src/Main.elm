-- nuni-test: names.import.ambiguous
-- expect: accept
module Main exposing (..)

-- `x` and `T` mean two items each, but are never used.
import A exposing (..)
import B exposing (..)


y =
    1
