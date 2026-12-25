-- nuni-test: imports.blocked, imports.not-found
-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

-- `A` does not compile, but the missing import is still reported.
import A
import Missing


x =
    1
