-- nuni-test: names.var
-- expect: reject names
-- regress: 0c05508
-- expect-region: 7:15-7:23
module Main exposing (..)

import A


x =
    A.shown + A.hidden
