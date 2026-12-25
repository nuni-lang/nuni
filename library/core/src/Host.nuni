module Host exposing (..)

{-| What `Task` and the modules of the host are made of. A program cannot import it.

A step is a call that ends in an `Int` nobody reads: it told the runtime what its fiber waits for and
which step comes then (`Elm.Kernel.Host`), or nothing, and the fiber ends.
-}

import Basics exposing (..)
import Elm.Kernel.Host
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import String exposing (String)


{-| Its first step, given what follows a result and what follows a failure.
-}
type Task x a
    = Task ((a -> Int) -> (x -> Int) -> Int)


{-| Bytes, held as a string that need not be UTF-8.
-}
type Bytes
    = Bytes String


{-| JSON, as `Json.Encode.Value`.
-}
type Json
    = JsonNull
    | JsonBool Bool
    | JsonInt Int
    | JsonFloat Float
    | JsonString String
    | JsonList (List Json)
    | JsonObject (List ( String, Json ))


{-| A value of SQLite, as `Sqlite.Encode.Value`.
-}
type Sql
    = SqlNull
    | SqlInt Int
    | SqlFloat Float
    | SqlText String
    | SqlBytes String


{-| How to read a row, as `Sqlite.Decode.Decoder`: the rows, the cell the row starts at, and the column, or -1
for the whole row.
-}
type SqlDecoder a
    = SqlDecoder (String -> Int -> Int -> Result SqlMistake a)


{-| The column, and what is wrong there.
-}
type SqlMistake
    = SqlMistake String String


{-| Values that come one after the other, as `Stream.Stream`: those of a list, those of a task that opens nothing, or what
a function opens in a scope (runtime/src/streams.c).
-}
type Stream x a
    = Known (List a)
    | Plain (Task x (Step x a))
    | Stream (Int -> Task x (Step x a))


{-| Where a stream has got to: its end, some values and how to get those after them, or all bytes that a descriptor
still gives, at most so many (-1: any), which the system can move on its own, or else the last task gets them.
-}
type Step x a
    = End
    | More (List a) (Task x (Step x a))
    | Bulk (Moving x a)


{-| See `Step`. `from` is -1 if only the program can get them. `whole` gets them all together, if that is faster.
-}
type alias Moving x a =
    { from : Int
    , most : Int
    , failure : Int -> Maybe x
    , pieces : Task x (Step x a)
    , whole : Maybe (Task x (List a))
    }


{-| Where values go, as `Sink.Sink`. It is opened in a scope.
-}
type Sink x a
    = Sink (Int -> Task x (Drain x a))


{-| An open sink: how to give it values, and how to end. `to` is the descriptor bytes go to as they are, or -1.
-}
type alias Drain x a =
    { to : Int, failure : Int -> x, put : List a -> Task x (), end : Task x () }


{-| The same as `print`, and the end of the line: another core prints nothing between.
-}
printLine : Int -> String -> Int
printLine =
    Elm.Kernel.Host.printLine


{-| The first step of a program whose `main` is `task`.
-}
perform : Task String () -> Int
perform (Task run) =
    run (\_ -> 0) fail


fail : String -> Int
fail text =
    let
        _ =
            printLine 2 text
    in
    exit 1


print : Int -> String -> Int
print =
    Elm.Kernel.Host.print


{-| Runs `go`, once the queue comes to this fiber again if it has gone on for long. A chain of tasks
that wait for nothing so neither fills the stack nor keeps the others waiting.
-}
step : (() -> Int) -> Int
step go =
    if deep 0 then
        later (\_ _ -> go ())

    else
        go ()


deep : Int -> Bool
deep =
    Elm.Kernel.Host.deep


{-| A task that asks the runtime for something: an answer below 0 is an error's number.
-}
ask : ((Int -> String -> Int) -> Int) -> (Int -> x) -> (Int -> String -> a) -> Task x a
ask request failure success =
    Task
        (\ok err ->
            request
                (\code text ->
                    if code < 0 then
                        err (failure (negate code))

                    else
                        ok (success code text)
                )
        )


{-| The system's words for error `code`.
-}
message : Int -> String
message =
    Elm.Kernel.Host.message


{-| The next step, when it is this fiber's turn again.
-}
later : (Int -> String -> Int) -> Int
later =
    Elm.Kernel.Host.later


{-| What the fiber does if it is cancelled, before what was pushed earlier.
-}
push : (Int -> String -> Int) -> Int
push =
    Elm.Kernel.Host.push


{-| Takes back what was pushed last.
-}
pop : Int -> Int
pop =
    Elm.Kernel.Host.pop


