module Test.Runner exposing (run)

{-| The program `elmx test` makes of a project's tests.

@docs run

-}

import Console
import Env
import Json.Encode as Encode
import Stream
import Task exposing (Task)
import Test.Case exposing (Test(..))
import Test.Expectation exposing (Expectation(..))


{-| Runs the tests in order, from the one with the number that is the first argument on: `elmx`
starts again after one that ends the program. The second argument is what a test's names have to
contain.

Each test writes a line before it starts and one when it is done. They begin with a character
that sets them apart from what the tests write.

-}
run : List ( String, Test ) -> Task String ()
run tests =
    let
        ( first, wanted ) =
            case Env.arguments of
                number :: text :: _ ->
                    ( Maybe.withDefault 0 (String.toInt number), text )

                _ ->
                    ( 0, "" )
    in
    List.concatMap (\( home, test ) -> cases [ home ] test) tests
        |> List.indexedMap (\number ( names, body ) -> ( number, List.reverse names, body ))
        |> List.drop first
        |> List.filter (\( _, names, _ ) -> String.contains wanted (String.join " " names))
        |> one


cases : List String -> Test -> List ( List String, Task Never Expectation )
cases names test =
    case test of
        Case name body ->
            [ ( name :: names, body ) ]

        Group name tests ->
            List.concatMap (cases (name :: names)) tests


one : List ( Int, List String, Task Never Expectation ) -> Task String ()
one tests =
    case tests of
        [] ->
            Task.succeed ()

        ( number, names, body ) :: rest ->
            tell [ ( "number", Encode.int number ), ( "names", Encode.list Encode.string names ) ]
                |> Task.andThen (\_ -> flush)
                |> Task.andThen (\_ -> Task.mapError never body)
                |> Task.andThen
                    (\expectation ->
                        case expectation of
                            Pass ->
                                tell [ ( "passed", Encode.bool True ) ]

                            Fail message ->
                                tell [ ( "passed", Encode.bool False ), ( "message", Encode.string message ) ]
                    )
                |> Task.andThen (\_ -> one rest)


{-| Writes out what was printed, as anything on standard error does. A test that never ends would
keep its line.
-}
flush : Task x ()
flush =
    Stream.writeString "" Console.stderr
        |> Task.onError (\_ -> Task.succeed ())


tell : List ( String, Encode.Value ) -> Task x ()
tell fields =
    Console.print ("\u{001E}" ++ Encode.encode 0 (Encode.object fields))
