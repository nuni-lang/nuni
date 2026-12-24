module Process exposing (exit, run, Error(..), errorToString)

{-| This program and others.

@docs exit, run, Error, errorToString

-}

import Basics exposing (..)
import Bytes
import Host exposing (Task)
import List
import Maybe
import String exposing (String)


{-| End the program at once with an exit code from 0 to 255. What was printed is written first; cleanups are
not run.
-}
exit : Int -> a
exit =
    Host.exit


{-| Why a program could not be run.
-}
type Error
    = NotFound String
    | Failed String String


{-| Say what went wrong.
-}
errorToString : Error -> String
errorToString error =
    case error of
        NotFound program ->
            program ++ ": there is no such program"

        Failed program why ->
            program ++ ": " ++ why


{-| Run a program with arguments to its end, with no input. An exit code other than 0 is not an error here. A
program ended by a signal has 128 plus the signal's number.

    Process.run "git" [ "status", "--short" ]

-}
run : String -> List String -> Task Error { exitCode : Int, stdout : String, stderr : String }
run program arguments =
    if List.any (String.contains "\u{0000}") arguments then
        Host.Task (\_ err -> err (Failed program "an argument has a zero byte"))

    else
        Host.ask
            (Host.job 11 program (String.concat (List.map (\a -> a ++ "\u{0000}") arguments)))
            (\code ->
                if code == 2 then
                    NotFound program

                else
                    Failed program (Host.message code)
            )
            result


{-| The length of what went to standard output, a space, that, and what went to standard error.
-}
result : Int -> String -> { exitCode : Int, stdout : String, stderr : String }
result code text =
    let
        all =
            Host.Bytes text

        space =
            Maybe.withDefault 0 (Bytes.indexOf (Bytes.fromString " ") 0 all)

        middle =
            space + 1 + Maybe.withDefault 0 (String.toInt (Bytes.toStringLossy (Bytes.slice 0 space all)))
    in
    { exitCode = code
    , stdout = Bytes.toStringLossy (Bytes.slice (space + 1) middle all)
    , stderr = Bytes.toStringLossy (Bytes.slice middle (Bytes.width all) all)
    }
