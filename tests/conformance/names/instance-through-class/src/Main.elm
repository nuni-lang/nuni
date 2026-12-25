-- elmx-test: names.instance.methods, names.instance.orphan
-- expect: accept
module Main exposing (..)

import A exposing (Eq)


type T
    = T


instance Eq T where
    eq _ _ =
        True
