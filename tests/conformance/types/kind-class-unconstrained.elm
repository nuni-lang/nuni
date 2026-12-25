-- elmx-test: types.kind.class, types.kind.instance
-- expect: reject types
-- expect-region: 7:10-7:19
module Main exposing (..)


class Box f


instance Box Maybe


main =
    "s"
