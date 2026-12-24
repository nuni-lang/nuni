-- elmx-test: lex.literal.number-class
-- expect: accept
-- expect-type: x : number0
-- expect-type: y : elm/core:Basics.Float
-- expect-type: z : elm/core:Basics.Int
-- expect-resolved: x = ;
-- expect-resolved: y = ;
-- expect-resolved: z = ;
module Main exposing (..)


x =
    1


y =
    1.5


z : Int
z =
    0x1F
