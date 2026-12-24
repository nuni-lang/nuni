-- elmx-test: names.type
-- expect: reject names
-- expect-region: 4:16-4:17
module Main exposing (..)


x : { a : Int, a : Int } -> ()
x r =
    ()
