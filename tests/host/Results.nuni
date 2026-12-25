module Main exposing (main)

{-| Tasks at the same time whose results are laid out in different ways. -}

import Console
import Task exposing (Task)


type Shape
    = Point
    | Circle Float
    | Named String (List Int)


both : (Int -> a) -> Task x (List a)
both make =
    Task.concurrent (List.map (\n -> Task.sleep (toFloat (3 - n)) |> Task.map (\_ -> make n)) (List.range 1 3))


show : List a -> Task x ()
show all =
    Console.print (Debug.toString all)


main : Task String ()
main =
    both identity
        |> Task.andThen show
        |> Task.andThen (\_ -> both (\n -> List.repeat n "a"))
        |> Task.andThen show
        |> Task.andThen (\_ -> both (\n -> { name = String.fromInt n, half = toFloat n / 2, list = [ n ] }))
        |> Task.andThen show
        |> Task.andThen (\_ -> both (\n -> if n == 1 then Point else if n == 2 then Circle 1.5 else Named "x" [ n ]))
        |> Task.andThen show
        |> Task.andThen (\_ -> both (\n -> if n == 2 then Nothing else Just ( n, [ Just "b" ] )))
        |> Task.andThen show
        |> Task.andThen (\_ -> both (\n -> (+) n) |> Task.map (List.map (\f -> f 10)))
        |> Task.andThen show
        |> Task.andThen (\_ -> both (always ()))
        |> Task.andThen show
