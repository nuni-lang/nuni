module Main exposing (main)


x =
    Debug.log "made" (get False)


get again =
    if again then
        x

    else
        "x"


main =
    x ++ get True
