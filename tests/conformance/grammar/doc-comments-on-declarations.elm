-- nuni-test: grammar.decl.doc, grammar.module.doc
-- expect: accept
port module Main exposing (..)

{-| The module.
-}


{-| An alias. -}
type alias Id =
    Int


{-| A type. -}
type T
    = T


{-| A port. -}
port out : String -> Cmd msg


{-| A value. -}
x : Int
x =
    1
