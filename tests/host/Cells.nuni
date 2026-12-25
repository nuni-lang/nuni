module Main exposing (main)

{-| Cells that the fibers of one core and of several share. -}

import Bytes
import Cell exposing (Cell)
import Console
import Dict exposing (Dict)
import Env
import Sink
import Stream
import Task exposing (Task)
import Tcp


type alias State =
    { hits : Cell Int
    , names : Cell (Dict String ( Int, List String ))
    , queue : Cell ( List Int, List Int )
    , rooms : Cell (Dict Int (Cell (List String)))
    , apply : Cell (List (Int -> Int))
    , taken : Cell Int
    , ratio : Cell { sum : Float, count : Int, last : Maybe String }
    }


repeat : Int -> (Int -> Task x ()) -> Task x ()
repeat n go =
    if n == 0 then
        Task.succeed ()

    else
        go n |> Task.andThen (\_ -> repeat (n - 1) go)


add : Int -> Cell Int -> Task x Int
add n =
    Cell.update (\old -> ( old + n, old ))


push : Int -> ( List Int, List Int ) -> ( ( List Int, List Int ), () )
push n ( front, back ) =
    ( ( front, n :: back ), () )


pop : ( List Int, List Int ) -> Maybe ( ( List Int, List Int ), Int )
pop ( front, back ) =
    case front of
        first :: rest ->
            Just ( ( rest, back ), first )

        [] ->
            case List.reverse back of
                first :: rest ->
                    Just ( ( rest, [] ), first )

                [] ->
                    Nothing


{-| What a connection does: `text`, a piece of what it received, ends up in the cells. -}
work : State -> String -> Task x ()
work state text =
    let
        name =
            String.left 9 text

        size =
            String.length text
    in
    repeat 20
        (\i ->
            add 1 state.hits
                |> Task.andThen
                    (\_ ->
                        Cell.update
                            (\names ->
                                ( Dict.update (name ++ String.fromInt (modBy 7 i))
                                    (\old ->
                                        case old of
                                            Just ( n, texts ) ->
                                                Just ( n + 1, List.take 5 (String.dropLeft (modBy 5 i) text :: texts) )

                                            Nothing ->
                                                Just ( 1, [ text ] )
                                    )
                                    names
                                , ()
                                )
                            )
                            state.names
                    )
                |> Task.andThen (\_ -> Cell.update (push i) state.queue)
                |> Task.andThen (\_ -> room (modBy 3 i) state.rooms)
                |> Task.andThen (\inner -> Cell.update (\lines -> ( List.take 10 (name :: lines), () )) inner)
                |> Task.andThen (\_ -> Cell.update (\list -> ( List.take 30 ((\n -> n + size) :: list), () )) state.apply)
                |> Task.andThen (\_ -> Cell.update (\r -> ( { r | sum = r.sum + 0.5, count = r.count + 1, last = Just name }, () )) state.ratio)
        )


{-| The cell of a room, made by the first who asks. -}
room : Int -> Cell (Dict Int (Cell (List String))) -> Task x (Cell (List String))
room n rooms =
    Cell.new []
        |> Task.andThen
            (\fresh ->
                Cell.update
                    (\all ->
                        case Dict.get n all of
                            Just there ->
                                ( all, there )

                            Nothing ->
                                ( Dict.insert n fresh all, fresh )
                    )
                    rooms
            )


{-| Takes `n` from the queue, waiting for each. -}
takes : State -> Int -> Task x ()
takes state n =
    repeat n (\_ -> Cell.wait pop state.queue |> Task.andThen (\_ -> add 1 state.taken) |> Task.map (\_ -> ()))


{-| Takes that end before there is anything, most of them, and give back what they took. -}
impatient : State -> Task x ()
impatient state =
    repeat 30
        (\i ->
            Task.race (Cell.wait pop state.queue |> Task.map Just) [ Task.sleep (toFloat (modBy 3 i)) |> Task.map (\_ -> Nothing) ]
                |> Task.andThen
                    (\got ->
                        case got of
                            Just n ->
                                Cell.update (push n) state.queue

                            Nothing ->
                                Task.succeed ()
                    )
        )


