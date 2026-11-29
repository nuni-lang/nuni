-- nuni-test: imports.ambiguous
-- expect: reject imports
-- expect-region: 3:8-3:19
-- regress: ce73ad6
module Main exposing (..)

import Json.Decode


x =
    1
