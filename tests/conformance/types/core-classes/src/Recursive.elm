-- elmx-test: types.deriving.context
-- expect: reject types
-- expect-region: 15:29-15:31
module Recursive exposing (..)


type Swap a b
    = Done a
    | More (Swap b a)
    deriving (Eq)


fine =
    (More (Done 1)) == (Done 1.5)


bad =
    (More (Done (\x -> x))) == (Done 1)
