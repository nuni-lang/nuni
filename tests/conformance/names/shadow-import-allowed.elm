-- nuni-test: names.shadowing
-- expect: accept
-- expect-type: f : t0 -> t0
-- expect-resolved: f = ;
module Main exposing (..)

-- `identity` is imported (Basics): a parameter may shadow it.


f identity =
    identity
