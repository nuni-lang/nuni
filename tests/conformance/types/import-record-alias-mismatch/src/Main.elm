-- elmx-test: types.import
-- expect: reject types
-- expect-region: 7:16-7:27
module Main exposing (..)

import Lib


p =
    Lib.Point (Lib.Box "s") 0


q =
    Lib.greet { title = "t" }
