-- elmx-test: lex.name.reserved
-- expect: accept
-- expect-type: alias : number0
-- expect-type: infix : number0
-- expect-type: effect : number0
-- expect-resolved: alias = ;
-- expect-resolved: effect = ;
-- expect-resolved: infix = ;
module Main exposing (..)


alias =
    1


infix =
    2


effect =
    3
