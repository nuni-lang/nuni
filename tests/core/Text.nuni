module Main exposing (main)


main : String
main =
    let
        text =
            "😃éa😃"

        pieces =
            String.join "|"
    in
    String.join "\n"
        [ String.fromInt (String.length text)
        , String.slice -3 -1 text
        , String.reverse text
        , String.fromList (String.toList text)
        , String.concat (String.split "" text)
        , pieces (String.split "😃" text)
        , pieces (String.words "\u{FEFF} hi\t\u{2004}there \u{00A0}")
        , if String.words "   " == [""] then "ok" else "bad"
        , pieces (String.lines "a\r\nb\n\rc\r")
        , pieces (List.map String.fromInt (String.indexes "aa" "😃aaaéaa"))
        , pieces (List.map String.fromInt (String.indices "😃" text))
        , if String.indexes "" text == [] then "ok" else "bad"
        , String.toLower "ΟΣ ΟΣΑ ΣΣ\u{0301} İ"
        , String.toUpper "straße ﬃ"
        , String.trim "\u{FEFF}\u{2002}trim\u{3000}"
        , String.filter Char.isAlpha (String.map Char.toUpper text)
        , String.foldl String.cons "" text
        , String.foldr String.cons "" text
        , if String.any Char.isAlpha text && String.all Char.isDigit "123" then "ok" else "bad"
        , String.fromList (List.map Char.fromCode [ -1, 55296, 128515, 1114112 ])
        , String.fromList [ Char.toLower 'É', Char.toLocaleUpper 'é', Char.toLocaleLower 'Ω', Char.toUpper 'ß' ]
        , pieces [ String.pad 4 '.' "x", String.padLeft 4 '.' "x", String.padRight 4 '.' "x", String.pad (2 ^ 63) '.' "x" ]
        , if Char.isHexDigit 'f' && Char.isOctDigit '7' && not (Char.isAlpha 'é') && not (Char.isDigit '١') then "ok" else "bad"
        , case String.uncons text of
            Just (c, rest) ->
                String.fromInt (Char.toCode c) ++ ":" ++ rest

            Nothing ->
                "bad"
        ]
