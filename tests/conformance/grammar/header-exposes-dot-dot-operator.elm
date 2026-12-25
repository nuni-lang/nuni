-- elmx-test: grammar.module.header
-- expect: reject names
-- expect-region: 1:26-1:30
-- regress: e9a9db7
module Main exposing (x, (..))


x =
    1
