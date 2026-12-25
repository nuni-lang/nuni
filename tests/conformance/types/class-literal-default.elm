-- elmx-test: types.ambiguity
-- expect: accept
-- expect-type: n : elm/core:String.String
module Main exposing (..)


class Describe a where
    describe : a -> String


instance Describe Int where
    describe i =
        String.fromInt i


n =
    describe 7
