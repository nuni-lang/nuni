-- expect: blocked
module Json.Decode exposing (..)


-- elm/json exposes a `Json.Decode`: this file is never read, so its syntax error is not reported.
y =
