-- elmx-test: grammar.type.context, names.context
-- expect: accept
module Main exposing (..)


class Eq a


class Show a


f x =
    let
        g : (Eq a, Show b) => a -> b -> a
        g a _ =
            a
    in
    g x x
