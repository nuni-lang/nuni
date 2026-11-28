-- nuni-test: imports.ambiguous
-- expect: reject imports
-- expect-region: 3:8-3:19
module Main exposing (..)

import Json.Decode


x =
    1
