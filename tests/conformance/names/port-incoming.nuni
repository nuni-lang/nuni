-- nuni-test: names.port
-- expect: accept
-- expect-type: incoming : (elm/json:Json.Encode.Value -> t0) -> elm/core:Platform.Sub.Sub t0
port module Main exposing (..)

import Json.Decode


port incoming : (Json.Decode.Value -> msg) -> Sub msg
