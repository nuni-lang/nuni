-- nuni-test: grammar.module.import
-- expect: accept
module Main exposing (x)

import Dict exposing (Dict)
import List as L
import Maybe exposing (Maybe(..), withDefault)


x : Dict String Int
x =
    Dict.empty
