module Http exposing
    ( serve, Request, Response
    , text, html, json, bytes, status, withStatus, withHeader
    , header, segments, queryValue
    )

{-| A server for HTTP/1.1.

    main : Task String ()
    main =
        Http.serve { host = "127.0.0.1", port_ = 8000, limit = 1000 }
            (\request ->
                case Http.segments request of
                    [ "hello", name ] ->
                        Task.succeed (Http.text ("Hello, " ++ name ++ "!"))

                    _ ->
                        Task.succeed (Http.status 404)
            )

@docs serve, Request, Response


# Responses

@docs text, html, json, bytes, status, withStatus, withHeader


# Requests

@docs header, segments, queryValue

-}

import Basics exposing (..)
import Bytes exposing (Bytes)
import Char exposing (Char)
import Host
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import Stream
import String exposing (String)
import Task exposing (Task)
import Tcp
import Tuple


{-| What a client asks for. The names of `headers` are in lower case. `query` is what follows `?` in the
address, as it was sent.
-}
type alias Request =
    { method : String
    , path : String
    , query : String
    , headers : List ( String, String )
    , body : Bytes
    }


{-| What it gets. The server adds `Content-Length` and `Connection`.
-}
type alias Response =
    { status : Int
    , headers : List ( String, String )
    , body : Bytes
    }



-- RESPONSES


{-| A plain text.
-}
text : String -> Response
text =
    typed "text/plain; charset=utf-8"


{-| A page.
-}
html : String -> Response
html =
    typed "text/html; charset=utf-8"


{-| JSON, already written as a string.
-}
json : String -> Response
json =
    typed "application/json"


typed : String -> String -> Response
typed kind content =
    bytes kind (Bytes.fromString content)


{-| Bytes of some media type.

    bytes "image/png" picture

-}
bytes : String -> Bytes -> Response
bytes kind content =
    { status = 200, headers = [ ( "Content-Type", kind ) ], body = content }


{-| Only a status, its reason as the text.
-}
status : Int -> Response
status code =
    withStatus code (text (reason code))


{-| A response with another status.
-}
withStatus : Int -> Response -> Response
withStatus code response =
    { response | status = code }


{-| A response with one more header.
-}
withHeader : String -> String -> Response -> Response
withHeader name value response =
    { response | headers = List.push ( name, value ) response.headers }



-- REQUESTS


{-| The first header of a name, in any case, of a request or a response.
-}
header : String -> { message | headers : List ( String, String ) } -> Maybe String
header name message =
    named (String.toLower name) message.headers


{-| A request's names are in lower case, a response's as its maker wrote them.
-}
named : String -> List ( String, String ) -> Maybe String
named name headers =
    case headers of
        [] ->
            Nothing

        ( key, value ) :: rest ->
            if key == name || String.length key == String.length name && String.toLower key == name then
                Just value

            else
                named name rest


find : String -> List ( String, String ) -> Maybe String
find name pairs =
    case pairs of
        [] ->
            Nothing

        ( key, value ) :: rest ->
            if key == name then
                Just value

            else
                find name rest


{-| The parts of the path between slashes, `%` codes decoded.

    "/users/42" gives [ "users", "42" ]

-}
segments : Request -> List String
segments request =
    String.split "/" request.path
        |> List.filter (\part -> part /= "")
        |> List.map (decode False)


{-| The first value of a name in the query, decoded.
-}
queryValue : String -> Request -> Maybe String
queryValue name request =
    if request.query == "" then
        Nothing

    else
        String.split "&" request.query
            |> List.map pair
            |> find name


pair : String -> ( String, String )
pair part =
    case Bytes.indexOf (Bytes.fromString "=") 0 (Bytes.fromString part) of
        Nothing ->
            ( decode True part, "" )

        Just i ->
            ( decode True (piece 0 i part), decode True (piece (i + 1) (size part) part) )


{-| `%` codes decoded, and `+` as a space where it is one.
-}
decode : Bool -> String -> String
decode plus part =
    if String.contains "%" part || plus && String.contains "+" part then
        Bytes.toList (Bytes.fromString part)
            |> decodeBytes plus []
            |> Bytes.fromList
            |> Bytes.toStringLossy

    else
        part


