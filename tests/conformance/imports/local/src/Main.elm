-- elmx-test: imports.resolve
-- expect: accept
-- expect-type: x : t0
-- expect-resolved: x = ;
module Main exposing (..)

import A.B
import Json.Decode


x =
    1
