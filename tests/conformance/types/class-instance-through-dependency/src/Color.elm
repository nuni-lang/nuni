-- expect: accept
module Color exposing (Color(..))

import Describe exposing (Describe(..))


type Color
    = Red


instance Describe Color where
    describe _ =
        "red"
