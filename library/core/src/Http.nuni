module Http exposing
    ( serve, Request, Response
    , readBytes, readText, readJson
    , text, html, json, bytes, status, withStatus, withHeader
    , stream, file, events, Event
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


# Requests

@docs header, segments, queryValue, readBytes, readText, readJson


# Responses

@docs text, html, json, bytes, status, withStatus, withHeader


# Large and endless responses

@docs stream, file, events, Event

-}

import Basics exposing (..)
import Bytes exposing (Bytes)
import Cell
import Char exposing (Char)
import Codec exposing (Decode)
import File
import Host exposing (Step(..), Stream(..))
import Json
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import Stream exposing (Stream)
import String exposing (String)
import Task exposing (Task)
import Tuple


{-| What a client asks for. The names of `headers` are in lower case. `query` is what follows `?` in the
address, as it was sent.

The body comes as the client sends it, and is read once: a second reader gets an empty stream. It need not be read.
`readJson` and the others do so for what is not large, and a file can go to the disk as it comes:

    request.body
        |> Stream.mapError Stream.errorToString
        |> Stream.into (Sink.mapError File.errorToString (File.sink "upload"))

-}
type alias Request =
    { method : String
    , path : String
    , query : String
    , headers : List ( String, String )
    , body : Stream Stream.Error Bytes
    }


{-| What it gets. The server adds `Connection`, and `Content-Length` if all of the body is there already
(`Stream.fromList`). Any other body goes out as it comes; if it fails, the connection is closed, and the client knows
that something is missing.
-}
type alias Response =
    { status : Int
    , headers : List ( String, String )
    , body : Stream String Bytes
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
    { status = 200, headers = [ ( "Content-Type", kind ) ], body = Known [ content ] }


{-| Bytes of some media type, sent as they come.

    Http.stream "text/csv" (Stream.map toRow orders |> Stream.map Bytes.fromString)

-}
stream : String -> Stream String Bytes -> Response
stream kind content =
    { status = 200, headers = [ ( "Content-Type", kind ) ], body = content }


{-| A file of some media type. The system moves it to the connection, so its size does not matter.
-}
file : String -> String -> Task File.Error Response
file kind path =
    File.info path
        |> Task.map
            (\info ->
                { status = 200
                , headers = [ ( "Content-Type", kind ), ( "Content-Length", String.fromInt info.size ) ]
                , body = Stream.mapError File.errorToString (File.stream path)
                }
            )


{-| Something that happened, for a page that listens (`EventSource`). `name` may be empty.
-}
type alias Event =
    { name : String, data : String }


{-| Events, each sent when it comes. The stream is closed when the client goes away.
-}
events : Stream String Event -> Response
events happening =
    { status = 200
    , headers = [ ( "Content-Type", "text/event-stream" ), ( "Cache-Control", "no-cache" ) ]
    , body = Stream.map (\event -> Bytes.fromString (eventText event)) happening
    }


eventText : Event -> String
eventText { name, data } =
    List.foldl (\line before -> before ++ "data: " ++ line ++ "\n")
        (if name == "" then
            ""

         else
            "event: " ++ clean name ++ "\n"
        )
        (String.lines data)
        ++ "\n"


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


{-| All of a request's body, if it has at most so many bytes. If it has more, or does not come, the task fails with a
response that says so.
-}
readBytes : Int -> Request -> Task Response Bytes
readBytes most request =
    let
        refused error =
            case error of
                Stream.TimedOut ->
                    status 408

                _ ->
                    status 400
    in
    case Maybe.andThen String.toInt (find "content-length" request.headers) of
        Just length ->
            if length > most then
                Task.fail (status 413)

            else
                Task.mapError refused (Stream.collect request.body)

        Nothing ->
            request.body
                |> Stream.mapError refused
                |> Stream.limit most (status 413)
                |> Stream.collect


{-| The same as text. A body that is not UTF-8 is refused.
-}
readText : Int -> Request -> Task Response String
readText most request =
    readBytes most request
        |> Task.andThen
            (\content ->
                case Bytes.toString content of
                    Just some ->
                        Task.succeed some

                    Nothing ->
                        Task.fail (withStatus 400 (text "the body is not UTF-8"))
            )


{-| A request's body from JSON, as `Json.decode` reads it.

    create : Http.Request -> Task Never Http.Response
    create request =
        Http.readJson 65536 request
            |> Task.andThen (\order -> save order)
            |> Task.map (\_ -> Http.status 201)
            |> Task.onError Task.succeed

-}
readJson : Decode a => Int -> Request -> Task Response a
readJson most request =
    readBytes most request
        |> Task.andThen
            (\content ->
                case Json.decode content of
                    Ok a ->
                        Task.succeed a

                    Err error ->
                        Task.fail (withStatus 400 (text (Json.errorToString error)))
            )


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

A request may have a head of 64 KiB. How much of its body is read, and when, is for the handler to say. A connection
nothing comes from for a minute is closed.

SIGTERM, or Ctrl-C, stops the program. The requests that have begun are answered first, if that takes no more
than 8 seconds; then the task is cancelled, and what it is in, such as `Sqlite.withDatabase`, is closed.

-}
serve : { host : String, port_ : Int, limit : Int } -> (Request -> Task Never Response) -> Task String ()
serve config handler =
    Host.serve True config.host config.port_ config.limit (\fd -> requests handler fd Bytes.empty)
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


