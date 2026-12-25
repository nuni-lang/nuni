-- elmx-test: types.structural
-- expect: reject types
-- expect-region: 9:5-9:13
module UserClassRecord exposing (..)


class Describe a where
    describe : a -> String


described =
    describe { x = 1 }
