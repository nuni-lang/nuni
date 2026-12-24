-- elmx-test: names.type
-- expect: reject names
-- expect-region: 4:5-4:27
module Main exposing (..)


x : ( Int, Int, Int, Int ) -> ()
x t =
    ()
