-- elmx-test: types.method
-- expect: reject types
-- expect-region: 14:9-14:10
module Main exposing (..)


class Describe a where
    describe : a -> String


type Color
    = Red


instance Describe Color where
    describe _ =
        1


main =
    describe Red
