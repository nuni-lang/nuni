module Main exposing (main)


build : Int -> String -> String
build n acc =
    if n == 0 then
        acc
    else
        build (n - 1) (acc ++ ":" ++ (if modBy 2 n == 0 then "🍋" else "é"))


chain : String -> String -> String -> String
chain a b c =
    (a ++ b) ++ (c ++ "-" ++ a) ++ b ++ c


join : Append appendable => appendable -> appendable -> appendable -> appendable
join a b c =
    a ++ b ++ c


main : String
main =
    let
        s = build 600 ""
        view = String.dropLeft 4 s
        copy = s ++ "x"
        duplicate = (++) s
    in
    String.join "\n"
        [ chain "1" "é" "🍋"
        , "a" ++ String.fromInt 42 ++ "" ++ "b" ++ String.fromInt 0
        , Debug.toString (String.length s, String.length copy, String.right 4 s)
        , Debug.toString (String.length (s ++ view), String.length (duplicate s))
        , join "alpha" ":" "beta"
        , Debug.toString (join [1] [2,3] [4])
        , ("" ++ "") ++ ("" ++ "ok")
        ]
