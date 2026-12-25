module Main exposing (main)

-- A hand-written parser: a string walked character by character, evaluating sums of products.


type alias State =
    { total : Int, product : Int, number : Int }


eval : List Char -> State -> Int
eval chars s =
    case chars of
        [] ->
            s.total + s.product * s.number

        '+' :: rest ->
            eval rest { total = modBy 1000003 (s.total + s.product * s.number), product = 1, number = 0 }

        '*' :: rest ->
            eval rest { s | product = modBy 1000003 (s.product * s.number), number = 0 }

        c :: rest ->
            if Char.isDigit c then
                eval rest { s | number = s.number * 10 + Char.toCode c - 48 }

            else
                eval rest s


main : String
main =
    let
        text =
            String.repeat 200000 "12 * 34 + 5 * 6 * 7 + 89 + "
    in
    List.range 1 5
        |> List.map (\_ -> eval (String.toList text) { total = 0, product = 1, number = 0 })
        |> List.sum
        |> String.fromInt
