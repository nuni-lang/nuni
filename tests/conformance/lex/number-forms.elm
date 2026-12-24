-- elmx-test: lex.number.form
-- expect: accept
-- expect-type: h : number0
-- expect-type: e : elm/core:Basics.Float
-- expect-type: f : elm/core:Basics.Float
-- expect-resolved: e = ;
-- expect-resolved: f = ;
-- expect-resolved: h = ;
module Main exposing (..)


h =
    0xFF


e =
    1E-5


f =
    0.5e+3
