-- elmx-test: lex.name.reserved
-- expect: accept
-- expect-type: alias : t0
-- expect-type: infix : t0
-- expect-type: effect : t0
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
