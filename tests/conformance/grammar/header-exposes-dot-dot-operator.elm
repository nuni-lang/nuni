-- nuni-test: grammar.module.header
-- expect: reject names
-- expect-region: 1:26-1:30
-- regress: 649ffa6
module Main exposing (x, (..))


x =
    1