{-| Adjust the mask depth. A nonzero result means cancellation is now due.
-}
mask : Int -> Int
mask =
    Elm.Kernel.Host.mask


{-| A new group, which the fiber is to join in this step.
-}
group : Int -> Int
group =
    Elm.Kernel.Host.group


{-| Starts a fiber in a group. Its first step gets the descriptor it is to have, or a number below 0.
-}
fork : Int -> Int -> (Int -> String -> Int) -> Int
fork =
    Elm.Kernel.Host.fork


{-| Starts a fiber as `fork` does, on another core if there is one: it shares nothing with the others. Its first
step has to be the same for all of the group's fibers.
-}
spread : Int -> Int -> (Int -> String -> Int) -> Int
spread =
    Elm.Kernel.Host.spread


{-| Goes on when all fibers of a group have ended.
-}
join : Int -> (Int -> String -> Int) -> Int
join =
    Elm.Kernel.Host.join


{-| Goes on when a group has fewer than so many other fibers.
-}
room : Int -> Int -> (Int -> String -> Int) -> Int
room =
    Elm.Kernel.Host.room


{-| Cancels the other fibers of a group, and says what follows its join. The first call counts.
-}
settle : Int -> (Int -> String -> Int) -> Int
settle =
    Elm.Kernel.Host.settle


{-| Goes on after so many milliseconds.
-}
sleep : Float -> (Int -> String -> Int) -> Int
sleep =
    Elm.Kernel.Host.sleep


{-| Up to so many bytes of a descriptor, within so many milliseconds (0: any).
-}
receive : Int -> Int -> Float -> (Int -> String -> Int) -> Int
receive =
    Elm.Kernel.Host.receive


{-| Read some of the remaining bytes into the buffer that already holds the prefix.
-}
receiveInto : Int -> String -> Int -> Float -> (Int -> String -> Int) -> Int
receiveInto =
    Elm.Kernel.Host.receiveInto


{-| The next line of standard input, with 1; 0 at the end.
-}
line : (Int -> String -> Int) -> Int
line =
    Elm.Kernel.Host.line


{-| The next connection of a listening socket.
-}
accept : Int -> (Int -> String -> Int) -> Int
accept =
    Elm.Kernel.Host.accept


{-| Writes all of some bytes to a descriptor.
-}
send : Int -> String -> (Int -> String -> Int) -> Int
send =
    Elm.Kernel.Host.send


{-| Send two buffers on a socket in order.
-}
sendPair : Int -> String -> String -> (Int -> String -> Int) -> Int
sendPair =
    Elm.Kernel.Host.sendPair


{-| Connects to an address written as numbers, and a port.
-}
connect : String -> Int -> (Int -> String -> Int) -> Int
connect =
    Elm.Kernel.Host.connect


{-| Closes a descriptor.
-}
close : Int -> Int
close =
    Elm.Kernel.Host.close


{-| A socket listening at an address and a port, or an error below 0.
-}
listen : String -> Int -> Int
listen =
    Elm.Kernel.Host.listen


{-| Does operation `op` (runtime/src/host.c) on another thread.
-}
job : Int -> String -> String -> (Int -> String -> Int) -> Int
job =
    Elm.Kernel.Host.job


{-| Ends the program.
-}
exit : Int -> a
exit =
    Elm.Kernel.Host.exit


{-| What the fiber waits for next ends when the program is to stop.
-}
idle : Int -> Int
idle =
    Elm.Kernel.Host.idle


serving : Int -> Int
serving =
    Elm.Kernel.Host.serving


{-| Whether the program is to stop, and its servers end what they have begun.
-}
stopping : Int -> Bool
stopping =
    Elm.Kernel.Host.stopping


{-| `Tcp.listen`, given how to handle a descriptor; it fails with an error's number.

If it is `gentle`, a signal that stops the program ends only what is `idle`, and the program goes on being
cancelled once all handlers have ended, or after some seconds.

-}
serve : Bool -> String -> Int -> Int -> (Int -> Task Never ()) -> Task Int ()
serve gentle host port_ limit handler =
    Task
        (\ok err ->
            let
                fd =
                    listen host port_
            in
            if fd < 0 then
                err (negate fd)

            else
                let
                    count =
                        if gentle then
                            1

                        else
                            0

                    _ =
                        serving count

                    end () =
                        let
                            _ =
                                serving (negate count)
                        in
                        close fd

                    _ =
                        push (\_ _ -> end ())

                    all =
                        group 0

                    _ =
                        fork all -1 (\_ _ -> acceptAll all gentle fd (max 1 limit) handler)
                in
                join all
                    (\_ _ ->
                        let
                            _ =
                                pop 0

                            _ =
                                end ()
                        in
                        if gentle && stopping 0 then
                            -- The rest is cancelled.
                            sleep 1.0e9 (\_ _ -> 0)

                        else
                            ok ()
                    )
        )


