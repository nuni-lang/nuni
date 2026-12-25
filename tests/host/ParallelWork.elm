module Main exposing (main)

import Console
import Json.Decode as Decode
import Task exposing (Task)


-- Make the recursive call return through every frame.
deep : Int -> Int
deep n =
    if n == 0 then
        0

    else
        modBy 1009 (n + deep (n - 1))


work : Int -> ( Int, String )
work n =
    let
        size =
            if n == 2 || n == 63 then
                20000

            else
                n

        numbers =
            List.range 1 size |> List.reverse |> List.parallelMap (\i -> n + i)

        text =
            "[" ++ String.join "," (List.map String.fromInt numbers) ++ "]"
    in
    case Decode.decodeString (Decode.list Decode.int) text of
        Err error ->
            Debug.todo (Decode.errorToString error)

        Ok xs ->
            ( List.sort xs |> List.take 3 |> List.sum
            , String.right 12 (String.repeat size ("λ" ++ String.fromInt n))
            )


-- The task and the continuation made on a worker both outlive the map.
report : ( Int, String ) -> Task String String
report ( total, suffix ) =
    Task.defer (\_ -> Task.succeed (String.fromInt total ++ suffix))


main : Task String ()
main =
    Task.defer
        (\_ ->
            let
                jobs =
                    List.parallelMap work (List.range 1 64)
                        |> List.parallelMap report
                        |> List.parallelMap (Task.map (String.left 6))

                depths =
                    List.parallelMap deep (List.range 99980 100000)
            in
            Task.sequence jobs
                |> Task.andThen (\xs -> Console.print (String.join " " xs ++ "\n" ++ Debug.toString depths))
        )
