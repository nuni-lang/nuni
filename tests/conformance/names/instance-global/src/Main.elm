-- elmx-test: names.instance.global
-- expect: accept
module Main exposing (..)

import A exposing (Describe(..))
import B


main =
    describe B.favourite
