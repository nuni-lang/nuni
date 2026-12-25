-- elmx-test: types.deriving
-- expect: reject types
-- expect-region: 6:15-6:17
module FunctionField exposing (..)


type Handler
    = Handler (Int -> Int)
    deriving (Eq)
