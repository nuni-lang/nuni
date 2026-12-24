module Stream exposing
    ( Input, Output, read, readWithin, readAll, write, writeString, closeInput, closeOutput
    , Error(..), errorToString
    )

{-| Bytes that come or go piece by piece: a file, a connection, the terminal.

@docs Input, Output, read, readWithin, readAll, write, writeString, closeInput, closeOutput
@docs Error, errorToString

-}

import Basics exposing (..)
import Host exposing (Bytes, Task)
import Maybe exposing (Maybe(..))
import String exposing (String)


{-| Where bytes come from.
-}
type alias Input =
    Host.Input


{-| Where bytes go.
-}
type alias Output =
    Host.Output


{-| Why a stream could not be used.
-}
type Error
    = Closed
    | TimedOut
    | Failed String


{-| Say what went wrong.
-}
errorToString : Error -> String
errorToString error =
    case error of
        Closed ->
            "the stream is closed"

        TimedOut ->
            "nothing came in time"

        Failed why ->
            why


errorOf : Int -> Error
errorOf code =
    -- EBADF, EPIPE, ECONNRESET, ENOTCONN
    if code == 9 || code == 32 || code == 104 || code == 107 then
        Closed

    else if code == 110 then
        TimedOut

    else
        Failed (Host.message code)


{-| The next bytes, as many as there are, or `Nothing` at the end.
-}
read : Input -> Task Error (Maybe Bytes)
read =
    readWithin 0


{-| As `read`, but fails if nothing comes for so many milliseconds. 0 is no limit.
-}
readWithin : Float -> Input -> Task Error (Maybe Bytes)
readWithin ms (Host.Input fd) =
    Host.ask (Host.receive fd 65536 ms)
        errorOf
        (\count text ->
            if count == 0 then
                Nothing

            else
                Just (Host.Bytes text)
        )


{-| All bytes up to the end.
-}
readAll : Input -> Task Error Bytes
readAll (Host.Input fd) =
    Host.Task (\ok err -> readRest fd "" ok err)


readRest : Int -> String -> (Bytes -> Int) -> (Error -> Int) -> Int
readRest fd before ok err =
    Host.receive fd
        65536
        0
        (\count text ->
            if count > 0 then
                readRest fd (before ++ text) ok err

            else if count == 0 then
                ok (Host.Bytes before)

            else
                err (errorOf (negate count))
        )


{-| Write all of some bytes.
-}
write : Bytes -> Output -> Task Error ()
write (Host.Bytes bytes) output =
    writeString bytes output


{-| Write a string as UTF-8.
-}
writeString : String -> Output -> Task Error ()
writeString text (Host.Output fd) =
    Host.ask (Host.send fd text) errorOf (\_ _ -> ())


{-| Close a stream. The terminal's are left open.
-}
closeInput : Input -> Task x ()
closeInput (Host.Input fd) =
    close fd


{-| Close a stream. The terminal's are left open.
-}
closeOutput : Output -> Task x ()
closeOutput (Host.Output fd) =
    close fd


close : Int -> Task x ()
close fd =
    Host.Task
        (\ok _ ->
            let
                _ =
                    Host.close fd
            in
            ok ()
        )
