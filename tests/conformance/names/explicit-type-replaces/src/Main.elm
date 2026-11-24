-- nuni-test: names.import.ambiguous
-- expect: accept
module Main exposing (..)

-- The second explicit `T` replaces the first: `T` is `B.T`, not ambiguous.
import A exposing (T)
import B exposing (T)


f : T -> ()
f t =
    ()
