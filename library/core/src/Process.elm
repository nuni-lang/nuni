module Process exposing (exit, run, pipe, Running, start, wait, stop, Error(..), errorToString)

{-| This program and others.

@docs exit, run


# Programs and streams

@docs pipe, Running, start, wait, stop


# Errors

@docs Error, errorToString

-}

import Basics exposing (..)
import Bytes
import Descriptor
import Host exposing (Bytes, Sink(..), Step(..), Stream(..), Task)
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import Sink
import Stream
import String exposing (String)
import Task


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
    withArguments program arguments (\all -> Host.ask (Host.job 11 program all) (errorOf program) result)


{-| Arguments as the runtime takes them, each with a zero byte after it.
-}
withArguments : String -> List String -> (String -> Task Error a) -> Task Error a
withArguments program arguments next =
    if List.any (String.contains "\u{0000}") arguments then
        Host.Task (\_ err -> err (Failed program "an argument has a zero byte"))

    else
        next (String.concat (List.map (\a -> a ++ "\u{0000}") arguments))


errorOf : String -> Int -> Error
errorOf program code =
    if code == 2 then
        NotFound program

    else
        Failed program (Host.message code)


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



-- STREAMS


{-| A program that runs, and what goes in and comes out of it.

Its input ends once a stream has gone `into` its `stdin`; to write to it several times, keep it open with `Sink.open`.
Read both `stdout` and `stderr` if it may write much to them: a program waits when nobody reads.

-}
type alias Running =
    { program : Program
    , stdin : Sink Stream.Error Bytes
    , stdout : Stream Stream.Error Bytes
    , stderr : Stream Stream.Error Bytes
    }


{-| Its number at the host.
-}
type Program
    = Program Int


{-| Run a program while a task uses it. If it still runs when the task ends, it is killed.

    Process.start "tail" [ "-f", "server.log" ] Process.errorToString
        (\tail ->
            Stream.lines tail.stdout
                |> Stream.mapError Stream.errorToString
                |> Stream.forEach Console.print
        )

-}
start : String -> List String -> (Error -> x) -> (Running -> Task x a) -> Task x a
start program arguments toError use =
    Host.scoped
        (\scope ->
            Task.mapError toError (started scope program arguments)
                |> Task.andThen
                    (\( id, stdin, ( stdout, stderr ) ) ->
                        use
                            { program = Program id
                            , stdin = input stdin
                            , stdout = Descriptor.input stdout
                            , stderr = Descriptor.input stderr
                            }
                    )
        )


{-| A sink that is closed at its end.
-}
input : Int -> Sink Stream.Error Bytes
input fd =
    let
        (Sink begin) =
            Descriptor.output fd
    in
    Sink
        (\scope ->
            let
                own =
                    Host.scope scope
            in
            Host.acquire own (begin own)
                (\_ -> Host.Task (\ok _ -> ok (closeAll [ fd ])))
                |> Task.map (\drain -> { drain | end = Host.shut own })
        )


{-| Its number and descriptors. The scope kills it, if it still runs, and closes them.
-}
started : Int -> String -> List String -> Task Error ( Int, Int, ( Int, Int ) )
started scope program arguments =
    withArguments program
        arguments
        (\all ->
            Host.acquire scope
                (Host.ask (Host.start program all)
                    (errorOf program)
                    (\id text ->
                        case List.filterMap String.toInt (String.split " " text) of
                            [ stdin, stdout, stderr ] ->
                                ( id, stdin, ( stdout, stderr ) )

                            _ ->
                                ( id, -1, ( -1, -1 ) )
                    )
                )
                (\( id, stdin, ( stdout, stderr ) ) ->
                    Host.Task
                        (\ok _ ->
                            let
                                _ =
                                    closeAll [ stdin, stdout, stderr ]

                                _ =
                                    Host.signal id 9
                            in
                            Host.exited id
                                (\_ _ ->
                                    let
                                        _ =
                                            Host.forget id
                                    in
                                    ok ()
                                )
                        )
                )
        )


