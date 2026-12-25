-- elmx-test: types.ambiguity
-- expect: reject types
-- expect-region: 14:5-14:13
module Main exposing (..)


class Describe a where
    describe : a -> String


instance Describe Float where
    describe _ =
        "float"


n =
    describe 7
