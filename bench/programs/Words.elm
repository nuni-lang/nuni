module Main exposing (main)

import Dict exposing (Dict)


count : String -> Dict String Int -> Dict String Int
count word counts =
    Dict.update word (\previous -> Just (Maybe.withDefault 0 previous + 1)) counts


main : String
main =
    String.repeat 25000 "the quick brown fox jumps over the lazy dog\nthe fox jumps\t"
        |> String.words
        |> List.foldl count Dict.empty
        |> Dict.foldl (\word n total -> total + String.length word * n * n) 0
        |> String.fromInt
