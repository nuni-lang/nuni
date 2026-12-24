-- elmx-test: names.import.ambiguous
-- expect: accept
-- expect-type: y : number0
-- expect-resolved: y = ;
module Main exposing (..)

-- `x` and `T` mean two items each, but are never used.
import A exposing (..)
import B exposing (..)


y =
    1
