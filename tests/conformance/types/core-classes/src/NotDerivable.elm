-- elmx-test: types.deriving
-- expect: reject types
-- expect-region: 9:21-9:29
module NotDerivable exposing (..)


class Describe a where
    describe : a -> String


type Color
    = Red deriving (Describe)
