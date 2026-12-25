-- elmx-test: types.deriving.context
-- expect: reject types
-- expect-region: 6:15-6:17
module AppliedParameter exposing (..)


type Wrap f
    = Wrap (f Int)
    deriving (Eq)
