-- nuni-test: types.var
-- expect: accept
module Main exposing (..)


same a =
    a


pair =
    ( same 1, same "s" )
