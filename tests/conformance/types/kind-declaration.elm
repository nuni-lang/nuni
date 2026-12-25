-- elmx-test: types.kind, types.kind.annotation
-- expect: accept
-- expect-type: held : app:Main.Holder elm/core:Maybe.Maybe
-- expect-type: names : elm/core:List.List elm/core:String.String
-- expect-type: pair : app:Main.Holder (elm/core:Result.Result elm/core:String.String)
module Main exposing (..)


type Holder f
    = Holder (f Int)


type alias Of f =
    f String


held : Holder Maybe
held =
    Holder (Just 1)


names : Of List
names =
    [ "a" ]


pair : Holder (Result String)
pair =
    Holder (Ok 2)
