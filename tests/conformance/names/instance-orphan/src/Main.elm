-- elmx-test: names.instance.orphan
-- expect: reject names
-- expect-region: 7:10-7:14
module Main exposing (..)

import A exposing (Eq)
import B exposing (T(..))


instance Eq T where
    eq _ _ =
        True
