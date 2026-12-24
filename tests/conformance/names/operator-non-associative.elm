-- elmx-test: names.operator.chain
-- expect: reject names
-- expect-region: 5:5-5:19
-- regress: fa444c7
module Main exposing (..)


x =
    1 == 1 == True