acceptAll : Int -> Bool -> Int -> Int -> (Int -> Task Never ()) -> Int
acceptAll all gentle fd limit handler =
    room all
        limit
        (\_ _ ->
            let
                _ =
                    if gentle then
                        idle 0

                    else
                        0
            in
            accept fd
                (\connection _ ->
                    if connection == -125 then
                        -- The program is to stop, and nobody waits to be accepted.
                        close fd

                    else if connection < 0 then
                        -- Too many descriptors are open, or the client has gone.
                        sleep 10 (\_ _ -> acceptAll all gentle fd limit handler)

                    else
                        let
                            _ =
                                spread all connection (\c _ -> handle c handler)
                        in
                        acceptAll all gentle fd limit handler
                )
        )


handle : Int -> (Int -> Task Never ()) -> Int
handle fd handler =
    let
        _ =
            push (\_ _ -> close fd)

        (Task run) =
            handler fd
    in
    run
        (\_ ->
            let
                _ =
                    pop 0
            in
            close fd
        )
        never


{-| How to read a value of JSON, as `Json.Decode.Decoder`. It is given the text, its index (runtime/src/json.c), and
the node of the value there.
-}
type JsonDecoder a
    = JsonDecoder (String -> String -> Int -> Result Problem a)


{-| Why a value cannot be read, as `Codec.Problem`: the way to the place in it, and what is wrong there.
-}
type Problem
    = Problem String String


expected : String -> String -> Int -> Result Problem a
expected what nodes node =
    let
        found =
            case Elm.Kernel.Host.jsonKind nodes node of
                0 ->
                    "null"

                1 ->
                    "a boolean"

                2 ->
                    "a number"

                3 ->
                    "a number"

                6 ->
                    "an array"

                7 ->
                    "an object"

                _ ->
                    "a string"
    in
    Err (Problem "" ("expected " ++ what ++ ", but this is " ++ found))


stringAt : String -> String -> Int -> Result Problem String
stringAt text nodes node =
    let
        kind =
            Elm.Kernel.Host.jsonKind nodes node
    in
    if kind == 4 || kind == 5 then
        Ok (Elm.Kernel.Host.jsonText text nodes node)

    else
        expected "a string" nodes node


intAt : String -> String -> Int -> Result Problem Int
intAt text nodes node =
    if Elm.Kernel.Host.jsonKind nodes node == 2 then
        if Elm.Kernel.Host.jsonFits text nodes node then
            Ok (Elm.Kernel.Host.jsonInt text nodes node)

        else
            Err (Problem "" "this number is too large for an Int")

    else if Elm.Kernel.Host.jsonKind nodes node == 3 then
        Err (Problem "" "expected a whole number")

    else
        expected "a whole number" nodes node


floatAt : String -> String -> Int -> Result Problem Float
floatAt text nodes node =
    let
        kind =
            Elm.Kernel.Host.jsonKind nodes node
    in
    if kind == 2 || kind == 3 then
        Ok (Elm.Kernel.Host.jsonFloat text nodes node)

    else
        expected "a number" nodes node


boolAt : String -> String -> Int -> Result Problem Bool
boolAt text nodes node =
    if Elm.Kernel.Host.jsonKind nodes node == 1 then
        Ok (Elm.Kernel.Host.jsonBool nodes node)

    else
        expected "a boolean" nodes node


{-| Runs what opens things in a scope, and closes them whatever happens.
-}
scoped : (Int -> Task x a) -> Task x a
scoped body =
    Task
        (\ok err ->
            let
                all =
                    scope 0

                _ =
                    push (\_ _ -> unwind all (\_ _ -> 0))

                end next =
                    let
                        _ =
                            pop 0
                    in
                    unwind all (\_ _ -> next ())

                (Task run) =
                    body all
            in
            run (\a -> end (\_ -> ok a)) (\x -> end (\_ -> err x))
        )


shut : Int -> Task x ()
shut all =
    Task (\ok _ -> unwind all (\_ _ -> ok ()))


