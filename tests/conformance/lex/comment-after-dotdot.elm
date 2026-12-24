-- elmx-test: lex.comment.nested
-- expect: accept
-- expect-type: x : number0
-- expect-resolved: x = ;
-- regress: c63b718
module Main exposing (..-- a comment right after ..
    )


x =
    1
