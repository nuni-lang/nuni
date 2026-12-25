-- elmx-test: names.import.exposing
-- expect: reject names
module Main exposing (..)

-- `Json.Decode.Value` is an alias: it has no constructors to expose.
import Json.Decode exposing (Value(..))


x =
    1
