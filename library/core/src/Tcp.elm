module Tcp exposing (Connection, listen, connect, Error(..), errorToString)

{-| Connections over TCP.

@docs Connection, listen, connect, Error, errorToString

-}

import Basics exposing (..)
import Host exposing (Input, Output, Task)
import String exposing (String)
import Task


{-| Both ways of a connection.
-}
type alias Connection =
    { input : Input, output : Output }


{-| What went wrong.
-}
type Error
    = AddressInUse
    | ConnectionRefused
    | HostNotFound
    | Failed String


{-| Say what went wrong.
-}
errorToString : Error -> String
errorToString error =
    case error of
        AddressInUse ->
            "the address is in use"

        ConnectionRefused ->
            "the connection was refused"

        HostNotFound ->
            "there is no such host"

        Failed why ->
            why


errorOf : Int -> Error
errorOf code =
    if code == 98 then
        AddressInUse

    else if code == 111 then
        ConnectionRefused

    else if code == 113 then
        HostNotFound

    else
        Failed (Host.message code)


{-| Accept connections, and handle each at the same time as the others. A connection is closed when its handler
ends. While `limit` are being handled, no more are accepted. Each is handled on one core, and different ones on
different cores.

`host` is an address as numbers, or `localhost`; `0.0.0.0` is every address of the machine. It goes on until it
is cancelled.

-}
listen : { host : String, port_ : Int, limit : Int } -> (Connection -> Task Never ()) -> Task Error ()
listen config handler =
    Host.Task
        (\ok err ->
            let
                fd =
                    Host.listen config.host config.port_
            in
            if fd < 0 then
                err (errorOf (negate fd))

            else
                let
                    _ =
                        Host.push (\_ _ -> Host.close fd)

                    group =
                        Host.group 0

                    _ =
                        Host.fork group -1 (\_ _ -> acceptAll group fd (max 1 config.limit) handler)
                in
                Host.join group
                    (\_ _ ->
                        let
                            _ =
                                Host.pop 0

                            _ =
                                Host.close fd
                        in
                        ok ()
                    )
        )


acceptAll : Int -> Int -> Int -> (Connection -> Task Never ()) -> Int
acceptAll group fd limit handler =
    Host.room group
        limit
        (\_ _ ->
            Host.accept fd
                (\connection _ ->
                    if connection < 0 then
                        -- Too many descriptors are open, or the client has gone.
                        Host.sleep 10 (\_ _ -> acceptAll group fd limit handler)

                    else
                        let
                            _ =
                                Host.spread group connection (\c _ -> handle c handler)
                        in
                        acceptAll group fd limit handler
                )
        )


handle : Int -> (Connection -> Task Never ()) -> Int
handle fd handler =
    let
        _ =
            Host.push (\_ _ -> Host.close fd)

        (Host.Task run) =
            handler { input = Host.Input fd, output = Host.Output fd }
    in
    run
        (\_ ->
            let
                _ =
                    Host.pop 0
            in
            Host.close fd
        )
        never


{-| Connect to a server, use the connection, and close it whatever happens.
-}
connect : { host : String, port_ : Int } -> (Error -> x) -> (Connection -> Task x a) -> Task x a
connect { host, port_ } failure use =
    Task.bracket
        (Task.mapError failure (open host port_))
        (\fd ->
            Host.Task
                (\ok _ ->
                    let
                        _ =
                            Host.close fd
                    in
                    ok ()
                )
        )
        (\fd -> use { input = Host.Input fd, output = Host.Output fd })


open : String -> Int -> Task Error Int
open host port_ =
    Host.Task
        (\ok err ->
            Host.connect host
                port_
                (\fd _ ->
                    if fd == -22 && port_ >= 0 && port_ <= 65535 then
                        -- It is a name, not an address.
                        Host.job 10
                            host
                            ""
                            (\code address ->
                                if code < 0 then
                                    err HostNotFound

                                else
                                    Host.connect address port_ (\other _ -> opened other ok err)
                            )

                    else
                        opened fd ok err
                )
        )


opened : Int -> (Int -> Int) -> (Error -> Int) -> Int
opened fd ok err =
    if fd < 0 then
        err (errorOf (negate fd))

    else
        ok fd