decodeBytes : Bool -> List Int -> List Int -> List Int
decodeBytes plus done rest =
    case rest of
        [] ->
            done

        37 :: a :: b :: after ->
            case ( hexDigit a, hexDigit b ) of
                ( Just high, Just low ) ->
                    decodeBytes plus (List.push (16 * high + low) done) after

                _ ->
                    decodeBytes plus (List.push 37 done) (a :: b :: after)

        byte :: after ->
            decodeBytes plus
                (List.push
                    (if plus && byte == 43 then
                        32

                     else
                        byte
                    )
                    done
                )
                after


hexDigit : Int -> Maybe Int
hexDigit byte =
    if byte >= 48 && byte <= 57 then
        Just (byte - 48)

    else if byte >= 97 && byte <= 102 then
        Just (byte - 87)

    else if byte >= 65 && byte <= 70 then
        Just (byte - 55)

    else
        Nothing


{-| Part of a string between two bytes, where characters start.
-}
piece : Int -> Int -> String -> String
piece from to string =
    Bytes.toStringLossy (Bytes.slice from to (Bytes.fromString string))


size : String -> Int
size string =
    Bytes.width (Bytes.fromString string)



-- SERVER


{-| Answer requests until the program is stopped. At most `limit` connections are open at once. Each is handled
at the same time as the others, and its requests one after the other.

A request may have a head of 64 KiB and a body of 16 MiB. A connection nothing comes from for a minute is closed.

SIGTERM, or Ctrl-C, stops the program. The requests that have begun are answered first, if that takes no more
than 8 seconds; then the task is cancelled, and what it is in, such as `Sqlite.withDatabase`, is closed.

-}
serve : { host : String, port_ : Int, limit : Int } -> (Request -> Task Never Response) -> Task String ()
serve config handler =
    Host.serve True config.host config.port_ config.limit (\fd -> requests handler { input = Host.Input fd, output = Host.Output fd } Bytes.empty)
        |> Task.mapError
            (\code ->
                if code == 98 then
                    "the address is in use"

                else
                    Host.message code
            )


maxHead : Int
maxHead =
    65536


maxBody : Int
maxBody =
    16777216


{-| Why a request got no answer of the handler's.
-}
type Problem
    = Gone
    | Refused Int


type alias Head =
    { request : Request, body : Body, keep : Bool, continues : Bool }


type Body
    = Length Int
    | Chunked


{-| The requests of a connection, of which `buffer` has come and is not used yet.
-}
requests : (Request -> Task Never Response) -> Tcp.Connection -> Bytes -> Task Never ()
requests handler connection buffer =
    readHead connection buffer 0
        |> Task.andThen
            (\( head, rest ) ->
                expect connection head rest
                    |> Task.andThen (\_ -> readBody connection head.body rest)
                    |> Task.map (\( body, after ) -> ( head, body, after ))
            )
        |> Task.attempt
        |> Task.andThen
            (\result ->
                case result of
                    Ok ( head, body, after ) ->
                        answer handler connection head body after

                    Err (Refused code) ->
                        respond connection False False (status code)

                    Err Gone ->
                        Task.succeed ()
            )


answer : (Request -> Task Never Response) -> Tcp.Connection -> Head -> Bytes -> Bytes -> Task Never ()
answer handler connection head body after =
    let
        request =
            head.request
    in
    handler { request | body = body }
        |> Task.andThen (respondTo connection head)
        |> Task.andThen
            (\sent ->
                if head.keep && sent then
                    requests handler connection after

                else
                    Task.succeed ()
            )


respondTo : Tcp.Connection -> Head -> Response -> Task Never Bool
respondTo connection head response =
    send connection.output (head.keep && not (Host.stopping 0)) (head.request.method == "HEAD") response
        |> Task.map (\_ -> True)
        |> Task.onError (\_ -> Task.succeed False)


respond : Tcp.Connection -> Bool -> Bool -> Response -> Task Never ()
respond connection keep bare response =
    send connection.output keep bare response
        |> Task.onError (\_ -> Task.succeed ())


