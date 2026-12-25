module File exposing
    ( read, write, append, readBytes, writeBytes
    , list, info, Info, Kind(..), makeDirectory, remove, rename
    , stream, sink, appending
    , Error(..), errorToString
    )

{-| Files and directories. A path is relative to the working directory or starts with `/`.


# Whole files

@docs read, write, append, readBytes, writeBytes


# Directories

@docs list, info, Info, Kind, makeDirectory, remove, rename


# Large files

A file read or written piece by piece takes little memory, however large it is.

    -- Keep the lines with an error.
    File.stream "server.log"
        |> Stream.lines
        |> Stream.filter (String.contains "ERROR")
        |> Stream.into (Sink.lines (File.sink "errors.log"))

@docs stream, sink, appending


# Errors

@docs Error, errorToString

-}

import Basics exposing (..)
import Bytes
import Descriptor
import Host exposing (Bytes, Sink(..), Step(..), Stream(..), Task)
import List exposing ((::))
import Maybe exposing (Maybe(..))
import String exposing (String)
import Task
import Time


{-| What went wrong, and with which path.
-}
type Error
    = NotFound String
    | PermissionDenied String
    | NotText String
    | Failed String String


{-| Say what went wrong.
-}
errorToString : Error -> String
errorToString error =
    case error of
        NotFound path ->
            path ++ ": there is no such file or directory"

        PermissionDenied path ->
            path ++ ": permission denied"

        NotText path ->
            path ++ ": it is not UTF-8 text"

        Failed path why ->
            path ++ ": " ++ why


errorOf : String -> Int -> Error
errorOf path code =
    if code == 2 then
        NotFound path

    else if code == 1 || code == 13 then
        PermissionDenied path

    else
        Failed path (Host.message code)


job : Int -> String -> String -> (Int -> String -> a) -> Task Error a
job op path data success =
    Host.ask (Host.job op path data) (errorOf path) success


{-| All of a file's text.
-}
read : String -> Task Error String
read path =
    readBytes path
        |> Task.andThen
            (\bytes ->
                case Bytes.toString bytes of
                    Just text ->
                        Task.succeed text

                    Nothing ->
                        Task.fail (NotText path)
            )


{-| All of a file's bytes.
-}
readBytes : String -> Task Error Bytes
readBytes path =
    job 0 path "" (\_ text -> Host.Bytes text)


{-| Make a file of a text, or replace all of one.
-}
write : String -> String -> Task Error ()
write path text =
    job 1 path text (\_ _ -> ())


{-| Make a file of bytes, or replace all of one.
-}
writeBytes : String -> Bytes -> Task Error ()
writeBytes path (Host.Bytes bytes) =
    write path bytes


{-| Add a text to the end of a file, which is made if there is none.
-}
append : String -> String -> Task Error ()
append path text =
    job 2 path text (\_ _ -> ())


{-| Remove a file or an empty directory.
-}
remove : String -> Task Error ()
remove path =
    job 3 path "" (\_ _ -> ())


{-| Give a file another path, replacing what is there.

    rename "from.txt" "to.txt"

-}
rename : String -> String -> Task Error ()
rename from to =
    job 4 from to (\_ _ -> ())


{-| Make a directory and those it is in. One that is there already is fine.
-}
makeDirectory : String -> Task Error ()
makeDirectory path =
    job 5 path "" (\_ _ -> ())


{-| The names in a directory, sorted.
-}
list : String -> Task Error (List String)
list path =
    job 6
        path
        ""
        (\_ text ->
            String.split "\u{0000}" (Bytes.toStringLossy (Host.Bytes text))
                |> List.filter (\name -> name /= "")
                |> List.sort
        )


{-| What a path leads to.
-}
type Kind
    = RegularFile
    | Directory
    | Other


{-| What is known of a file: its kind, its size in bytes, and when it was last changed.
-}
type alias Info =
    { kind : Kind, size : Int, modified : Time.Posix }


{-| What is known of a file or directory.
-}
info : String -> Task Error Info
info path =
    job 7
        path
        ""
        (\_ text ->
            case List.filterMap String.toInt (String.split " " text) of
                [ kind, size, modified ] ->
                    { kind =
                        if kind == 0 then
                            RegularFile

                        else if kind == 1 then
                            Directory

                        else
                            Other
                    , size = size
                    , modified = Time.millisToPosix modified
                    }

                _ ->
                    { kind = Other, size = 0, modified = Time.millisToPosix 0 }
        )


{-| The bytes of a file.
-}
stream : String -> Stream Error Bytes
stream path =
    Stream
        (\scope ->
            Host.acquire scope (job 8 path "" (\fd _ -> fd)) close
                |> Task.map
                    (\fd ->
                        let
                            failure code =
                                Just (errorOf path code)
                        in
                        Bulk { from = fd, most = -1, failure = failure, pieces = Descriptor.pieces fd failure, whole = Nothing }
                    )
        )


{-| Make a file, or replace what is in one.
-}
sink : String -> Sink Error Bytes
sink path =
    writing "" path


{-| Add to the end of a file, which is made if there is none.
-}
appending : String -> Sink Error Bytes
appending path =
    writing "a" path


writing : String -> String -> Sink Error Bytes
writing how path =
    Sink
        (\scope ->
            Host.acquire scope (job 9 path how (\fd _ -> fd)) close
                |> Task.map (\fd -> Descriptor.drain fd (errorOf path))
        )


close : Int -> Task Never ()
close fd =
    Host.Task
        (\ok _ ->
            let
                _ =
                    Host.close fd
            in
            ok ()
        )
