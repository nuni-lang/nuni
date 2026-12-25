-- elmx-test: names.port
-- expect: reject names
-- expect-region: 4:6-4:9
port module Main exposing (..)


port out : (Int -> Int) -> Cmd msg