{-| A client that waits to be asked for its body is asked.
-}
expect : Tcp.Connection -> Head -> Bytes -> Task Problem ()
expect connection head rest =
    if head.continues && Bytes.width rest == 0 then
        Stream.writeString "HTTP/1.1 100 Continue\u{000D}\n\u{000D}\n" connection.output
            |> Task.mapError (\_ -> Gone)

    else
        Task.succeed ()


{-| More bytes after `buffer`.
-}
more : Tcp.Connection -> Bytes -> Task Problem Bytes
more connection buffer =
    Stream.readWithin 60000 connection.input
        |> Task.mapError (\_ -> Gone)
        |> Task.andThen
            (\next ->
                case next of
                    Nothing ->
                        Task.fail Gone

                    Just come ->
                        Task.succeed (Bytes.append buffer come)
            )


{-| The head at the start of `buffer`, whose end is not before `searched`, and what follows it.
-}
readHead : Tcp.Connection -> Bytes -> Int -> Task Problem ( Head, Bytes )
readHead connection buffer searched =
    case Bytes.indexOf endOfHead searched buffer of
        Just end ->
            if end > maxHead then
                Task.fail (Refused 431)

            else
                case parseHead (Bytes.toStringLossy (Bytes.slice 0 end buffer)) of
                    Ok head ->
                        Task.succeed ( head, Bytes.slice (end + 4) (Bytes.width buffer) buffer )

                    Err code ->
                        Task.fail (Refused code)

        Nothing ->
            if Bytes.width buffer > maxHead then
                Task.fail (Refused 431)

            else
                (if Bytes.width buffer == 0 then
                    idle (more connection buffer)

                 else
                    more connection buffer
                )
                    |> Task.andThen (\longer -> readHead connection longer (max 0 (Bytes.width buffer - 3)))


{-| Between two requests: when the program is to stop, nobody waits for the next one.
-}
idle : Task x a -> Task x a
idle (Host.Task run) =
    Host.Task
        (\ok err ->
            let
                _ =
                    Host.idle 0
            in
            run ok err
        )


endOfHead : Bytes
endOfHead =
    Bytes.fromString "\u{000D}\n\u{000D}\n"


endOfLine : Bytes
endOfLine =
    Bytes.fromString "\u{000D}\n"


parseHead : String -> Result Int Head
parseHead head =
    case String.split "\u{000D}\n" head of
        [] ->
            Err 400

        "" :: rest ->
            -- An empty line may come before a request.
            case rest of
                [] ->
                    Err 400

                line :: lines ->
                    parseLines line lines

        line :: lines ->
            parseLines line lines


parseLines : String -> List String -> Result Int Head
parseLines line lines =
    case ( String.split " " line, parseHeaders lines [] ) of
        ( [ method, target, version ], Just headers ) ->
            if method == "" || not (String.startsWith "/" target || target == "*" || String.startsWith "http://" target) then
                Err 400

            else if version == "HTTP/1.1" then
                headOf True method target headers

            else if version == "HTTP/1.0" then
                headOf False method target headers

            else if String.startsWith "HTTP/" version then
                Err 505

            else
                Err 400

        _ ->
            Err 400


parseHeaders : List String -> List ( String, String ) -> Maybe (List ( String, String ))
parseHeaders lines headers =
    case lines of
        [] ->
            Just headers

        line :: rest ->
            case Bytes.indexOf colon 0 (Bytes.fromString line) of
                Nothing ->
                    Nothing

                Just i ->
                    let
                        name =
                            piece 0 i line
                    in
                    if i == 0 || not (String.all isToken name) then
                        Nothing

                    else
                        parseHeaders rest
                            (List.push ( String.toLower name, String.trim (piece (i + 1) (size line) line) ) headers)


colon : Bytes
colon =
    Bytes.fromString ":"


{-| Whether a header's name may have a character. A space or a control in one is how requests are smuggled.
-}
isToken : Char -> Bool
isToken char =
    let
        code =
            Char.toCode char
    in
    code > 32 && code < 127 && char /= '(' && char /= ')' && char /= '"' && char /= ',' && char /= '/'


