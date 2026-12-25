-- elmx-test: imports.not-found
-- expect: reject imports
-- expect-region: 3:8-3:15
module Main exposing (..)

import Missing


x =
    1
