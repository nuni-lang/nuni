-- elmx-test: names.import.exposing
-- expect: accept
-- expect-type: x : elm/core:Dict.Dict elm/core:Basics.Int elm/core:Basics.Int -> ()
-- expect-resolved: x = ;
module Main exposing (..)

-- `Dict` exposes its type without constructors: `Dict(..)` brings none, and is no error.
import Dict exposing (Dict(..))


x : Dict Int Int -> ()
x d =
    ()