headOf : Bool -> String -> String -> List ( String, String ) -> Result Int Head
headOf recent method target headers =
    let
        connection =
            String.toLower (Maybe.withDefault "" (find "connection" headers))

        keep =
            if recent then
                not (String.contains "close" connection)

            else
                String.contains "keep-alive" connection

        ( path, query ) =
            splitTarget (withoutHost target)

        request =
            { method = method, path = path, query = query, headers = headers, body = Bytes.empty }

        continues =
            String.toLower (Maybe.withDefault "" (find "expect" headers)) == "100-continue"

        lengths =
            List.filter (\( name, _ ) -> name == "content-length") headers
    in
    if recent && find "host" headers == Nothing then
        Err 400

    else
        case ( find "transfer-encoding" headers, lengths ) of
            ( Nothing, [] ) ->
                Ok { request = request, body = Length 0, keep = keep, continues = False }

            ( Nothing, [ ( _, digits ) ] ) ->
                if digits == "" || not (String.all Char.isDigit digits) then
                    Err 400

                else
                    case String.toInt digits of
                        Just length ->
                            if length > maxBody then
                                Err 413

                            else
                                Ok { request = request, body = Length length, keep = keep, continues = continues }

                        Nothing ->
                            Err 413

            ( Just coding, [] ) ->
                if String.toLower coding == "chunked" && recent then
                    Ok { request = request, body = Chunked, keep = keep, continues = continues }

                else
                    Err 501

            _ ->
                -- Two lengths, or a length and chunks: where the request ends is a matter of opinion.
                Err 400


{-| A target may be a whole address, as sent to a proxy.
-}
withoutHost : String -> String
withoutHost target =
    if String.startsWith "/" target || target == "*" then
        target

    else
        case Bytes.indexOf (Bytes.fromString "/") 7 (Bytes.fromString target) of
            Just i ->
                piece i (size target) target

            Nothing ->
                "/"


splitTarget : String -> ( String, String )
splitTarget target =
    case Bytes.indexOf (Bytes.fromString "?") 0 (Bytes.fromString target) of
        Nothing ->
            ( target, "" )

        Just i ->
            ( piece 0 i target, piece (i + 1) (size target) target )


{-| A request's body, and what comes after it.
-}
readBody : Tcp.Connection -> Body -> Bytes -> Task Problem ( Bytes, Bytes )
readBody connection body buffer =
    case body of
        Length length ->
            readLength connection length buffer

        Chunked ->
            readChunks connection Bytes.empty buffer


readLength : Tcp.Connection -> Int -> Bytes -> Task Problem ( Bytes, Bytes )
readLength connection length buffer =
    if Bytes.width buffer >= length then
        Task.succeed ( Bytes.slice 0 length buffer, Bytes.slice length (Bytes.width buffer) buffer )

    else if length - Bytes.width buffer > 65536 then
        readLarge connection.input buffer (length - Bytes.width buffer)
            |> Task.andThen (readLength connection length)

    else
        more connection buffer
            |> Task.andThen (readLength connection length)


{-| Let the host read up to the remaining length in one go when it is already available.
-}
readLarge : Stream.Input -> Bytes -> Int -> Task Problem Bytes
readLarge (Host.Input fd) (Host.Bytes prefix) remaining =
    Host.ask (Host.receiveInto fd prefix remaining 60000) (\_ -> Gone) (\_ raw -> Host.Bytes raw)
        |> Task.andThen
            (\part ->
                if Bytes.width part == 0 then
                    Task.fail Gone

                else
                    Task.succeed part
            )


readChunks : Tcp.Connection -> Bytes -> Bytes -> Task Problem ( Bytes, Bytes )
readChunks connection body buffer =
    readLine connection buffer
        |> Task.andThen
            (\( line, rest ) ->
                case chunkSize line of
                    Nothing ->
                        Task.fail (Refused 400)

                    Just 0 ->
                        readTrailers connection rest
                            |> Task.map (\after -> ( body, after ))

                    Just length ->
                        if length > maxBody || length + Bytes.width body > maxBody then
                            Task.fail (Refused 413)

                        else
                            readLength connection (length + 2) rest
                                |> Task.andThen
                                    (\( chunk, after ) ->
                                        if Bytes.slice length (length + 2) chunk == endOfLine then
                                            readChunks connection (Bytes.append body (Bytes.slice 0 length chunk)) after

                                        else
                                            Task.fail (Refused 400)
                                    )
            )


