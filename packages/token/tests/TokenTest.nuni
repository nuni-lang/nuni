module TokenTest exposing (tests)

import Expect
import Task
import Test exposing (Test, describe, task)
import Token


tests : Test
tests =
    describe "Token.new"
        [ Token.new 16
            |> Task.map (\token -> String.length token |> Expect.equal 32)
            |> task "has two digits for each byte"
        , Token.new 0
            |> Task.map (Expect.equal "")
            |> task "can be empty"
        ]
