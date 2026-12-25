module Main exposing (main)

{-| Streams: what each function gives, and that whatever a stream opens is closed once, however it ends.
-}

import Bytes exposing (Bytes)
import Cell exposing (Cell)
import Console
import Sink
import Stream exposing (Stream)
import Task exposing (Task)


main : Task String ()
main =
    Task.map (\_ -> ()) (Task.sequence (List.map check pure ++ [ closing, atOnce, failing ]))


check : ( String, Stream String Int ) -> Task String ()
check ( name, stream ) =
    Stream.toList stream
        |> Task.map (\list -> name ++ " " ++ Debug.toString list)
        |> Task.onError (\x -> Task.succeed (name ++ " fails: " ++ x))
        |> Task.andThen Console.print


{-| Groups of three, so that groups end in the middle of things.
-}
count : Int -> Stream String Int
count n =
    Stream.unfold
        (\i ->
            Task.succeed
                (if i > n then
                    Nothing

                 else
                    Just ( List.filter (\k -> k <= n) [ i, i + 1, i + 2 ], i + 3 )
                )
        )
        1
        |> Stream.concatMap Stream.fromList


pure : List ( String, Stream String Int )
pure =
    [ ( "count", count 7 )
    , ( "empty", Stream.empty )
    , ( "map", Stream.map (\n -> n * 2) (count 5) )
    , ( "filter", Stream.filter (\n -> modBy 2 n == 0) (count 9) )
    , ( "filter none", Stream.filter (\_ -> False) (count 9) )
    , ( "filterMap", Stream.filterMap String.toInt (Stream.fromList [ "1", "x", "3" ]) )
    , ( "take", Stream.take 4 (count 9) )
    , ( "take 0", Stream.take 0 (count 9) )
    , ( "take many", Stream.take 100 (count 4) )
    , ( "take endless", Stream.take 3 (Stream.every 1) )
    , ( "drop", Stream.drop 4 (count 9) )
    , ( "drop all", Stream.drop 100 (count 9) )
    , ( "takeWhile", Stream.takeWhile (\n -> n < 5) (count 9) )
    , ( "scan", Stream.scan (\n sum -> ( sum + n, [ sum + n, 0 ] )) (\sum -> [ -sum ]) 0 (count 4) )
    , ( "groupsOf", Stream.map List.sum (Stream.groupsOf 2 (count 5)) )
    , ( "groupsOf even", Stream.map List.length (Stream.groupsOf 3 (count 6)) )
    , ( "append", Stream.append (count 4) (Stream.append Stream.empty (Stream.fromList [ 10, 11 ])) )
    , ( "concatMap", Stream.concatMap (\n -> Stream.map (\k -> n * 10 + k) (count n)) (count 4) )
    , ( "zip", Stream.map (\( a, b ) -> a * b) (Stream.zip (count 7) (Stream.drop 2 (count 9))) )
    , ( "zip short", Stream.map (\( a, b ) -> a + b) (Stream.zip (count 7) (Stream.fromList [ 1, 1 ])) )
    , ( "mapTask 1", Stream.mapTask 1 slowly (count 5) )
    , ( "mapTask 3", Stream.mapTask 3 slowly (count 10) )
    , ( "mapTask 100", Stream.mapTask 100 slowly (count 10) )
    , ( "mapTask none", Stream.mapTask 4 slowly Stream.empty )
    , ( "mapTask fails", Stream.mapTask 3 (\n -> if n == 5 then Task.fail "five" else slowly n) (count 10) )
    , ( "buffer", Stream.buffer 4 (count 10) )
    , ( "buffer fails", Stream.buffer 4 (Stream.append (count 3) (Stream.fromTask (Task.fail "end"))) )
    , ( "merge", Stream.merge [ after 1 (count 2), after 40 (Stream.fromList [ 3, 4 ]), after 20 (Stream.fromList [ 5 ]) ] )
    , ( "merge none", Stream.merge [] )
    , ( "timeout", Stream.timeout 20 "late" (Stream.append (count 2) (after 2000 (count 1))) )
    , ( "in time", Stream.timeout 2000 "late" (count 2) )
    , ( "mapError", Stream.mapError String.toUpper (Stream.append (count 2) (Stream.fromTask (Task.fail "bad"))) )
    , ( "onError", Stream.onError (\x -> Stream.fromList [ String.length x ]) (Stream.append (count 2) (Stream.fromTask (Task.fail "bad"))) )
    , ( "lines", Stream.map String.length (Stream.lines (pieces [ "ab", "c\nde\u{000D}\n", "\n", "f", "g" ])) )
    , ( "lines none", Stream.map String.length (Stream.lines (pieces [])) )
    , ( "lines ended", Stream.map String.length (Stream.lines (pieces [ "a\n\n" ])) )
    , ( "lines cut", Stream.map String.length (Stream.lines (pieces [ "a\u{000D}", "\nb" ])) )
    , ( "lines short", Stream.map String.length (Stream.linesUpTo 3 "long" (pieces [ "abc\nab", "c" ])) )
    , ( "lines long", Stream.map String.length (Stream.linesUpTo 3 "long" (pieces [ "abc\nab", "cd" ])) )
    , ( "limit", Stream.map Bytes.width (Stream.limit 4 "much" (pieces [ "ab", "cd" ])) )
    , ( "over limit", Stream.map Bytes.width (Stream.limit 3 "much" (pieces [ "ab", "cd" ])) )
    , ( "text", Stream.map String.length (Stream.text (cut (Bytes.toList (Bytes.fromString "aé€😀z")))) )
    , ( "text broken", Stream.map String.length (Stream.text (cut [ 97, 0xE2, 0x82 ])) )
    ]