{-| The digits of a chunk's length, before any extension.
-}
chunkSize : String -> Maybe Int
chunkSize line =
    let
        digits =
            case Bytes.indexOf (Bytes.fromString ";") 0 (Bytes.fromString line) of
                Just i ->
                    String.trim (piece 0 i line)

                Nothing ->
                    String.trim line
    in
    if digits == "" || size digits > 8 then
        Nothing

    else
        List.foldl
            (\byte total -> Maybe.map2 (\digit sum -> 16 * sum + digit) (hexDigit byte) total)
            (Just 0)
            (Bytes.toList (Bytes.fromString digits))


readTrailers : Tcp.Connection -> Bytes -> Task Problem Bytes
readTrailers connection buffer =
    readLine connection buffer
        |> Task.andThen
            (\( line, rest ) ->
                if line == "" then
                    Task.succeed rest

                else
                    readTrailers connection rest
            )


readLine : Tcp.Connection -> Bytes -> Task Problem ( String, Bytes )
readLine connection buffer =
    case Bytes.indexOf endOfLine 0 buffer of
        Just end ->
            Task.succeed
                ( Bytes.toStringLossy (Bytes.slice 0 end buffer)
                , Bytes.slice (end + 2) (Bytes.width buffer) buffer
                )

        Nothing ->
            if Bytes.width buffer > 4096 then
                Task.fail (Refused 400)

            else
                more connection buffer
                    |> Task.andThen (readLine connection)


{-| A response as it is sent; to `HEAD` without its body.
-}
send : Stream.Output -> Bool -> Bool -> Response -> Task () ()
send output keep bare response =
    let
        bodiless =
            response.status == 204 || response.status == 304 || response.status < 200

        length =
            if bodiless then
                ""

            else
                "Content-Length: " ++ String.fromInt (Bytes.width response.body) ++ "\u{000D}\n"

        connection =
            if keep then
                "\u{000D}\n"

            else
                "Connection: close\u{000D}\n\u{000D}\n"

        head =
            List.foldl
                (\( name, value ) before -> before ++ clean name ++ ": " ++ clean value ++ "\u{000D}\n")
                ("HTTP/1.1 " ++ String.fromInt response.status ++ " " ++ reason response.status ++ "\u{000D}\n")
                response.headers
                ++ length
                ++ connection
    in
    if bare || bodiless then
        Stream.writeString head output |> Task.mapError (\_ -> ())

    else if Bytes.width response.body >= 65536 then
        writePair output head response.body

    else
        Stream.write (Bytes.append (Bytes.fromString head) response.body) output |> Task.mapError (\_ -> ())


writePair : Stream.Output -> String -> Bytes -> Task () ()
writePair (Host.Output fd) head (Host.Bytes body) =
    Host.ask (Host.sendPair fd head body) (\_ -> ()) (\_ _ -> ())


{-| A header without line breaks: a value from a client must not start another header.
-}
clean : String -> String
clean value =
    if String.contains "\u{000D}" value || String.contains "\n" value then
        String.filter (\c -> c /= '\u{000D}' && c /= '\n') value

    else
        value


reason : Int -> String
reason code =
    case code of
        200 ->
            "OK"

        201 ->
            "Created"

        202 ->
            "Accepted"

        204 ->
            "No Content"

        301 ->
            "Moved Permanently"

        302 ->
            "Found"

        303 ->
            "See Other"

        304 ->
            "Not Modified"

        307 ->
            "Temporary Redirect"

        308 ->
            "Permanent Redirect"

        400 ->
            "Bad Request"

        401 ->
            "Unauthorized"

        403 ->
            "Forbidden"

        404 ->
            "Not Found"

        405 ->
            "Method Not Allowed"

        409 ->
            "Conflict"

        413 ->
            "Content Too Large"

        415 ->
            "Unsupported Media Type"

        422 ->
            "Unprocessable Content"

        429 ->
            "Too Many Requests"

        431 ->
            "Request Header Fields Too Large"

        500 ->
            "Internal Server Error"

        501 ->
            "Not Implemented"

        503 ->
            "Service Unavailable"

        505 ->
            "HTTP Version Not Supported"

        _ ->
            "Status"
