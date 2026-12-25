module Main exposing (main)

{-| Programs that run beside this one, their input and output as streams. -}

import Bytes exposing (Bytes)
import Console
import File
import Process
import Sink
import Stream exposing (Stream)
import Task exposing (Task)


show : String -> Task String a -> Task x ()
show name task =
    Task.attempt task |> Task.andThen (\result -> Console.print (name ++ " " ++ Debug.toString result))


sh : String -> (Process.Running -> Task String a) -> Task String a
sh script =
    Process.start "/bin/sh" [ "-c", script ] Process.errorToString


text : Stream Stream.Error Bytes -> Task String String
text stream =
    Stream.collect stream |> Task.map Bytes.toStringLossy |> Task.mapError Stream.errorToString


write : String -> Process.Running -> Task String ()
write string child =
    Sink.write (Bytes.fromString string) (Sink.mapError Stream.errorToString child.stdin)


pipe : String -> Stream String Bytes -> Stream String Bytes
pipe script =
    Process.pipe "/bin/sh" [ "-c", script ] Process.errorToString


from : String -> Stream x Bytes
from string =
    Stream.fromList [ Bytes.fromString string ]


long : String
long =
    String.repeat 50000 "abcdefgh"


collected : Stream String Bytes -> Task String String
collected stream =
    Task.map Bytes.toStringLossy (Stream.collect stream)


numbers : Stream String Bytes
numbers =
    Stream.unfold (\n -> Task.succeed (Just ( Bytes.fromString (String.fromInt n ++ "\n"), n + 1 ))) 1


main : Task String ()
main =
    Task.sequence
        [ show "echo"
            (sh "cat; printf warning >&2; exit 17"
                (\child ->
                    Task.concurrent [ write long child |> Task.map (\_ -> ""), text child.stdout, text child.stderr ]
                        |> Task.andThen (\all -> Task.map2 Tuple.pair (Process.wait child) (Process.wait child) |> Task.map (\code -> ( List.map String.length all, code )))
                )
            )
        , show "talk"
            (sh "while read x; do echo \"<$x>\"; done"
                (\child ->
                    Sink.open (Sink.mapError Stream.errorToString child.stdin)
                        (\stdin ->
                            let
                                ask line =
                                    Sink.write line (Sink.lines stdin)
                                        |> Task.andThen (\_ -> Stream.first child.stdout |> Task.mapError Stream.errorToString)
                                        |> Task.map (Maybe.map Bytes.toStringLossy)
                            in
                            Task.sequence [ ask "one", ask "two", ask "three" ]
                        )
                        |> Task.andThen (\all -> Process.wait child |> Task.map (Tuple.pair all))
                )
            )
        , show "left running" (sh "sleep 60" (\_ -> Task.succeed ()))
        , show "timeout" (Task.timeout 20 (sh "sleep 60" Process.wait))
        , show "stopped" (sh "sleep 60" (\child -> Process.stop child |> Task.andThen (\_ -> Process.wait child)))
        , show "told" (sh "trap 'echo bye; exit 3' TERM; echo up; while :; do sleep 0.01; done" (\child -> Stream.first child.stdout |> Task.andThen (\_ -> Process.stop child) |> Task.mapError Stream.errorToString |> Task.andThen (\_ -> text child.stdout)))
        , show "gone" (sh "exit 0" (\child -> Process.wait child |> Task.andThen (\_ -> write long child)))
        , show "none" (Process.start "elmx-no-such-program" [] Process.errorToString (\_ -> Task.succeed ()))
        , show "many" (Task.concurrent (List.map (\n -> sh ("exit " ++ String.fromInt n) Process.wait) (List.range 1 32)) |> Task.map List.sum)
        , show "pipe" (collected (from "b\na\n" |> pipe "sort"))
        , show "pipes" (from long |> pipe "cat" |> pipe "tr a-h A-H" |> pipe "wc -c" |> collected)
        , show "pipe fails" (collected (from "x" |> pipe "cat; echo no >&2; echo really not >&2; exit 4"))
        , show "pipe of nothing" (collected (from "x" |> Process.pipe "elmx-no-such-program" [] Process.errorToString))
        , show "its input fails" (collected (Stream.append (from "x") (Stream.fromTask (Task.fail "early")) |> pipe "cat"))
        , show "reads some" (collected (numbers |> pipe "head -n 2"))
        , show "some is read" (Stream.first (numbers |> pipe "cat") |> Task.map (Maybe.map (Bytes.slice 0 4 >> Bytes.toStringLossy)))
        , show "from a file"
            (File.write "children.txt" long
                |> Task.andThen (\_ -> File.stream "children.txt" |> Stream.fold (\b n -> n + Bytes.width b) 0)
                |> Task.mapError File.errorToString
                |> Task.andThen (\_ -> sh "wc -c" (\child -> File.stream "children.txt" |> Stream.mapError File.errorToString |> Stream.into (Sink.mapError Stream.errorToString child.stdin) |> Task.andThen (\_ -> text child.stdout)))
            )
        , show "to a file"
            (sh "head -c 300000 /dev/zero" (\child -> child.stdout |> Stream.mapError Stream.errorToString |> Stream.into (Sink.mapError File.errorToString (File.sink "zeros")))
                |> Task.andThen (\_ -> File.info "zeros" |> Task.mapError File.errorToString)
                |> Task.map .size
            )
        ]
        |> Task.map (\_ -> ())
