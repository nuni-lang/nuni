-- nuni-test: types.import
-- expect: reject types
module Main exposing (..)

import Lib exposing (Box(..), Point)


x : Point
x =
    { x = Box "s", y = 1 }
