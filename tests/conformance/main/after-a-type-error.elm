-- nuni-test: main.type
-- expect: reject types
module Main exposing (..)


main : Program () () ()
main =
    1 + "a"
