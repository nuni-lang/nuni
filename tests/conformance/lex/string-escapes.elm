-- elmx-test: lex.string.escape, lex.string.form
-- expect: accept
-- expect-type: s : elm/core:String.String
-- expect-type: m : elm/core:String.String
-- expect-resolved: m = ;
-- expect-resolved: s = ;
module Main exposing (..)


s =
    "\n\r\t\"\'\\ \u{1F600} \u{00E9}"


m =
    """a
"b"
\u{10FFFF}"""
