module Main exposing (main)


main : String
main =
    if False && Debug.todo "never evaluated" then
        "wrong"

    else if True || Debug.todo "never evaluated either" then
        "short-circuit"

    else
        "wrong"
