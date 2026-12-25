module Test.Case exposing (Test(..))

{-| What a test is, for `Test` and `Test.Runner`.
-}

import Task exposing (Task)
import Test.Expectation exposing (Expectation)


type Test
    = Case String (Task Never Expectation)
    | Group String (List Test)
