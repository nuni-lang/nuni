-- nuni-test: names.shadowing
-- expect: accept
module Main exposing (..)

-- `identity` is imported (Basics): a parameter may shadow it.


f identity =
    identity
