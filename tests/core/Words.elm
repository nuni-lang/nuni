module Main exposing (main)

import Dict


-- Compare every prefix with the get/insert/remove definition, keeping
-- the previous tree alive across a mixture of updates and deletions.
check i tree =
    if i == 1200 then
        True

    else
        let
            key = modBy 83 (i * 37)
            change old =
                if modBy 5 i < 2 then
                    Nothing
                else
                    Just (Maybe.withDefault 0 old + i)
            updated = Dict.update key change tree
            expected =
                case change (Dict.get key tree) of
                    Nothing ->
                        Dict.remove key tree

                    Just value ->
                        Dict.insert key value tree
        in
        Dict.toList updated == Dict.toList expected && check (i + 1) updated


count word counts =
    Dict.update word (\old -> Just (Maybe.withDefault 0 old + 1)) counts


main : String
main =
    let
        words = String.words "\u{FEFF}é\u{2004}😀\r\na\u{0085}b\t"
    in
    Debug.toString
        [ check 0 Dict.empty
        , String.words (String.repeat 50 "α beta ")
            |> List.foldl count Dict.empty
            |> Dict.toList
            |> (==) [ ("beta", 50), ("α", 50) ]
        , words == ["é","😀","a\u{0085}b"]
        , String.words "" == [""]
        , String.words "no space after" == ["no","space","after"]
        ]
