-- nuni-test: types.var
-- expect: accept
-- expect-type: pair : (number0, elm/core:String.String)
-- expect-type: same : t0 -> t0
-- expect-resolved: pair = app:Main.same ;
-- expect-resolved: same = ;
module Main exposing (..)


same a =
    a


pair =
    ( same 1, same "s" )
