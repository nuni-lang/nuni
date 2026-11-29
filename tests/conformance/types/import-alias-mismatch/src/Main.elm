-- nuni-test: types.import
-- expect: reject types
-- expect-region: 8:5-8:27
module Main exposing (..)

import Lib exposing (Box(..), Point)


x : Point
x =
    { x = Box "s", y = 1 }
