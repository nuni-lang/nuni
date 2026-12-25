-- elmx-test: main.type
-- expect: reject types
-- expect-region: 5:9-5:12
module Main exposing (..)


main =
    1 + "a"
