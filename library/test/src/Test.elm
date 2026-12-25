module Test exposing (Test, test, task, describe)

{-| Tests, which `elmx test` runs: every `Test` that a module in `tests/` exposes.

    module MarkdownTest exposing (slugs)

    import Expect
    import Markdown
    import Test exposing (Test, describe, test)

    slugs : Test
    slugs =
        describe "slug"
            [ test "is lowercase with dashes"
                (\_ -> Markdown.slug "The Host" |> Expect.equal "the-host")
            , test "drops punctuation"
                (\_ -> Markdown.slug "5c: grep!" |> Expect.equal "5c-grep")
            ]

@docs Test, test, task, describe

-}

import Expect exposing (Expectation)
import Task exposing (Task)
import Test.Case exposing (Test(..))


{-| A test, or some with a name for them all.
-}
type alias Test =
    Test.Case.Test


{-| A test of values. What it does is a function, so that it runs when its turn comes.

    test "adds" (\_ -> 1 + 1 |> Expect.equal 2)

-}
test : String -> (() -> Expectation) -> Test
test name body =
    Case name (Task.defer (\_ -> Task.succeed (body ())))


{-| A test of a task, such as the handler of an HTTP server. It fails if the task does.

    task "greets"
        (respond { method = "GET", path = "/", query = "", headers = [], body = Bytes.empty }
            |> Task.map (\response -> response.status |> Expect.equal 200)
        )

-}
task : String -> Task x Expectation -> Test
task name body =
    Case name
        (Task.onError
            (\error -> Task.succeed (Expect.fail ("The task failed with\n\n" ++ Debug.toString error)))
            body
        )


{-| Tests about one thing.
-}
describe : String -> List Test -> Test
describe name tests =
    Group name tests
