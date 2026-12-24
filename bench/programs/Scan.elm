module Main exposing (main)

-- Parse.elm with a direct UTF-8 fold instead of a List Char.


type alias State =
    { total : Int, product : Int, number : Int }


step : Char -> State -> State
step c s =
    case c of
        '+' ->
            { total = modBy 1000003 (s.total + s.product * s.number), product = 1, number = 0 }

        '*' ->
            { s | product = modBy 1000003 (s.product * s.number), number = 0 }

        _ ->
            if Char.isDigit c then
                { s | number = s.number * 10 + Char.toCode c - 48 }

            else
                s


eval : String -> Int
eval text =
    let
        s =
            String.foldl step { total = 0, product = 1, number = 0 } text
    in
    s.total + s.product * s.number


main : String
main =
    let
        text =
            String.repeat 200000 "12 * 34 + 5 * 6 * 7 + 89 + "
    in
    List.range 1 5
        |> List.map (\_ -> eval text)
        |> List.sum
        |> String.fromInt
