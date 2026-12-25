module Descriptor exposing (input, output, stdin, printing, drain, pieces)

{-| Streams and sinks of the system's descriptors. A program cannot import it.
-}

import Basics exposing (..)
import Bytes
import Host exposing (Bytes, Sink(..), Step(..), Stream(..), Task(..))
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Stream exposing (Error(..))
import Task


errorOf : Int -> Error
errorOf code =
    -- EBADF, EPIPE, ECONNRESET, ENOTCONN
    if code == 9 || code == 32 || code == 104 || code == 107 then
        Closed

    else if code == 110 then
        TimedOut

    else
        Failed (Host.message code)


{-| What comes from a descriptor, which stays open.
-}
input : Int -> Stream Error Bytes
input fd =
    Plain (Task.succeed (bulk fd (\code -> Just (errorOf code))))


{-| Standard input: if it cannot be read, that is its end.
-}
stdin : Stream x Bytes
stdin =
    Plain (Task.succeed (bulk 0 (\_ -> Nothing)))


bulk : Int -> (Int -> Maybe x) -> Step x Bytes
bulk fd failure =
    Bulk { from = fd, most = -1, failure = failure, pieces = pieces fd failure, whole = Nothing }


pieces : Int -> (Int -> Maybe x) -> Task x (Step x Bytes)
pieces fd failure =
    Task
        (\ok err ->
            Host.receive fd
                65536
                0
                (\count text ->
                    if count > 0 then
                        ok (More [ Host.Bytes text ] (pieces fd failure))

                    else if count == 0 then
                        ok End

                    else
                        case failure (negate count) of
                            Just x ->
                                err x

                            Nothing ->
                                ok End
                )
        )


{-| What goes to a descriptor, which stays open.
-}
output : Int -> Sink Error Bytes
output fd =
    Sink (\_ -> Task.succeed (drain fd errorOf))


{-| Standard output (1) and error (2): if they cannot be written, the program ends.
-}
printing : Int -> Sink x Bytes
printing fd =
    Sink (\_ -> Task.succeed (drain fd (\_ -> Host.exit 1)))


drain : Int -> (Int -> x) -> Host.Drain x Bytes
drain fd failure =
    { to = fd, failure = failure, put = \list -> put fd failure list, end = Task.succeed () }


{-| Small pieces go together.
-}
put : Int -> (Int -> x) -> List Bytes -> Task x ()
put fd failure list =
    case list of
        [] ->
            Task.succeed ()

        [ piece ] ->
            send fd failure piece

        piece :: rest ->
            if Bytes.width piece >= 65536 then
                send fd failure piece |> Task.andThen (\_ -> put fd failure rest)

            else
                let
                    ( some, left ) =
                        gather piece rest
                in
                send fd failure some |> Task.andThen (\_ -> put fd failure left)


gather : Bytes -> List Bytes -> ( Bytes, List Bytes )
gather before list =
    case list of
        piece :: rest ->
            if Bytes.width before + Bytes.width piece <= 65536 then
                gather (Bytes.append before piece) rest

            else
                ( before, list )

        [] ->
            ( before, [] )


send : Int -> (Int -> x) -> Bytes -> Task x ()
send fd failure (Host.Bytes bytes) =
    Host.ask (Host.send fd bytes) failure (\_ _ -> ())
