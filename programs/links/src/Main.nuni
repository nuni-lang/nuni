module Main exposing (Service, main, respond, start)

{-| A service that keeps links and counts who follows them: `links PORT DATABASE`.
-}

import Bytes
import Cell exposing (Cell)
import Codec
import Console
import Dict exposing (Dict)
import Env
import Http exposing (Request, Response)
import Json
import Sqlite exposing (Database)
import Store exposing (Link, NewLink, User)
import Stream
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
                |> Task.map (\links -> answer 200 { links = links })

        ( [ "links" ], "POST" ) ->
            signedIn service request
                |> Task.andThen
                    (\user ->
                        body request
                            |> Task.andThen (\new -> ask service (Store.create user new))
                    )
                |> Task.map (\link -> answer 201 link)

        ( [ "links", code ], "DELETE" ) ->
            signedIn service request
                |> Task.andThen (\user -> ask service (Store.remove user code))
                |> Task.map
                    (\was ->
                        if was then
                            { status = 204, headers = [], body = Stream.empty }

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
                                    { status = 302, headers = [ ( "Location", url ) ], body = Stream.empty }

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
    let
        find : { name : Name } -> Task Problem User
        find { name } =
            ask service (Store.user (nameToString name))
    in
    body request
        |> Task.andThen find
        |> Task.andThen
            (\user ->
                Token.new 16
                    |> Task.andThen
                        (\token ->
                            Cell.update (\sessions -> ( Dict.insert token user sessions, () )) service.sessions
                                |> Task.map (\_ -> answer 201 { token = token })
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


body : Decode a => Request -> Task Problem a
body request =
    Http.readBytes 65536 request
        |> Task.mapError Answer
        |> Task.andThen
            (\content ->
                case Json.decode content of
                    Ok a ->
                        Task.succeed a

                    Err error ->
                        Task.fail (Answer (failure 400 (Json.errorToString error)))
            )



-- JSON


{-| What somebody can be called.
-}
type Name
    = Name String


instance Decode Name where
    decode =
        Codec.check
            (\text ->
                if text == "" || Bytes.width (Bytes.fromString text) > 100 then
                    Err "expected 1 to 100 bytes"

                else
                    Ok (Name text)
            )


nameToString : Name -> String
nameToString (Name text) =
    text


answer : Encode a => Int -> a -> Response
answer status value =
    Http.withStatus status (Http.json (Json.encode value))


failure : Int -> String -> Response
failure status reason =
    answer status { error = reason }
