-- nuni-test: types.record
-- expect: accept
-- expect-type: e : {}
-- expect-type: r : { a : number0, b : elm/core:String.String }
-- expect-resolved: e = ;
-- expect-resolved: r = ;
module Main exposing (..)


r =
    { a = 1, b = "s" }


e =
    {}