slowly : Int -> Task x Int
slowly n =
    Task.sleep (toFloat (modBy 4 (n * 3))) |> Task.map (\_ -> n)


after : Float -> Stream x a -> Stream x a
after ms stream =
    Stream.concatMap (\_ -> stream) (Stream.fromTask (Task.sleep ms))


pieces : List String -> Stream x Bytes
pieces list =
    Stream.concatMap (\s -> Stream.fromTask (Task.succeed (Bytes.fromString s))) (Stream.fromList list)


cut : List Int -> Stream x Bytes
cut bytes =
    Stream.concatMap (\byte -> Stream.fromTask (Task.succeed (Bytes.fromList [ byte ]))) (Stream.fromList bytes)



-- CLOSING


{-| A stream that writes down when it is opened and closed.
-}
noted : Cell (List String) -> String -> Stream String a -> Stream String a
noted log name stream =
    Stream.bracket (note log ("+" ++ name)) (\_ -> note log ("-" ++ name)) (\_ -> stream)


note : Cell (List String) -> String -> Task x ()
note log word =
    Cell.update (\list -> ( list ++ [ word ], () )) log


closing : Task String ()
closing =
    Task.map (\_ -> ())
        (Task.sequence
            [ logged "to the end" (\log -> Stream.toList (noted log "a" (count 3)))
            , logged "stopped early" (\log -> Stream.toList (Stream.take 2 (noted log "a" (count 9))))
            , logged "first" (\log -> Stream.first (noted log "a" (noted log "b" (count 9))))
            , logged "one after the other" (\log -> Stream.toList (Stream.append (noted log "a" (count 1)) (noted log "b" (count 1))))
            , logged "one in the other" (\log -> Stream.toList (Stream.concatMap (\n -> noted log (String.fromInt n) (count 1)) (noted log "a" (count 2))))
            , logged "early in the other" (\log -> Stream.toList (Stream.take 1 (Stream.concatMap (\n -> noted log (String.fromInt n) (count 2)) (noted log "a" (count 2)))))
            , logged "zip" (\log -> Stream.toList (Stream.zip (noted log "a" (count 1)) (noted log "b" (count 5))))
            , logged "failed" (\log -> Stream.toList (noted log "a" (Stream.fromTask (Task.fail "x"))))
            , logged "failed taker" (\log -> Stream.forEach (\_ -> Task.fail "x") (noted log "a" (count 3)))
            , logged "goes on" (\log -> Stream.toList (Stream.onError (\_ -> noted log "b" (count 1)) (noted log "a" (Stream.fromTask (Task.fail "x")))))
            , logged "cancelled" (\log -> Task.timeout 20 (Stream.toList (noted log "a" (Stream.every 1))))
            , logged "cancelled while it opens" (\log -> Task.timeout 5 (Stream.toList (Stream.bracket (Task.sleep 30) (\_ -> note log "-late") (\_ -> count 1))))
            , logged "cancelled buffer" (\log -> Task.timeout 20 (Stream.toList (Stream.buffer 9 (noted log "a" (Stream.every 1)))))
            , logged "early buffer" (\log -> Stream.toList (Stream.take 1 (Stream.buffer 2 (noted log "a" (count 90)))))
            , logged "early mapTask" (\log -> Stream.toList (Stream.take 1 (Stream.mapTask 3 slowly (noted log "a" (count 90)))))
            , logged "failed merge" (\log -> Stream.toList (Stream.merge [ noted log "a" (Stream.every 1), after 20 (Stream.fromTask (Task.fail "x")) ]))
            , logged "slow to close" (\log -> Stream.toList (Stream.bracket (Task.succeed ()) (\_ -> Task.andThen (\_ -> note log "-slow") (Task.sleep 10)) (\_ -> count 1)))
            ]
        )


