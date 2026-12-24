-- elmx-test: main.type
-- expect: reject types
-- expect-region: 6:9-6:12
module Main exposing (..)


main : Program () () ()
main =
    1 + "a"
