-- expect: accept
-- expect-type: id : t0 -> t0
-- expect-type: a : number0
-- expect-type: b : elm/core:String.String
module Main exposing (..)


id x =
    x


a =
    id 1


b =
    id "s"
