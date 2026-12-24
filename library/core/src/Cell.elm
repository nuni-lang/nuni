module Cell exposing (Cell, new, read, update, wait)

{-| A value that tasks share, on all cores of a server: a counter, a cache, the sessions of its users.

    count : Cell Int -> Http.Request -> Task Never Http.Response
    count visits _ =
        Cell.update (\n -> ( n + 1, n + 1 )) visits
            |> Task.map (\n -> Http.text (String.fromInt n))

    main =
        Cell.new 0
            |> Task.andThen (\visits -> Http.serve address (count visits))

A change is a function from the old value to the new one, which takes effect at once and as a whole: nobody
sees half of it, and none gets lost. The function may run more than once, when another task changes the cell
meanwhile. Hold what is often changed in a `Dict` or a record: of a `List`, a change copies what comes before
the place it changes, and what is taken from its front stays in memory until the rest is gone too.

A cell is freed when nothing holds it. One that is in its own value, directly or in a function there, is not.

@docs Cell, new, read, update, wait

-}

import Basics exposing (..)
import Elm.Kernel.Host
import Host exposing (Task)
import Maybe exposing (Maybe(..))
import String exposing (String)


{-| A cell with a value. Two are equal if they are the same cell.
-}
type Cell a
    = Cell Int String


{-| A new cell.
-}
new : a -> Task x (Cell a)
new value =
    Host.Task
        (\ok _ ->
            let
                cell : String
                cell =
                    Elm.Kernel.Host.cell (giving value)
            in
            ok (Cell (idOf cell) cell)
        )


{-| The value now.
-}
read : Cell a -> Task x a
read cell =
    Host.Task (\ok _ -> ok (get cell False ()))


{-| Change the value, and get something of it, such as what was taken out of a queue.

    next : Cell (List a) -> Task x (Maybe a)
    next =
        Cell.update
            (\queue ->
                case queue of
                    first :: rest ->
                        ( rest, Just first )

                    [] ->
                        ( [], Nothing )
            )

-}
update : (a -> ( a, b )) -> Cell a -> Task x b
update change cell =
    Host.Task (\ok _ -> ok (updateNow change cell 0))


updateNow : (a -> ( a, b )) -> Cell a -> Int -> b
updateNow change cell tries =
    let
        old =
            get cell (tries >= patience)

        ( value, result ) =
            change (old ())
    in
    if put cell old (giving value) then
        result

    else
        updateNow change cell (tries + 1)


{-| Change the value once it allows that: while the function gives `Nothing`, the task waits, and the function is
called again after each change.

    take : Cell (List a) -> Task x a
    take =
        Cell.wait
            (\queue ->
                case queue of
                    first :: rest ->
                        Just ( rest, first )

                    [] ->
                        Nothing
            )

A task that is cancelled while it waits has taken nothing. One cancelled later, with more to do, takes what it
has with it: `Task.timeout 100 (take queue)` gives the item or leaves it, but in a timeout around that one, or
with an `andThen` inside, the item can be taken and then lost as the time ends.

-}
wait : (a -> Maybe ( a, b )) -> Cell a -> Task x b
wait change cell =
    Host.Task (\ok _ -> waitNow change cell ok 0)


waitNow : (a -> Maybe ( a, b )) -> Cell a -> (b -> Int) -> Int -> Int
waitNow change cell ok tries =
    let
        old =
            get cell (tries >= patience)
    in
    case change (old ()) of
        Just ( value, result ) ->
            if put cell old (giving value) then
                ok result

            else
                waitNow change cell ok (tries + 1)

        Nothing ->
            changed cell old (\_ _ -> waitNow change cell ok 0)


{-| How often a change is tried before the others have to wait for it.
-}
patience : Int
patience =
    4


{-| The runtime holds a value as a function, and needs to know nothing of its type.
-}
giving : a -> () -> a
giving value _ =
    value


idOf : String -> Int
idOf =
    Elm.Kernel.Host.cellId


get : Cell a -> Bool -> () -> a
get (Cell _ cell) alone =
    let
        give : () -> a
        give =
            Elm.Kernel.Host.cellGet cell alone
    in
    give


put : Cell a -> (() -> a) -> (() -> a) -> Bool
put (Cell _ cell) old value =
    Elm.Kernel.Host.cellPut cell old value


changed : Cell a -> (() -> a) -> (Int -> String -> Int) -> Int
changed (Cell _ cell) old then_ =
    Elm.Kernel.Host.cellWait cell old then_
