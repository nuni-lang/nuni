module Main exposing (main)

import Bytes
import Console
import Env
import File
import Process
import Stream
import Task exposing (Task)


then_ : Task x b -> Task x a -> Task x b
then_ next =
    Task.andThen (\_ -> next)


show : (x -> String) -> Task x a -> Task y ()
show message task =
    Task.attempt task
        |> Task.andThen
            (\r ->
                case r of
                    Ok a ->
                        Console.print ("ok " ++ Debug.toString a)

                    Err x ->
                        Console.print ("error " ++ message x)
            )


file : Task File.Error a -> Task x ()
file =
    show File.errorToString


copy : Stream.Input -> Stream.Output -> Int -> Task String Int
copy input output total =
    Stream.read input
        |> Task.mapError Stream.errorToString
        |> Task.andThen
            (\next ->
                case next of
                    Nothing ->
                        Task.succeed total

                    Just bytes ->
                        Stream.write bytes output
                            |> Task.mapError Stream.errorToString
                            |> Task.andThen (\_ -> copy input output (total + Bytes.width bytes))
            )


in_ : String -> String -> String
in_ dir name =
    dir ++ "/" ++ name


main : Task String ()
main =
    case Env.arguments of
        [ dir, "é" ] ->
            run dir

        _ ->
            Task.fail "I need a directory and é"


run : String -> Task String ()
run dir =
    let
        path =
            in_ dir

        long =
            String.repeat 200000 "héllo\n"

        at =
            in_ "a/b"
    in
    Console.print (Debug.toString ( Env.get "ELMX_TEST", Env.get "ELMX_NONE" ))
        |> then_ (file (File.write (path "a.txt") "one\n"))
        |> then_ (file (File.append (path "a.txt") "two, é\n"))
        |> then_ (file (File.read (path "a.txt")))
        |> then_ (file (File.write (path "empty") "" |> then_ (File.read (path "empty"))))
        |> then_ (file (File.writeBytes (path "raw") (Bytes.fromList [ 0, 255, 10, 256 ])))
        |> then_ (file (File.readBytes (path "raw") |> Task.map Bytes.toList))
        |> then_ (file (File.makeDirectory (path (at "c")) |> then_ (File.makeDirectory (path "a/b"))))
        |> then_ (file (File.rename (path "raw") (path (at "raw"))))
        |> then_ (file (File.list dir))
        |> then_ (file (File.info (path "a.txt") |> Task.map (\i -> ( i.kind, i.size ))))
        |> then_ (file (File.info (path "a") |> Task.map .kind))
        |> then_ (file (File.remove (path "empty") |> then_ (File.list dir)))
        |> then_ (file (File.write (path "long") long |> then_ (File.read (path "long")) |> Task.map ((==) long)))
        |> then_ (show identity (File.withInput (path "long") File.errorToString (\i -> File.withOutput (path "copy") File.errorToString (\o -> copy i o 0))))
        |> then_ (file (File.read (path "copy") |> Task.map ((==) long)))
        -- Relative paths, so the messages are the same everywhere.
        |> then_ (file (File.read "no/such/file"))
        |> then_ (file (File.read "a\u{0000}b"))
        |> then_ (file (File.read "/"))
        |> then_ (file (File.write "/proc/version" "x"))
        |> then_ (file (File.read (path (at "raw")) |> Task.mapError (\_ -> File.NotText "raw")))
        |> then_ (show Process.errorToString (Process.run "sh" [ "-c", "echo out; echo err >&2; cat; exit 3" ]))
        |> then_ (show Process.errorToString (Process.run "sh" [ "-c", "kill -9 $$" ] |> Task.map .exitCode))
        |> then_ (show Process.errorToString (Process.run "sh" [ "-c", "head -c 300000 /dev/zero | tr '\\0' x; echo a b" ] |> Task.map (.stdout >> String.length)))
        |> then_ (show Process.errorToString (Process.run "elmx-no-such-program" []))
        |> then_ (show Process.errorToString (Task.timeout 20 (Process.run "sleep" [ "60" ])))
        |> then_ (show identity (Task.concurrent (List.map (\n -> File.read (path "a.txt") |> Task.map String.length) (List.range 1 50)) |> Task.map List.sum |> Task.mapError File.errorToString))
        |> then_ readLines
        |> then_ (Console.readAll |> Task.andThen (\rest -> Console.print (Debug.toString rest)))
        |> then_ (Console.readLine |> Task.andThen (\rest -> Console.print (Debug.toString rest)))
        |> then_ (Task.defer (\_ -> Process.exit 7))


readLines : Task x ()
readLines =
    Console.readLine
        |> Task.andThen
            (\line ->
                Console.print (Debug.toString line)
                    |> then_
                        (if line == Just "stop" || line == Nothing then
                            Task.succeed ()

                         else
                            readLines
                        )
            )
