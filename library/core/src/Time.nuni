module Time exposing (Posix, now, elapsed, posixToMillis, millisToPosix)

{-| The clock.

@docs Posix, now, elapsed, posixToMillis, millisToPosix

-}

import Basics exposing (..)
import Elm.Kernel.Host


{-| A moment.
-}
type Posix
    = Posix Int


{-| The time now. It takes `()` because a name without arguments is computed once.
-}
now : () -> Posix
now _ =
    Posix (Elm.Kernel.Host.now 0)


{-| Milliseconds since some moment, for measuring: it never goes back.

    let
        start =
            Time.elapsed ()
    in
    ...

-}
elapsed : () -> Float
elapsed _ =
    Elm.Kernel.Host.elapsed 0


{-| Milliseconds since the start of 1970 (UTC).
-}
posixToMillis : Posix -> Int
posixToMillis (Posix ms) =
    ms


{-| The moment so many milliseconds after the start of 1970 (UTC).
-}
millisToPosix : Int -> Posix
millisToPosix =
    Posix
