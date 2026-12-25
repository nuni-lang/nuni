-- elmx-test: types.instance.superclass
-- expect: reject types
-- expect-region: 6:15-6:18
module OrdWithoutEq exposing (..)


type Color
    = Red (Int -> Int)
    deriving (Ord)
