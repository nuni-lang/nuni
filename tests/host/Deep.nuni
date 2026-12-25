module Main exposing (main)

{-| What was printed is not lost when the stack ends.
-}

import Console
import Task exposing (Task)


main : Task String ()
main =
    Console.print "before"
        |> Task.andThen (\_ -> Console.print (String.fromInt (deep 1)))


deep : Int -> Int
deep n =
    modBy 7 (n + deep (n + 1))
