-- elmx-test: types.method, types.context.annotation
-- expect: reject types
-- expect-region: 29:33-29:41
module Main exposing (..)


class Describe a where
    describe : a -> String

    twice : a -> String
    twice x =
        describe x ++ describe x


type Color
    = Red
    | Green


instance Describe Color where
    describe c =
        case c of
            Red ->
                "red"

            Green ->
                "green"


instance Describe (List a) where
    describe xs =
        String.concat (List.map describe xs)


main =
    describe [ Red ]
