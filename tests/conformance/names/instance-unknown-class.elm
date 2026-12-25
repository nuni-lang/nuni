-- elmx-test: names.instance.head
-- expect: reject names
-- expect-region: 4:10-4:14
module Main exposing (..)


instance Show Int where
    show _ =
        "int"
