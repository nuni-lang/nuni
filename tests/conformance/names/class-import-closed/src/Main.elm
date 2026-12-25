-- elmx-test: names.method
-- expect: reject names
-- expect-region: 3:20-3:28
module Main exposing (..)

import A exposing (Show(..))


main =
    "x"
