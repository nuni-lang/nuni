-- nuni-test: types.import
-- expect: reject types
module Main exposing (..)

import Lib exposing (Box(..))


y =
    case Box 1 of
        Box "a" ->
            1

        _ ->
            2
