module Main exposing (main)

import Console
import Task exposing (Task)


-- Keep one result alive from each call while the others' space is reused.
loop : Int -> List (List String) -> List (List String)
loop n kept =
    if n == 0 then
        kept

    else
        let
            label =
                String.repeat 32 (String.fromInt n)

            batch =
                List.parallelMap (\i -> [ label, String.fromInt (i * n) ]) (List.range 1 8)
        in
        case List.get (modBy 8 n) batch of
            Just item ->
                loop (n - 1) (item :: kept)

            Nothing ->
                Debug.todo "missing result"


main : Task String ()
main =
    Task.defer
        (\_ ->
            let
                text =
                    String.concat (List.concat (loop 10000 []))

                checksum =
                    String.foldl (\c acc -> modBy 1000000007 (acc * 31 + Char.toCode c)) 0 text
            in
            Console.print (Debug.toString ( String.length text, checksum ))
        )
