-- elmx-test: names.method
-- expect: reject names
-- expect-region: 3:20-3:22
module Main exposing (..)

import A exposing (eq)


main =
    "x"
