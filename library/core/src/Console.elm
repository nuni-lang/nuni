module Console exposing (print, write, printError, readLine, readAll, stdin, stdout, stderr)

{-| The terminal, or what stands for it.

If standard output cannot be written, the program ends: quietly if its reader has gone, as in `program | head`.

@docs print, write, printError, readLine, readAll, stdin, stdout, stderr

-}

import Basics exposing (..)
import Bytes
import Host exposing (Input, Output, Task)
import Maybe exposing (Maybe(..))
import String exposing (String)


{-| Write a line to standard output.
-}
print : String -> Task x ()
print line =
    printTo 1 line


{-| Write a string to standard output, and no newline after it.
-}
write : String -> Task x ()
write text =
    Host.Task
        (\ok _ ->
            let
                _ =
                    Host.print 1 text
            in
            ok ()
        )


{-| Write a line to standard error.
-}
printError : String -> Task x ()
printError line =
    printTo 2 line


printTo : Int -> String -> Task x ()
printTo stream line =
    Host.Task
        (\ok _ ->
            let
                _ =
                    if stream == 1 then
                        let
                            _ =
                                Host.print 1 line
                        in
                        Host.print 1 "\n"

                    else
                        Host.print stream (line ++ "\n")
            in
            ok ()
        )


{-| The next line of standard input without its end, or `Nothing` after the last.
-}
readLine : Task x (Maybe String)
readLine =
    Host.Task
        (\ok _ ->
            Host.line
                (\code line ->
                    ok
                        (if code == 0 then
                            Nothing

                         else
                            Just line
                        )
                )
        )


{-| All of standard input that is left.
-}
readAll : Task x String
readAll =
    Host.Task (\ok _ -> readRest "" ok)


readRest : String -> (String -> Int) -> Int
readRest before ok =
    Host.receive 0
        65536
        0
        (\count text ->
            if count <= 0 then
                ok (Bytes.toStringLossy (Host.Bytes before))

            else
                readRest (before ++ text) ok
        )


{-| Standard input as a stream.
-}
stdin : Input
stdin =
    Host.Input 0


{-| Standard output as a stream.
-}
stdout : Output
stdout =
    Host.Output 1


{-| Standard error as a stream.
-}
stderr : Output
stderr =
    Host.Output 2
