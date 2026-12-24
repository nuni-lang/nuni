module Main exposing (main)


type Shape
    = Circle Int
    | Rect Int Int
    | Empty


area : Shape -> Int
area shape =
    case shape of
        Circle r ->
            3 * r * r

        Rect w h ->
            w * h

        Empty ->
            0


describe : Maybe Shape -> String
describe m =
    case m of
        Just (Rect w h) ->
            "rect " ++ String.fromInt (area (Rect w h))

        Just s ->
            "shape " ++ String.fromInt (area s)

        Nothing ->
            "nothing"


main : String
main =
    describe (Just (Circle 2))
        ++ "; "
        ++ describe (Just (Rect 3 4))
        ++ "; "
        ++ describe Nothing
        ++ "; "
        ++ describe (Just Empty)
