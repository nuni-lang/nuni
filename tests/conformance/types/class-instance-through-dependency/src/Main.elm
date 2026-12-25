-- elmx-test: types.instance
-- expect: accept
module Main exposing (..)

import Describe exposing (Describe(..))
import Paint


main =
    describe (Paint.paint ())
