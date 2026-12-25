-- elmx-test: types.deriving.context
-- expect: reject types
-- expect-region: 10:21-10:23
module DerivedContext exposing (..)


type Box a
    = Box a
    deriving (Eq)


same =
    (Box (\x -> x)) == (Box (\x -> x))
