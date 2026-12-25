-- elmx-test: grammar.type.application, types.var-app
-- expect: accept
-- expect-type: apply : (t0 -> t1 t2) -> t0 -> t1 t2
module Main exposing (..)


apply : (a -> f b) -> a -> f b
apply g x =
    g x