{-| Why a request got no answer of the handler's.
-}
type Problem
    = Gone
    | Refused Int


type alias Head =
    { request : Request, body : Body, keep : Bool, continues : Bool, recent : Bool }


type Body
    = Length Int
    | Chunked


{-| The requests of a connection, of which `buffer` has come and is not used yet.
-}
requests : (Request -> Task Never Response) -> Int -> Bytes -> Task Never ()
requests handler fd buffer =
    readHead fd buffer 0
        |> Task.attempt
        |> Task.andThen
            (\result ->
                case result of
                    Ok ( head, rest ) ->
                        answer handler fd head rest

                    Err (Refused code) ->
                        respond fd False False True (status code)
                            |> Task.andThen (\_ -> leave fd 16)

                    Err Gone ->
                        Task.succeed ()
            )


{-| Only the first run may read, and none after the handler has ended: the next request comes then.
-}
withBody : Request -> Task Stream.Error (Step Stream.Error Bytes) -> (Request -> Task Never Bool) -> Task Never Bool
withBody request from use =
    Cell.new True
        |> Task.andThen
            (\fresh ->
                let
                    claim =
                        Cell.update (\first -> ( False, first )) fresh

                    body =
                        Plain (claim |> Task.andThen (\first -> if first then from else Task.succeed End))
                in
                use { request | body = body }
                    |> Task.finally (Task.map (\_ -> ()) claim)
            )


{-| A body that has come with the head is given as it is. The number kept with the descriptor says what is left of
another (`bodyStep`).
-}
answer : (Request -> Task Never Response) -> Int -> Head -> Bytes -> Task Never ()
answer handler fd head rest =
    let
        request =
            head.request

        come =
            Bytes.width rest

        whole length =
            (if length == 0 then
                handler request |> Task.andThen (respondTo fd head)

             else
                let
                    _ =
                        Host.note fd buffered
                in
                handler { request | body = Plain (Task.defer (\_ -> bufferedStep fd (Bytes.slice 0 length rest))) }
                    |> Task.andThen (respondTo fd head)
                    |> Task.map
                        (\sent ->
                            let
                                _ =
                                    Host.note fd 0
                            in
                            sent
                        )
            )
                |> Task.andThen
                    (\sent ->
                        if head.keep && sent then
                            requests handler fd (Bytes.slice length come rest)

                        else
                            Task.succeed ()
                    )

        coming left =
            let
                _ =
                    giveBack fd rest

                _ =
                    Host.note fd
                        (if head.continues && come == 0 then
                            unasked - left

                         else
                            left
                        )
            in
            withBody request (bodyFrom fd (left < 0))
                (\r ->
                    handler r
                        |> Task.andThen
                            (\response ->
                                let
                                    rests =
                                        Host.noted fd
                                in
                                case response.body of
                                    Known _ ->
                                        let
                                            -- What is not worth waiting for, or will not come.
                                            stays =
                                                head.keep && rests >= lineNext && rests <= skipped
                                        in
                                        respondTo fd { head | keep = stays } response
                                            |> Task.andThen (\sent -> skipBody fd (left < 0) (sent && stays))

                                    _ ->
                                        -- The response may be made from the body.
                                        (if rests < broken then
                                            continue fd |> Task.onError (\_ -> Task.succeed ())

                                         else
                                            Task.succeed ()
                                        )
                                            |> Task.andThen (\_ -> respondTo fd head response)
                                            |> Task.andThen (\sent -> skipBody fd (left < 0) (sent && head.keep))
                            )
                )
                |> Task.andThen
                    (\again ->
                        if again then
                            requests handler fd Bytes.empty

                        else
                            leave fd 16
                    )
    in
    case head.body of
        Length length ->
            if length <= come then
                whole length

            else
                Task.defer (\_ -> coming length)

        Chunked ->
            Task.defer (\_ -> coming sizeNext)


