-- nuni-test: names.port
-- expect: accept
port module Main exposing (..)

import Json.Decode


port incoming : (Json.Decode.Value -> msg) -> Sub msg
