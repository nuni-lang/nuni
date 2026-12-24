-- elmx-test: names.decl.clash
-- expect: reject names
-- expect-region: 8:12-8:13
module Main exposing (..)


type A
    = X


type alias X =
    { x : Int }
