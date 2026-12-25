module Main exposing (main)

-- Functions that call each other in tail position are a loop, whatever they pass and return.


type alias Pos =
    { line : Int, column : Int }


type Step
    = Word Pos Float
    | Gap Pos


count : Pos -> Float -> List Char -> List Step -> Result String (List Step)
count p weight chars steps =
    case chars of
        [] ->
            Ok steps

        ' ' :: rest ->
            gap { p | column = p.column + 1 } rest weight (keep (Gap p) steps)

        '!' :: _ ->
            Err ("stopped at " ++ String.fromInt p.line ++ ":" ++ String.fromInt p.column)

        c :: rest ->
            word c weight p rest 1 steps


gap : Pos -> List Char -> Float -> List Step -> Result String (List Step)
gap p chars weight steps =
    case chars of
        '\n' :: rest ->
            count { line = p.line + 1, column = 1 } (weight + 0.5) rest steps

        _ ->
            count p weight chars steps


word : Char -> Float -> Pos -> List Char -> Int -> List Step -> Result String (List Step)
word first weight p chars width steps =
    case chars of
        c :: rest ->
            if c == first then
                word first weight p rest (width + 1) steps

            else
                count { p | column = p.column + width } (weight * 0.5) chars (keep (Word p weight) steps)

        [] ->
            gap p [] weight (keep (Word p weight) steps)


keep : Step -> List Step -> List Step
keep step steps =
    step :: List.take 2 steps


show : Step -> String
show step =
    case step of
        Word p weight ->
            "word " ++ String.fromInt p.line ++ ":" ++ String.fromInt p.column ++ " " ++ String.fromFloat weight

        Gap p ->
            "gap " ++ String.fromInt p.line ++ ":" ++ String.fromInt p.column


run : String -> String
run text =
    case count { line = 1, column = 1 } 1 (String.toList text) [] of
        Ok steps ->
            String.join ", " (List.map show steps)

        Err message ->
            message


isEven : Int -> Bool
isEven n =
    n == 0 || isOdd (n - 1)


isOdd : Int -> Bool
isOdd n =
    n /= 0 && isEven (n - 1)


main : String
main =
    String.join "\n"
        [ run "aa b \nccc"
        , run (String.repeat 300000 "x y \n" ++ "end")
        , run (String.repeat 300000 "x " ++ "!")
        , if isEven 3000001 then "even" else "odd"
        ]
