-- nuni-test: grammar.module.header
-- expect: reject names
-- expect-region: 1:26-1:30
module Main exposing (x, (..))


x =
    1
