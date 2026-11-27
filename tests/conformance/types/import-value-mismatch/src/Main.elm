-- nuni-test: types.import
-- expect: reject types
module Main exposing (..)

import Lib


x : String
x =
    Lib.id 1