giveBack : Int -> Bytes -> Int
giveBack fd (Host.Bytes rest) =
    Host.putBack fd rest


{-| What the number kept with a descriptor says of the request's body, if it is not the bytes left of it, or of its
chunk: a chunk's size comes next, or the end of a line and then that, or what came is not a body.
-}
sizeNext : Int
sizeNext =
    -1


lineNext : Int
lineNext =
    -2


broken : Int
broken =
    -3


{-| All of the body has come with the head and nobody has taken it.
-}
buffered : Int
buffered =
    -5


bufferedStep : Int -> Bytes -> Task x (Step x Bytes)
bufferedStep fd body =
    if Host.noted fd == buffered then
        let
            _ =
                Host.note fd 0
        in
        Task.succeed (Host.known [ body ])

    else
        Task.succeed End


{-| The client waits to be asked for the body. What is said then is this less the number.
-}
unasked : Int
unasked =
    -5


{-| Chunks end with one of no size; a body with a length, once that has come.
-}
bodyFrom : Int -> Bool -> Task Stream.Error (Step Stream.Error Bytes)
bodyFrom fd chunked =
    Task.defer
        (\_ ->
            if Host.noted fd < broken then
                continue fd |> Task.andThen (\_ -> bodyStart fd chunked)

            else
                bodyStart fd chunked
        )


continue : Int -> Task Stream.Error ()
continue fd =
    let
        _ =
            Host.note fd (unasked - Host.noted fd)
    in
    send fd "HTTP/1.1 100 Continue\u{000D}\n\u{000D}\n"
        |> Task.mapError (\_ -> Stream.Closed)


{-| The rest of a body with a length can be read into one string.
-}
bodyStart : Int -> Bool -> Task Stream.Error (Step Stream.Error Bytes)
bodyStart fd chunked =
    if chunked then
        bodyStep fd True

    else
        Task.succeed
            (Bulk
                { from = -1
                , most = max 0 (Host.noted fd)
                , failure = \_ -> Just Stream.Closed
                , pieces = bodyStep fd False
                , whole = Just (restOf fd Bytes.empty)
                }
            )


restOf : Int -> Bytes -> Task Stream.Error (List Bytes)
restOf fd before =
    Task.defer
        (\_ ->
            let
                left =
                    Host.noted fd

                goOn come =
                    let
                        _ =
                            Host.note fd (left - (Bytes.width come - Bytes.width before))
                    in
                    restOf fd come
            in
            if left <= 0 then
                Task.succeed [ before ]

            else if Bytes.width before == 0 then
                -- What came with the head, or some more.
                receive fd (min left 65536) |> Task.andThen goOn

            else
                receiveInto fd before (min left 16777216) |> Task.andThen goOn
        )


{-| `before` and some bytes after it.
-}
receiveInto : Int -> Bytes -> Int -> Task Stream.Error Bytes
receiveInto fd (Host.Bytes before) most =
    Host.Task (\ok err -> Host.receiveInto fd before most 60000 (received ok err))


