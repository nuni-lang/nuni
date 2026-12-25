-- elmx-test: types.instance.superclass, types.kind.class
-- expect: reject types
-- expect-region: 16:10-16:21
module Main exposing (..)


class Container f where
    wrap : a -> f a


class Container f => Pointed f where
    point : f ()


type Box a
    = Box a


instance Pointed Box where
    point =
        Box ()
