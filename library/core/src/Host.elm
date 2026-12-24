module Host exposing (..)

{-| What `Task` and the modules of the host are made of. A program cannot import it.

A step is a call that ends in an `Int` nobody reads: it told the runtime what its fiber waits for and
which step comes then (`Elm.Kernel.Host`), or nothing, and the fiber ends.
-}

import Basics exposing (..)
import Elm.Kernel.Host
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


type Input
    = Input Int


type Output
    = Output Int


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
