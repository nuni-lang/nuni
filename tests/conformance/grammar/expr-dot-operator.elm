-- nuni-test: grammar.expr.operator
-- expect: reject syntax
module Main exposing (..)

-- Elm reads the `.` as the start of an accessor, then finds no field name.


f a b =
    a .| b