logged : String -> (Cell (List String) -> Task String a) -> Task String ()
logged name run =
    Cell.new []
        |> Task.andThen
            (\log ->
                run log
                    |> Task.map (\_ -> "ok")
                    |> Task.onError Task.succeed
                    |> Task.andThen (\how -> Task.map (\list -> name ++ ": " ++ how ++ " " ++ String.join " " list) (Cell.read log))
                    |> Task.andThen Console.print
            )


{-| How many tasks ran at the same time, at most, and that a slow taker holds up the maker.
-}
atOnce : Task String ()
atOnce =
    Task.map2 Tuple.pair (Cell.new ( 0, 0 )) (Cell.new 0)
        |> Task.andThen
            (\( running, made ) ->
                count 40
                    |> Stream.mapTask 5
                        (\n ->
                            Cell.update (\( now, most ) -> ( ( now + 1, max most (now + 1) ), () )) running
                                |> Task.andThen (\_ -> slowly n)
                                |> Task.andThen (\k -> Task.map (\_ -> k) (Cell.update (\( now, most ) -> ( ( now - 1, most ), () )) running))
                        )
                    |> Stream.fold (+) 0
                    |> Task.andThen
                        (\sum ->
                            Cell.read running |> Task.andThen (\( now, most ) -> Console.print ("at once " ++ String.fromInt sum ++ " " ++ String.fromInt now ++ " " ++ String.fromInt most))
                        )
                    |> Task.andThen
                        (\_ ->
                            Stream.unfold (\n -> Task.map (\_ -> Just ( n, n + 1 )) (Cell.update (\k -> ( k + 1, () )) made)) 1
                                |> Stream.buffer 10
                                |> Stream.mapTask 1 (\n -> Task.map (\_ -> n) (Task.sleep 30))
                                |> Stream.first
                        )
                    |> Task.andThen (\_ -> Cell.read made)
                    |> Task.andThen (\n -> Console.print ("made ahead " ++ (if n >= 10 && n <= 22 then "some" else String.fromInt n)))
            )


failing : Task String ()
failing =
    count 5
        |> Stream.map String.fromInt
        |> Stream.into (Sink.map (\s -> s ++ ";") (Sink.text Console.stdout))
        |> Task.andThen (\_ -> Stream.into (Sink.lines Console.stdout) (Stream.fromList [ "", "last" ]))
        |> Task.andThen (\_ -> Stream.into (Sink.forEach (\n -> if n == 3 then Task.fail "three" else Console.print (String.fromInt n))) (count 5))
        |> Task.onError (\x -> Console.print ("sink fails: " ++ x))
