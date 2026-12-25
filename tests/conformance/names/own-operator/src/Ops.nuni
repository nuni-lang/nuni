-- nuni-test: names.operator
-- expect: reject names
-- expect-region: 14:7-14:10
-- regress: fa444c7
module Ops exposing (..)

-- A module's own `infix` declarations are not in scope in it.


infix left 6 (+++) = app


app a b =
    a


y =
    1 +++ 2
