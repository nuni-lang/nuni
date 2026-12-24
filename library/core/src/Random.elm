module Random exposing (int, float, bytes)

{-| Random values from the system, good enough for passwords and tokens. Each call gives another one.

@docs int, float, bytes

-}

import Basics exposing (..)
import Elm.Kernel.Host
import Host exposing (Bytes)


{-| A random integer between two, both included.

    int 1 6

-}
int : Int -> Int -> Int
int a b =
    let
        low =
            min a b

        count =
            max a b - low + 1

        any =
            anyInt ()
    in
    if count > 0 then
        low + modBy count any

    else if any >= low && any <= max a b then
        -- A width of at least 2^63 wrapped. At least half of all Ints fit.
        any

    else
        int a b


anyInt : () -> Int
anyInt _ =
    Elm.Kernel.Host.randomInt 0


{-| A random number from the first up to, but not, the second.
-}
float : Float -> Float -> Float
float a b =
    a + (b - a) * (toFloat (modBy 9007199254740992 (anyInt ())) / 9007199254740992)


{-| So many random bytes.
-}
bytes : Int -> Bytes
bytes count =
    Host.Bytes (Elm.Kernel.Host.random count)
