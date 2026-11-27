-- nuni-test: types.import
-- expect: reject types
module Main exposing (..)

import Lib


p =
    Lib.Point (Lib.Box "s") 0


q =
    Lib.greet { title = "t" }
