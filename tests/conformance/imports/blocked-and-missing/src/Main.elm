-- nuni-test: imports.blocked, imports.not-found
-- expect: reject imports
module Main exposing (..)

-- `A` does not compile, but the missing import is still reported.
import A
import Missing


x =
    1
