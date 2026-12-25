module Main exposing (main)

-- Normalize mixed line endings, preserving blank lines and the final newline.


main : String
main =
    let
        text =
            String.repeat 150000 "started\r\nready\n\nfinished\r\n"

        lines =
            String.lines text
    in
    String.fromInt (List.length lines) ++ " " ++ String.fromInt (String.length (String.join "\n" lines))