received : (Bytes -> Int) -> (Stream.Error -> Int) -> Int -> String -> Int
received ok err count come =
    if count > 0 then
        ok (Host.Bytes come)

    else if count == -110 then
        err Stream.TimedOut

    else
        err Stream.Closed


bodyStep : Int -> Bool -> Task Stream.Error (Step Stream.Error Bytes)
bodyStep fd chunked =
    Task.defer
        (\_ ->
            let
                left =
                    Host.noted fd

                -- A cancelled read can lose part of a chunk line. Only reuse the connection
                -- once a complete step has recorded where to resume.
                _ =
                    if left /= 0 then Host.note fd broken else 0
            in
            if left == 0 then
                Task.succeed End

            else if left > 0 then
                receive fd (min left 262144)
                    |> Task.andThen
                        (\piece_ ->
                            let
                                after =
                                    left - Bytes.width piece_

                                _ =
                                    Host.note fd
                                        (if after == 0 && chunked then
                                            lineNext

                                         else
                                            after
                                        )
                            in
                            Task.succeed (More [ piece_ ] (bodyStep fd chunked))
                        )

            else if left == lineNext then
                lineOf fd Bytes.empty
                    |> Task.andThen
                        (\line ->
                            if line == "" then
                                chunkFrom fd

                            else
                                refuse fd
                        )

            else if left == sizeNext then
                chunkFrom fd

            else
                Task.fail notABody
        )


chunkFrom : Int -> Task Stream.Error (Step Stream.Error Bytes)
chunkFrom fd =
    lineOf fd Bytes.empty
        |> Task.andThen
            (\line ->
                case chunkSize line of
                    Nothing ->
                        refuse fd

                    Just 0 ->
                        trailers fd 0

                    Just length ->
                        let
                            _ =
                                Host.note fd length
                        in
                        bodyStep fd True
            )


trailers : Int -> Int -> Task Stream.Error (Step Stream.Error Bytes)
trailers fd count =
    lineOf fd Bytes.empty
        |> Task.andThen
            (\line ->
                if line == "" then
                    let
                        _ =
                            Host.note fd 0
                    in
                    Task.succeed End

                else if count > 100 then
                    refuse fd

                else
                    trailers fd (count + 1)
            )


refuse : Int -> Task Stream.Error a
refuse fd =
    let
        _ =
            Host.note fd broken
    in
    Task.fail notABody


notABody : Stream.Error
notABody =
    Stream.Failed "the body is not as HTTP has it"


{-| Some bytes of a body, for which a client has a minute.
-}
receive : Int -> Int -> Task Stream.Error Bytes
receive fd most =
    Host.Task (\ok err -> Host.receive fd most 60000 (received ok err))


{-| A short line. What comes after it is given back.
-}
lineOf : Int -> Bytes -> Task Stream.Error String
lineOf fd before =
    receive fd 65536
        |> Task.andThen
            (\come ->
                let
                    all =
                        Bytes.append before come
                in
                case Bytes.indexOf endOfLine 0 all of
                    Just end ->
                        let
                            _ =
                                giveBack fd (Bytes.slice (end + 2) (Bytes.width all) all)
                        in
                        Task.succeed (Bytes.toStringLossy (Bytes.slice 0 end all))

                    Nothing ->
                        if Bytes.width all > 4096 then
                            refuse fd

                        else
                            lineOf fd all
            )


{-| Whether the next request can come, after what the handler left of a body, if that is little.
-}
skipBody : Int -> Bool -> Bool -> Task Never Bool
skipBody fd chunked keep =
    if not keep then
        Task.succeed False

    else if Host.noted fd == 0 then
        Task.succeed True

    else
        Plain (bodyStep fd chunked)
            |> Stream.limit skipped Stream.Closed
            |> Stream.fold (\_ _ -> True) True
            |> Task.onError (\_ -> Task.succeed False)


skipped : Int
skipped =
    262144


