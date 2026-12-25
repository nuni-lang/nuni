-- nuni-test: types.import
-- expect: reject types
-- expect-region: 8:9-8:16
module Main exposing (..)

import Lib exposing (Box(..))


y =
    case Box 1 of
        Box "a" ->
            1

        _ ->
            2
