-- elmx-test: imports.ambiguous
-- expect: reject imports
-- expect-region: 5:8-5:12
module Main exposing (..)

-- Written, so the error has a place: elm 0.19.1 crashes reporting the same ambiguity on the
-- default import alone (docs/elm-legacy-decisions.md).
import List


x =
    1
