module Main exposing (main)

import Compiler
import Console
import Env
import File
import Process
import Task exposing (Task)
import Workload


{-| `sprig FILE` compiles a file and `sprig --stdin` what it reads, and both print the bytecode;
`sprig` alone compiles a made-up program of 28,000 lines and prints a digest of what it got.
-}
main : Task String ()
main =
    case Env.arguments of
        [] ->
            case Compiler.compile (Workload.source 4000) of
                Ok code ->
                    Console.print (Workload.digest code)

                Err message ->
                    Task.fail message

        [ "--stdin" ] ->
            Console.readAll |> Task.andThen emit

        [ "--source" ] ->
            Console.write (Workload.source 4000)

        [ path ] ->
            File.read path
                |> Task.mapError File.errorToString
                |> Task.andThen emit

        _ ->
            Console.printError "usage: sprig [FILE | --stdin | --source]"
                |> Task.map (\_ -> Process.exit 2)


emit : String -> Task String ()
emit source =
    case Compiler.compile source of
        Ok code ->
            Console.write code

        Err message ->
            Task.fail message