closeAll : List Int -> ()
closeAll handles =
    List.foldl
        (\fd _ ->
            let
                _ =
                    Host.close fd
            in
            ()
        )
        ()
        handles


{-| Wait until a program has ended, for its exit code: 128 plus the signal's number if a signal ended it.
-}
wait : Running -> Task x Int
wait running =
    let
        (Program id) =
            running.program
    in
    Host.Task (\ok _ -> Host.exited id (\code _ -> ok code))


{-| Ask a program to end (`SIGTERM`), as a service manager does. It may take its time: `wait` tells when it has.
-}
stop : Running -> Task x ()
stop running =
    let
        (Program id) =
            running.program
    in
    Host.Task
        (\ok _ ->
            let
                _ =
                    Host.signal id 15
            in
            ok ()
        )


{-| A stream after it has gone through a program.

    File.stream "access.log"
        |> Stream.mapError File.errorToString
        |> Process.pipe "gzip" [ "-9" ] Process.errorToString
        |> Stream.into (Sink.mapError File.errorToString (File.sink "access.log.gz"))

It fails if the program ends with an exit code other than 0, with the last line of what it wrote to standard error. A
program may leave some of its input unread, as `head` does.

-}
pipe : String -> List String -> (Error -> x) -> Stream x Bytes -> Stream x Bytes
pipe program arguments toError stream =
    Stream
        (\scope ->
            Task.mapError toError (started scope program arguments)
                |> Task.andThen
                    (\( id, stdin, ( stdout, stderr ) ) ->
                        let
                            broken error =
                                toError (Failed program (Stream.errorToString error))
                        in
                        Stream.merge
                            [ Stream.map Output (Stream.mapError broken (Descriptor.input stdout))
                            , Stream.map Complaint (Stream.mapError broken (Descriptor.input stderr))
                            , Stream.fromTask (feedUntilExit id stdin stream)
                            ]
                            |> Stream.scan part (ended program) { code = 0, complaint = Bytes.empty }
                            |> Stream.concatMap
                                (\some ->
                                    case some of
                                        Ok bytes ->
                                            Stream.fromList [ bytes ]

                                        Err error ->
                                            Stream.fromTask (Task.fail (toError error))
                                )
                            |> (\all -> Host.open all scope)
                    )
        )


{-| A quiet source may never try another write and learn that the program has ended.
-}
feedUntilExit : Int -> Int -> Stream x Bytes -> Task x Part
feedUntilExit id stdin stream =
    let
        exited =
            Host.Task (\ok _ -> Host.exited id (\code _ -> ok (Ended code)))
    in
    Task.race (feed stdin stream |> Task.andThen (\_ -> exited)) [ exited ]


{-| That the program reads no more is no failure, but one of the stream is.
-}
feed : Int -> Stream x Bytes -> Task x ()
feed stdin stream =
    Stream.mapError Just stream
        |> Stream.into (Sink.mapError (\_ -> Nothing) (input stdin))
        |> Task.onError
            (\error ->
                case error of
                    Just x ->
                        Task.fail x

                    Nothing ->
                        Task.succeed ()
            )


type Part
    = Output Bytes
    | Complaint Bytes
    | Ended Int


type alias Ending =
    { code : Int, complaint : Bytes }


part : Part -> Ending -> ( Ending, List (Result Error Bytes) )
part some ending =
    case some of
        Output bytes ->
            ( ending, [ Ok bytes ] )

        Complaint bytes ->
            let
                all =
                    Bytes.append ending.complaint bytes
            in
            ( { ending | complaint = Bytes.slice (max 0 (Bytes.width all - 1000)) (Bytes.width all) all }, [] )

        Ended code ->
            ( { ending | code = code }, [] )


ended : String -> Ending -> List (Result Error Bytes)
ended program { code, complaint } =
    if code == 0 then
        []

    else
        let
            last =
                Bytes.toStringLossy complaint
                    |> String.lines
                    |> List.filter (\line -> String.trim line /= "")
                    |> List.foldl (\line _ -> ": " ++ line) ""
        in
        [ Err (Failed program ("exit code " ++ String.fromInt code ++ last)) ]
