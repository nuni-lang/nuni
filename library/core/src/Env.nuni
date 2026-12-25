module Env exposing (arguments, get, workingDirectory)

{-| What the program was started with.

@docs arguments, get, workingDirectory

-}

import Elm.Kernel.Host
import Maybe exposing (Maybe)
import String exposing (String)


{-| The arguments of the command line, the program's name not among them.
-}
arguments : List String
arguments =
    Elm.Kernel.Host.arguments 0


{-| An environment variable, if it is set.
-}
get : String -> Maybe String
get =
    Elm.Kernel.Host.variable


{-| The directory the program was started in.
-}
workingDirectory : String
workingDirectory =
    Elm.Kernel.Host.directory 0