{-| Before a connection is closed that still sends: closed at once, the client might not get the answer.
-}
leave : Int -> Int -> Task Never ()
leave fd times =
    let
        _ =
            if times == 16 then
                Host.finish fd

            else
                0
    in
    if times == 0 then
        Task.succeed ()

    else
        Host.Task
            (\ok _ ->
                Host.receive fd
                    65536
                    1000
                    (\count _ ->
                        if count <= 0 then
                            ok ()

                        else
                            let
                                (Host.Task run) =
                                    leave fd (times - 1)
                            in
                            run ok never
                    )
            )


respondTo : Int -> Head -> Response -> Task Never Bool
respondTo fd head response =
    respond fd (head.keep && not (Host.stopping 0)) (head.request.method == "HEAD") head.recent response


{-| More bytes after `buffer`.
-}
more : Int -> Bytes -> Task Problem Bytes
more fd buffer =
    receive fd 65536
        |> Task.map (Bytes.append buffer)
        |> Task.mapError (\_ -> Gone)


{-| The head at the start of `buffer`, whose end is not before `searched`, and what follows it.
-}
readHead : Int -> Bytes -> Int -> Task Problem ( Head, Bytes )
readHead fd buffer searched =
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
                    idle (more fd buffer)

                 else
                    more fd buffer
                )
                    |> Task.andThen (\longer -> readHead fd longer (max 0 (Bytes.width buffer - 3)))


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
            { method = method, path = path, query = query, headers = headers, body = Known [] }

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
                Ok { request = request, body = Length 0, keep = keep, continues = False, recent = recent }

            ( Nothing, [ ( _, digits ) ] ) ->
                if digits == "" || not (String.all Char.isDigit digits) then
                    Err 400

                else
                    case String.toInt digits of
                        Just length ->
                            Ok { request = request, body = Length length, keep = keep, continues = continues, recent = recent }

                        Nothing ->
                            Err 413

            ( Just coding, [] ) ->
                if String.toLower coding == "chunked" && recent then
                    Ok { request = request, body = Chunked, keep = keep, continues = continues, recent = recent }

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


{-| Sends a response, to `HEAD` without its body, and says whether all went out.
-}
respond : Int -> Bool -> Bool -> Bool -> Response -> Task Never Bool
respond fd keep bare recent response =
    let
        bodiless =
            response.status == 204 || response.status == 304 || response.status < 200

        ending =
            if keep then
                "\u{000D}\n"

            else
                "Connection: close\u{000D}\n\u{000D}\n"

        begin =
            List.foldl
                (\( name, value ) before ->
                    let
                        cleaned =
                            clean name
                    in
                    if isFraming cleaned then
                        before

                    else
                        before ++ cleaned ++ ": " ++ clean value ++ "\u{000D}\n"
                )
                ("HTTP/1.1 " ++ String.fromInt response.status ++ " " ++ reason response.status ++ "\u{000D}\n")
                response.headers

        given =
            named "content-length" response.headers
                |> Maybe.andThen (\digits -> if String.all Char.isDigit digits then String.toInt digits else Nothing)

        sized n =
            "Content-Length: " ++ String.fromInt n ++ "\u{000D}\n"

        bareHead =
            begin
                ++
                    (if bodiless then
                        ""

                     else
                        Maybe.withDefault "" (Maybe.map sized given)
                    )
                ++ ending
    in
    case response.body of
        Known pieces ->
            let
                content =
                    case pieces of
                        [ one ] ->
                            one

                        _ ->
                            Bytes.concat pieces

                head =
                    begin
                        ++
                            (if bodiless then
                                ""

                             else
                                sized
                                    (if bare then
                                        Maybe.withDefault (Bytes.width content) given

                                     else
                                        Bytes.width content
                                    )
                            )
                        ++ ending
            in
            (if bare || bodiless then
                send fd head

             else if Bytes.width content >= 65536 then
                sendPair fd head content

             else
                sendBytes fd (Bytes.append (Bytes.fromString head) content)
            )
                |> sentAll

        _ ->
            if bare || bodiless then
                send fd bareHead |> sentAll

            else
                case given of
                    Just length ->
                        send fd (begin ++ sized length ++ ending)
                            |> Task.andThen (\_ -> whileThere fd (Host.running (told response.body) (sendExactly fd length)))
                            |> sentAll

                    Nothing ->
                        if recent then
                            send fd (begin ++ "Transfer-Encoding: chunked\u{000D}\n" ++ ending)
                                |> Task.andThen (\_ -> whileThere fd (Host.running (told response.body) (sendChunks fd "")))
                                |> sentAll

                        else
                            -- An older client knows the end by the connection's.
                            send fd (begin ++ "Connection: close\u{000D}\n\u{000D}\n")
                                |> Task.andThen (\_ -> whileThere fd (Stream.forEach (sendBytes fd) (told response.body)))
                                |> sentAll
                                |> Task.map (\_ -> False)


