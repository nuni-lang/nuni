-- nuni-test: names.record
-- expect: reject names
module Main exposing (..)


x =
    { a = 1, a = 2 }
