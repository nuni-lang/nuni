module Main exposing (main)

import Console
import File
import Task exposing (Task)


type Tree
    = Leaf
    | Node Tree Int Tree


tree : Int -> Tree
tree n =
    if n == 0 then
        Leaf

    else
        Node (tree (n - 1)) n (tree (n - 1))


count : Tree -> Int
count t =
    case t of
        Leaf ->
            0

        Node a _ b ->
            count a + count b + 1


mirror : Tree -> Tree
mirror t =
    case t of
        Leaf ->
            Leaf

        Node a n b ->
            Node (mirror b) (n + 1) (mirror a)


-- Both trees are in memory together.
twice : Tree -> Int
twice t =
    let
        other =
            mirror t
    in
    count t + count other + (if count other == 3 then count (mirror other) else 0)


-- The most memory the program has had, in MB.
peak : Task String Int
peak =
    File.read "/proc/self/status"
        |> Task.mapError (\_ -> "no status")
        |> Task.map
            (String.lines
                >> List.filter (String.startsWith "VmHWM")
                >> List.concatMap String.words
                >> List.filterMap String.toInt
                >> List.sum
                >> (\kb -> kb // 1024)
            )


-- Each list goes on with the one before, which is kept: so each element is in a block of its own.
tails : Int -> List Int -> List (List Int) -> List (List Int)
tails n xs all =
    if n == 0 then
        all

    else
        let
            more =
                n :: xs
        in
        tails (n - 1) more (more :: all)


main : Task String ()
main =
    -- Empty pages of the trees, which the program keeps, make room for the strings.
    Task.defer (\_ -> Console.print (String.fromInt (twice (tree 21))))
        |> Task.andThen
            (\_ ->
                Task.defer
                    (\_ ->
                        List.parallelMap (\i -> String.repeat (12000000 + i) "x") (List.range 1 14)
                            |> List.map String.length
                            |> List.sum
                            |> String.fromInt
                            |> Console.print
                    )
            )
        |> Task.andThen (\_ -> peak)
        |> Task.andThen
            (\mb ->
                Console.print
                    (if mb <= 256 then
                        "within the limit"

                     else
                        String.fromInt mb ++ " MB"
                    )
            )
        |> Task.andThen
            (\_ ->
                Task.defer
                    (\_ ->
                        let
                            all =
                                tails 240000 [] []

                            longest =
                                List.head all |> Maybe.withDefault []
                        in
                        ( List.length all, List.parallelMap (\x -> x + 1) longest |> List.sum )
                            |> Debug.toString
                            |> Console.print
                    )
            )
