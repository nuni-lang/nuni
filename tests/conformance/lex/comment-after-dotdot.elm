-- nuni-test: lex.comment.nested
-- expect: accept
-- expect-type: x : number0
-- expect-resolved: x = ;
module Main exposing (..-- a comment right after ..
    )


x =
    1
