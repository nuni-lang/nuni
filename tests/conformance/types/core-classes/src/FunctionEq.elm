-- elmx-test: types.instance
-- expect: reject types
-- expect-region: 5:7-5:9
module FunctionEq exposing (..)


same f =
    f == (\x -> x)
