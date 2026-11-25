-- nuni-test: names.port
-- expect: reject names
port module Main exposing (..)

import Other


-- The record was written with an extension in another module: still extensible to the
-- port check (Elm checks payloads on pre-solve types).
port out : Other.Q -> Cmd msg
