module Token exposing (new)

{-| Random names nobody can guess.
-}

import Bytes
import Random
import Task exposing (Task)


{-| So many random bytes in hexadecimal.
-}
new : Int -> Task x String
new count =
    Task.defer
        (\_ ->
            Random.bytes count
                |> Bytes.toList
                |> List.concatMap (\byte -> [ digit (byte // 16), digit (modBy 16 byte) ])
                |> String.fromList
                |> Task.succeed
        )


digit : Int -> Char
digit n =
    if n < 10 then
        Char.fromCode (48 + n)

    else
        Char.fromCode (87 + n)
