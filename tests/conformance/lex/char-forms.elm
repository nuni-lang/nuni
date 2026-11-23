-- nuni-test: lex.char.single, lex.string.escape
-- expect: accept
-- expect-type: a : elm/core:Char.Char
-- expect-type: b : elm/core:Char.Char
-- expect-type: c : elm/core:Char.Char
module Main exposing (..)


a =
    '"'


b =
    '\u{1F600}'


c =
    'é'
