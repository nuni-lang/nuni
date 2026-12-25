module Main exposing (main)

{-| An item comes and the time ends in one turn of the loop: it is given, or still there. -}

import Cell exposing (Cell)
import Console
import Task exposing (Task)


pop : List Int -> Maybe ( List Int, Int )
pop list =
    case list of
        first :: rest ->
            Just ( rest, first )

        [] ->
            Nothing


burn : Int -> Int
burn n =
    if n < 2 then
        n

    else
        burn (n - 1) + burn (n - 2)


{-| Puts an item after 5 ms, in a step that lasts past the limit of 20. -}
producer : Cell (List Int) -> Task x ()
producer queue =
    Task.sleep 5
        |> Task.andThen (\_ -> Cell.update (\list -> ( 1 :: list, () )) queue)
        |> Task.map
            (\_ ->
                if burn 36 == 0 then
                    ()

                else
                    ()
            )


main : Task String ()
main =
    Cell.new []
        |> Task.andThen
            (\queue ->
                Task.map2 Tuple.pair (Cell.new Nothing) (Task.succeed ())
                    |> Task.andThen
                        (\( got, _ ) ->
                            Task.concurrent
                                [ Task.timeout 20 (Task.timeout 1000 (Cell.wait pop queue))
                                    |> Task.map (Maybe.andThen identity)
                                    |> Task.andThen (\item -> Cell.update (\_ -> ( item, () )) got)
                                , producer queue
                                ]
                                |> Task.andThen (\_ -> Task.map2 Tuple.pair (Cell.read queue) (Cell.read got))
                        )
            )
        |> Task.andThen
            (\( left, got ) ->
                Console.print (String.fromInt (List.length left + List.length (List.filterMap identity [ got ])) ++ " item")
            )