{-| A failure is told on standard error: the client can only see that something is missing.
-}
told : Stream String Bytes -> Stream () Bytes
told body =
    Stream.mapError
        (\why ->
            let
                _ =
                    Host.printLine 2 ("Http: a response stopped: " ++ why)
            in
            ()
        )
        body


{-| Whether a header says where the message ends, which is for the server to say.
-}
isFraming : String -> Bool
isFraming name =
    let
        length =
            size name
    in
    (length == 14 || length == 17 || length == 10)
        && List.member (String.toLower name) [ "content-length", "transfer-encoding", "connection" ]


sentAll : Task () () -> Task Never Bool
sentAll sending =
    sending
        |> Task.map (\_ -> True)
        |> Task.onError (\_ -> Task.succeed False)


{-| As many bytes as the header says, neither more nor fewer.
-}
sendExactly : Int -> Int -> Task () (Step () Bytes) -> Task () ()
sendExactly fd left from =
    if left <= 0 then
        Task.succeed ()

    else
        from
            |> Task.andThen
                (\step ->
                    case step of
                        End ->
                            Task.fail ()

                        More pieces next ->
                            let
                                some =
                                    Bytes.slice 0 left (Bytes.concat pieces)
                            in
                            sendBytes fd some
                                |> Task.andThen (\_ -> sendExactly fd (left - Bytes.width some) next)

                        Bulk bulk ->
                            Host.Task
                                (\ok err ->
                                    Host.transfer bulk.from
                                        fd
                                        left
                                        (\n _ ->
                                            if n == -38 then
                                                let
                                                    (Host.Task run) =
                                                        sendExactly fd left bulk.pieces
                                                in
                                                run ok err

                                            else if n == left then
                                                ok ()

                                            else
                                                err ()
                                        )
                                )
                )


{-| `before` ends the last chunk.
-}
sendChunks : Int -> String -> Task () (Step () Bytes) -> Task () ()
sendChunks fd before from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        send fd (before ++ "0\u{000D}\n\u{000D}\n")

                    More pieces next ->
                        let
                            content =
                                case pieces of
                                    [ one ] ->
                                        one

                                    _ ->
                                        Bytes.concat pieces
                        in
                        if Bytes.width content == 0 then
                            sendChunks fd before next

                        else
                            sendPair fd (before ++ hex (Bytes.width content) "" ++ "\u{000D}\n") content
                                |> Task.andThen (\_ -> send fd "\u{000D}\n")
                                |> Task.andThen (\_ -> sendChunks fd "" next)

                    Bulk { pieces } ->
                        sendChunks fd before pieces
            )


hex : Int -> String -> String
hex n after =
    if n < 16 then
        hexOf n ++ after

    else
        hex (n // 16) (hexOf (modBy 16 n) ++ after)


hexOf : Int -> String
hexOf n =
    piece n (n + 1) "0123456789abcdef"


{-| Runs what sends for long, and cancels it if the client goes away meanwhile. That is seen without reading, as there may
be more of the request's body, or the next request.
-}
whileThere : Int -> Task () () -> Task () ()
whileThere fd sending =
    Task.race sending [ Host.Task (\_ err -> Host.hangup fd (\_ _ -> err ())) ]


send : Int -> String -> Task () ()
send fd content =
    Host.ask (Host.send fd content) (\_ -> ()) (\_ _ -> ())


sendBytes : Int -> Bytes -> Task () ()
sendBytes fd (Host.Bytes content) =
    send fd content


sendPair : Int -> String -> Bytes -> Task () ()
sendPair fd head (Host.Bytes body) =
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
