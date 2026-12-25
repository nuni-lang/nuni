-- elmx-test: names.class, names.decl.clash
-- expect: reject names
-- expect-region: 8:7-8:11
module Main exposing (..)


type Show
    = Show


class Show a
