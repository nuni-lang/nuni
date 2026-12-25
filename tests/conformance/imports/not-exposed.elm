-- elmx-test: imports.resolve, imports.not-found
-- expect: reject imports
-- expect-region: 4:8-4:19
module Main exposing (..)

-- elm/core has an `Elm.JsArray` module, but does not expose it.
import Elm.JsArray


x =
    1
