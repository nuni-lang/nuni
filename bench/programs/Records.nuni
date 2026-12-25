module Main exposing (main)

-- Record updates in a loop: in place when the record is unshared.


type alias State =
    { a : Int, b : Int, c : Int, steps : Int }


run : Int -> State -> State
run n s =
    if n == 0 then
        s

    else
        run (n - 1) { s | a = s.b, b = modBy 1000003 (s.a + s.b), c = s.c + modBy 3 n, steps = s.steps + 1 }


main : String
main =
    let
        s =
            run 50000000 { a = 0, b = 1, c = 0, steps = 0 }
    in
    String.join " " (List.map String.fromInt [ s.a, s.b, s.c, s.steps ])
