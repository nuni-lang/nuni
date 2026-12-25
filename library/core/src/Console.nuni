module Console exposing (print, write, printError, readLine, readAll, stdin, stdout, stderr)

{-| The terminal, or what stands for it.

If standard output cannot be written, the program ends: quietly if its reader has gone, as in `program | head`.

@docs print, write, printError, readLine, readAll, stdin, stdout, stderr

-}

import Basics exposing (..)
import Bytes
import Descriptor
import Host exposing (Bytes, Sink, Stream, Task)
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
                    Host.printLine stream line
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


{-| Standard input as a stream of bytes. It can be read once, so do not run it twice, nor use `readLine` while it runs.

    Console.stdin |> Stream.lines |> Stream.forEach Console.print

-}
stdin : Stream x Bytes
stdin =
    Descriptor.stdin


{-| Standard output as a sink. For strings there are `Sink.text` and `Sink.lines`.
-}
stdout : Sink x Bytes
stdout =
    Descriptor.printing 1


{-| Standard error as a sink.
-}
stderr : Sink x Bytes
stderr =
    Descriptor.printing 2
