-- elmx-test: grammar.decl.deriving, names.deriving
-- expect: accept
module Main exposing (..)


class Eq a


class Ord a


class Show a


type Color
    = Red
    | Green
    | Blue
    deriving (Eq, Ord, Show)


main =
    "colors"
