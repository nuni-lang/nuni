module Main exposing (Service, main, respond, start)

{-| A service that keeps links and counts who follows them: `links PORT DATABASE`.
-}

import Bytes
import Cell exposing (Cell)
import Console
import Dict exposing (Dict)
import Env
import Http exposing (Request, Response)
import Json.Decode as Decode exposing (Decoder)
import Json.Encode as Encode
import Sqlite exposing (Database)
import Store exposing (Link, NewLink, User)
import Task exposing (Task)
import Token


type alias Service =
    { database : Database
    , sessions : Cell (Dict String User)
    }


main : Task String ()
main =
    case Env.arguments of
        [ port_, path ] ->
            case String.toInt port_ of
                Just number ->
                    Store.open path (serve number)

                Nothing ->
                    Task.fail usage

        _ ->
            Task.fail usage


usage : String
usage =
    "usage: links PORT DATABASE"


serve : Int -> Database -> Task String ()
serve port_ database =
    start database
        |> Task.andThen (\service -> Http.serve { host = "127.0.0.1", port_ = port_, limit = 10000 } (respond service))


{-| The service on a database, with nobody signed in.
-}
start : Database -> Task x Service
start database =
    Cell.new Dict.empty
        |> Task.map (\sessions -> { database = database, sessions = sessions })



-- REQUESTS


respond : Service -> Request -> Task Never Response
respond service request =
    route service request
        |> Task.onError
            (\problem ->
                case problem of
                    Answer response ->
                        Task.succeed response

                    Broken error ->
                        Console.printError (request.method ++ " " ++ request.path ++ ": " ++ Sqlite.errorToString error)
                            |> Task.map (\_ -> failure 500 "something went wrong")
            )


{-| Why there is no result: what the client gets instead, or what went wrong here.
-}
type Problem
    = Answer Response
    | Broken Sqlite.Error


route : Service -> Request -> Task Problem Response
route service request =
    case ( Http.segments request, request.method ) of
        ( [ "sessions" ], "POST" ) ->
            signIn service request

        ( [ "links" ], "GET" ) ->
            signedIn service request
                |> Task.andThen (\user -> ask service (Store.list user))
                |> Task.map (\links -> answer 200 [ ( "links", Encode.list encodeLink links ) ])

        ( [ "links" ], "POST" ) ->
            signedIn service request
                |> Task.andThen
                    (\user ->
                        body newLink request
                            |> Task.andThen (\new -> ask service (Store.create user new))
                    )
                |> Task.map (\link -> json 201 (encodeLink link))

        ( [ "links", code ], "DELETE" ) ->
            signedIn service request
                |> Task.andThen (\user -> ask service (Store.remove user code))
                |> Task.map
                    (\was ->
                        if was then
                            { status = 204, headers = [], body = Bytes.empty }

                        else
                            failure 404 "no such link"
                    )

        ( [ code ], "GET" ) ->
            if code == "sessions" then
                notAllowed

            else
                ask service (Store.visit code)
                    |> Task.map
                        (\found ->
                            case found of
                                Just url ->
                                    { status = 302, headers = [ ( "Location", url ) ], body = Bytes.empty }

                                Nothing ->
                                    failure 404 "no such link"
                        )

        ( [ _ ], _ ) ->
            notAllowed

        ( [ "links", _ ], _ ) ->
            notAllowed

        _ ->
            Task.succeed (failure 404 "there is nothing here")


notAllowed : Task Problem Response
notAllowed =
    Task.succeed (failure 405 "not with this method")


signIn : Service -> Request -> Task Problem Response
signIn service request =
    body (Decode.field "name" name) request
        |> Task.andThen (\who -> ask service (Store.user who))
        |> Task.andThen
            (\user ->
                Token.new 16
                    |> Task.andThen
                        (\token ->
                            Cell.update (\sessions -> ( Dict.insert token user sessions, () )) service.sessions
                                |> Task.map (\_ -> answer 201 [ ( "token", Encode.string token ) ])
                        )
            )


signedIn : Service -> Request -> Task Problem User
signedIn service request =
    Cell.read service.sessions
        |> Task.andThen
            (\sessions ->
                case Maybe.andThen (\token -> Dict.get token sessions) (bearer request) of
                    Just user ->
                        Task.succeed user

                    Nothing ->
                        Task.fail (Answer (failure 401 "sign in first"))
            )


bearer : Request -> Maybe String
bearer request =
    case Maybe.map (String.split " ") (Http.header "authorization" request) of
        Just [ "Bearer", token ] ->
            Just token

        _ ->
            Nothing


ask : Service -> (Database -> Task Sqlite.Error a) -> Task Problem a
ask service query =
    Task.mapError Broken (query service.database)


body : Decoder a -> Request -> Task Problem a
body decoder request =
    case Decode.decodeBytes decoder request.body of
        Ok a ->
            Task.succeed a

        Err error ->
            Task.fail (Answer (failure 400 (Decode.errorToString error)))



-- JSON


name : Decoder String
name =
    Decode.string
        |> Decode.andThen
            (\text ->
                if text == "" || Bytes.width (Bytes.fromString text) > 100 then
                    Decode.fail "expected 1 to 100 bytes"

                else
                    Decode.succeed text
            )


newLink : Decoder NewLink
newLink =
    Decode.succeed NewLink
        |> Decode.required "url" url_
        |> Decode.optional "note" (Decode.map Just Decode.string) Nothing


url_ : Decoder String
url_ =
    Decode.string
        |> Decode.andThen
            (\text ->
                if not (String.startsWith "http://" text || String.startsWith "https://" text) then
                    Decode.fail "expected http:// or https://"

                else if String.any (\c -> Char.toCode c < 32 || Char.toCode c == 127) text then
                    Decode.fail "a control character in the address"

                else
                    Decode.succeed text
            )


encodeLink : Link -> Encode.Value
encodeLink link =
    Encode.object
        [ ( "code", Encode.string link.code )
        , ( "url", Encode.string link.url )
        , ( "note", Encode.maybe Encode.string link.note )
        , ( "visits", Encode.int link.visits )
        ]


answer : Int -> List ( String, Encode.Value ) -> Response
answer status fields =
    json status (Encode.object fields)


failure : Int -> String -> Response
failure status reason =
    answer status [ ( "error", Encode.string reason ) ]


json : Int -> Encode.Value -> Response
json status value =
    Http.withStatus status (Http.json (Encode.encode 0 value))
