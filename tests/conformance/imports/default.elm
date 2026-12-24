-- elmx-test: imports.default
-- expect: accept
-- expect-type: x : number0
-- expect-resolved: x = ;
module Main exposing (..)

-- Nothing is imported: the eleven default imports resolve to elm/core.


x =
    1
