-- nuni-test: names.import.exposing
-- expect: accept
module Main exposing (..)

-- `Dict` exposes its type without constructors: `Dict(..)` brings none, and is no error.
import Dict exposing (Dict(..))


x : Dict Int Int -> ()
x d =
    ()
