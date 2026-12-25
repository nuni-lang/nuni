-- elmx-test: main.recursive
-- expect: reject main
-- expect-region: 5:1-5:5
module Main exposing (..)


main : Program () () ()
main =
    (\_ -> main) ()
