module Main exposing (main)

import Console
import Stream
import Task exposing (Task)


{-| A hundred million numbers, a thousand in each group, through four stages.
-}
numbers : Stream.Stream String Int
numbers =
    Stream.unfold
        (\from ->
            Task.succeed
                (if from > 100000000 then
                    Nothing

                 else
                    Just ( from, from + 1000 )
                )
        )
        1
        |> Stream.concatMap (\from -> Stream.fromList (List.range from (from + 999)))


main : Task String ()
main =
    numbers
        |> Stream.map (\x -> x * 3)
        |> Stream.map (\x -> x + 1)
        |> Stream.filter (\x -> modBy 2 x == 0)
        |> Stream.fold (+) 0
        |> Task.andThen (\sum -> Console.print (String.fromInt sum))
