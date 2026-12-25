-- elmx-test: types.structural
-- expect: accept
module RecordOrd exposing (..)


order =
    compare { name = "a", age = 3 } { age = 4, name = "b" }


tuples =
    ( 1, "a", () ) == ( 2, "b", () )
