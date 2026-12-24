-- elmx-test: grammar.decl.doc, grammar.module.doc
-- expect: accept
-- expect-type: out : elm/core:String.String -> elm/core:Platform.Cmd.Cmd t0
-- expect-type: x : elm/core:Basics.Int
-- expect-resolved: x = ;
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
