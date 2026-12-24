-- elmx-test: types.import
-- expect: reject types
-- expect-region: 8:5-8:13
module Main exposing (..)

import Lib


x : String
x =
    Lib.id 1