{-| Gets something and has the scope give it back. Getting it is not interrupted.
-}
acquire : Int -> Task x r -> (r -> Task Never ()) -> Task x r
acquire all (Task get) giveBack =
    Task
        (\ok err ->
            let
                _ =
                    mask 1

                stopped _ =
                    mask -1 /= 0
            in
            get
                (\r ->
                    let
                        _ =
                            own all
                                (\_ _ ->
                                    let
                                        (Task back) =
                                            giveBack r
                                    in
                                    back (\_ -> closed 0) never
                                )
                    in
                    if stopped () then
                        0

                    else
                        ok r
                )
                (\x ->
                    if stopped () then
                        0

                    else
                        err x
                )
        )


{-| A new scope in another, or in none (0).
-}
scope : Int -> Int
scope =
    Elm.Kernel.Host.scope


{-| Has a scope close something, which ends in `closed`.
-}
own : Int -> (Int -> String -> Int) -> Int
own =
    Elm.Kernel.Host.own


{-| Closes all in a scope, the latest first, and the scope. That is not interrupted, but does not go on if it was to be.
-}
unwind : Int -> (Int -> String -> Int) -> Int
unwind =
    Elm.Kernel.Host.unwind


closed : Int -> Int
closed =
    Elm.Kernel.Host.closed


{-| What one fiber waits for until another tells it.
-}
latch : Int -> Int
latch =
    Elm.Kernel.Host.latch


await : Int -> (Int -> String -> Int) -> Int
await =
    Elm.Kernel.Host.await


tell : Int -> Int
tell =
    Elm.Kernel.Host.tell


{-| A group whose fibers go on beside the one that made it, until a scope disbands it.
-}
band : Int -> Int
band all =
    let
        fibers =
            Elm.Kernel.Host.band 0

        _ =
            own all (\_ _ -> disband fibers (\_ _ -> closed 0))
    in
    fibers


disband : Int -> (Int -> String -> Int) -> Int
disband =
    Elm.Kernel.Host.disband


{-| Gives bytes back to a descriptor, to be received next.
-}
putBack : Int -> String -> Int
putBack =
    Elm.Kernel.Host.putBack


{-| A number kept with a descriptor.
-}
note : Int -> Int -> Int
note =
    Elm.Kernel.Host.note


noted : Int -> Int
noted =
    Elm.Kernel.Host.noted


{-| What a group's fibers share. Whoever takes it puts it back in the same step.
-}
share : Int -> a -> Int
share fibers a =
    let
        give : () -> a
        give _ =
            a
    in
    Elm.Kernel.Host.hold fibers give


shared : Int -> a
shared fibers =
    let
        give : () -> a
        give =
            Elm.Kernel.Host.held fibers
    in
    give ()


{-| Goes on once the other side of a connection has gone, without reading.
-}
hangup : Int -> (Int -> String -> Int) -> Int
hangup =
    Elm.Kernel.Host.hangup


{-| Ends what is written to a socket.
-}
finish : Int -> Int
finish =
    Elm.Kernel.Host.finish


open : Stream x a -> Int -> Task x (Step x a)
open stream all =
    case stream of
        Known list ->
            Task (\ok _ -> ok (known list))

        Plain first ->
            first

        Stream begin ->
            begin all


{-| Runs what goes through a stream, in a scope if the stream needs one.
-}
running : Stream x a -> (Task x (Step x a) -> Task x b) -> Task x b
running stream use =
    case stream of
        Stream begin ->
            scoped (\all -> use (begin all))

        _ ->
            use (open stream 0)


known : List a -> Step x a
known list =
    case list of
        [] ->
            End

        _ ->
            More list (Task (\ok _ -> ok End))


{-| Moves up to so many bytes (-1: all) from one descriptor to another inside the system: how many, or -38 if it cannot
for these two, or a number below 0 for an error, less 1000 if it was in writing (runtime/src/transfer.c).
-}
transfer : Int -> Int -> Int -> (Int -> String -> Int) -> Int
transfer =
    Elm.Kernel.Host.transfer


{-| Starts a program with arguments that each end in a zero byte: its number, and the descriptors of its input, output
and errors (runtime/src/process.c).
-}
start : String -> String -> (Int -> String -> Int) -> Int
start =
    Elm.Kernel.Host.start


{-| How the program of a number has ended, once it has.
-}
exited : Int -> (Int -> String -> Int) -> Int
exited =
    Elm.Kernel.Host.exited


{-| Lets go of the number of a program that has ended.
-}
forget : Int -> Int
forget =
    Elm.Kernel.Host.forget


signal : Int -> Int -> Int
signal =
    Elm.Kernel.Host.signal


{-| Where a byte is last, or -1.
-}
lastByte : String -> Int -> Int
lastByte =
    Elm.Kernel.Host.lastByte
