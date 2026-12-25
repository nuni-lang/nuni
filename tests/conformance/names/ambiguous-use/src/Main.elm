-- elmx-test: names.import.ambiguous
-- expect: reject names
-- expect-region: 8:5-8:6
module Main exposing (..)

import A exposing (..)
import B exposing (..)


y =
    x
