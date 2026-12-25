module Main exposing (main)


z =
    choose False


b =
    other True


choose flag =
    if flag then
        b

    else
        String.repeat 3 "a"


other flag =
    if flag then
        z ++ "b"

    else
        "unused"


main =
    b ++ choose True