handle : State -> Tcp.Connection -> Task Never ()
handle state connection =
    Stream.first connection.input
        |> Task.map (Maybe.andThen Bytes.toString >> Maybe.withDefault "?")
        |> Task.onError (\_ -> Task.succeed "!")
        |> Task.andThen (\text -> Task.concurrent [ work state text, takes state 20, impatient state ])
        |> Task.andThen (\_ -> Sink.write (Bytes.fromString "done") connection.output |> Task.onError (\_ -> Task.succeed ()))


client : Int -> Int -> Task String ()
client port_ n =
    Tcp.connect { host = "127.0.0.1", port_ = port_ }
        Tcp.errorToString
        (\connection ->
            Sink.write (Bytes.fromString (String.padLeft 9 '0' (String.fromInt (modBy 10 n)) ++ String.repeat 50 "text")) connection.output
                |> Task.andThen (\_ -> Stream.collect connection.input)
                |> Task.mapError Stream.errorToString
                |> Task.andThen
                    (\answer ->
                        if Bytes.toString answer == Just "done" then
                            Task.succeed ()

                        else
                            Task.fail "no answer"
                    )
        )


report : State -> Task x ()
report state =
    Cell.read state.hits
        |> Task.andThen (\hits -> Console.print ("hits " ++ String.fromInt hits))
        |> Task.andThen (\_ -> Cell.read state.names)
        |> Task.andThen
            (\names ->
                Console.print
                    ("names "
                        ++ String.fromInt (Dict.size names)
                        ++ " "
                        ++ String.fromInt (Dict.foldl (\_ ( n, _ ) sum -> n + sum) 0 names)
                        ++ " "
                        ++ Debug.toString (Dict.foldl (\_ ( _, texts ) ok -> ok && List.all (\t -> String.endsWith "text" t && String.length t > 200) texts) True names)
                    )
            )
        |> Task.andThen (\_ -> Cell.read state.queue)
        |> Task.andThen (\( front, back ) -> Console.print ("queue " ++ String.fromInt (List.length front + List.length back)))
        |> Task.andThen (\_ -> Cell.read state.taken)
        |> Task.andThen (\taken -> Console.print ("taken " ++ String.fromInt taken))
        |> Task.andThen (\_ -> Cell.read state.apply)
        |> Task.andThen (\list -> Console.print ("apply " ++ String.fromInt (List.foldl (\f n -> f n) 0 list)))
        |> Task.andThen (\_ -> Cell.read state.ratio)
        |> Task.andThen (\r -> Console.print ("ratio " ++ String.fromFloat r.sum ++ " " ++ String.fromInt r.count ++ " " ++ Debug.toString (Maybe.map String.length r.last)))
        |> Task.andThen (\_ -> Cell.read state.rooms)
        |> Task.andThen (\rooms -> Task.concurrent (List.map Cell.read (Dict.values rooms)))
        |> Task.andThen (\lines -> Console.print ("rooms " ++ Debug.toString (List.map List.length lines)))


start : Task x State
start =
    Task.map3 (\hits names queue -> State hits names queue)
        (Cell.new 0)
        (Cell.new Dict.empty)
        (Cell.new ( [], [] ))
        |> Task.andThen (\make -> Task.map2 make (Cell.new Dict.empty) (Cell.new []))
        |> Task.andThen (\make -> Task.map2 make (Cell.new 0) (Cell.new { sum = 0, count = 0, last = Nothing }))


main : Task String ()
main =
    let
        port_ =
            Maybe.withDefault 0 (Maybe.andThen String.toInt (List.head Env.arguments))
    in
    start
        |> Task.andThen
            (\state ->
                Task.race
                    (Tcp.listen { host = "127.0.0.1", port_ = port_, limit = 100 } (handle state) |> Task.mapError Tcp.errorToString)
                    [ Task.concurrent (List.map (client port_) (List.range 1 60)) |> Task.map (\_ -> ()) ]
                    |> Task.andThen (\_ -> report state)
                    |> Task.andThen (\_ -> Console.print ("same " ++ Debug.toString ( state.hits == state.hits, state.hits == state.taken )))
            )
