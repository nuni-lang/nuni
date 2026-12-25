module Main exposing (main)

-- Every text of up to 9 pieces drawn from a few, against lines found one character at a time.


slow : String -> List String
slow whole =
    slowHelp (String.toList whole) "" []


slowHelp : List Char -> String -> List String -> List String
slowHelp chars line done =
    case chars of
        [] ->
            List.reverse (line :: done)

        '\u{000D}' :: '\n' :: rest ->
            slowHelp rest "" (line :: done)

        '\u{000D}' :: rest ->
            slowHelp rest "" (line :: done)

        '\n' :: rest ->
            slowHelp rest "" (line :: done)

        c :: rest ->
            slowHelp rest (line ++ String.fromChar c) done


text : Int -> String
text n =
    if n <= 0 then
        ""

    else
        (case modBy 6 n of
            0 ->
                "\u{000D}"

            1 ->
                "\n"

            2 ->
                "a"

            3 ->
                "\u{000B}\u{000C}bcdefg"

            4 ->
                "é"

            _ ->
                "\u{000D}\n"
        )
            ++ text (n // 6)


main : String
main =
    let
        texts =
            List.map text (List.range 0 50000)

        wrong =
            List.filter (\t -> String.lines t /= slow t) texts
    in
    Debug.toString ( List.length texts, List.length wrong, List.sum (List.map (String.lines >> List.length) texts) )
