-- elmx-test: lex.comment.doc
-- expect: accept
-- expect-type: x : number0
-- expect-resolved: x = ;
-- regress: 4ad9d25
module Main exposing (..)

{-| The module.
-}


{-| The answer.
-}
x =
    1
