module MainTest exposing (links, sessions)

import Bytes
import Expect exposing (Expectation)
import Http exposing (Response)
import Json.Decode as Decode exposing (Decoder)
import Main exposing (Service)
import Store
import Stream
import Task exposing (Task)
import Test exposing (Test, describe, task)


sessions : Test
sessions =
    describe "sessions"
        [ onService "a name gives a token"
            (\service -> ask service "POST" "/sessions" "" "{\"name\":\"Ada\"}" |> Task.map (status 201))
        , onService "an empty name is refused"
            (\service -> ask service "POST" "/sessions" "" "{\"name\":\"\"}" |> Task.map (status 400))
        , onService "links are for those signed in"
            (\service -> ask service "GET" "/links" "nobody" "" |> Task.map (status 401))
        ]


links : Test
links =
    describe "links"
        [ onService "a link leads to its address and counts who follows it"
            (\service ->
                signIn service "Ada"
                    |> Task.andThen
                        (\token ->
                            create service token "https://elm-lang.org"
                                |> Task.andThen (\code -> ask service "GET" ("/" ++ code) "" "")
                                |> Task.andThen
                                    (\followed ->
                                        ask service "GET" "/links" token ""
                                            |> Task.andThen visits
                                            |> Task.map
                                                (Expect.all
                                                    [ \_ -> Http.header "Location" followed |> Expect.equal (Just "https://elm-lang.org")
                                                    , Expect.equal [ 1 ]
                                                    ]
                                                )
                                    )
                        )
            )
        , onService "nobody sees or removes another's"
            (\service ->
                Task.map2 Tuple.pair (signIn service "Ada") (signIn service "Grace")
                    |> Task.andThen
                        (\( ada, grace ) ->
                            create service ada "https://elm-lang.org"
                                |> Task.andThen (\code -> ask service "DELETE" ("/links/" ++ code) grace "")
                                |> Task.andThen
                                    (\removed ->
                                        ask service "GET" "/links" grace ""
                                            |> Task.andThen visits
                                            |> Task.map
                                                (Expect.all
                                                    [ \_ -> removed |> status 404
                                                    , Expect.equal []
                                                    ]
                                                )
                                    )
                        )
            )
        , onService "an address has to be of the web"
            (\service ->
                signIn service "Ada"
                    |> Task.andThen (\token -> ask service "POST" "/links" token "{\"url\":\"javascript:alert(1)\"}")
                    |> Task.map (status 400)
            )
        ]


{-| A test on a service of its own, its database in memory.
-}
onService : String -> (Service -> Task String Expectation) -> Test
onService name body =
    task name (Store.inMemory (\database -> Main.start database |> Task.andThen body))


ask : Service -> String -> String -> String -> String -> Task x Response
ask service method path token body =
    Main.respond service
        { method = method
        , path = path
        , query = ""
        , headers = [ ( "authorization", "Bearer " ++ token ) ]
        , body = Stream.fromList [ Bytes.fromString body ]
        }
        |> Task.mapError never


signIn : Service -> String -> Task String String
signIn service name =
    ask service "POST" "/sessions" "" ("{\"name\":\"" ++ name ++ "\"}")
        |> Task.andThen (field "token" Decode.string)


create : Service -> String -> String -> Task String String
create service token url =
    ask service "POST" "/links" token ("{\"url\":\"" ++ url ++ "\"}")
        |> Task.andThen (field "code" Decode.string)


field : String -> Decoder a -> Response -> Task String a
field name decoder response =
    Stream.collect response.body
        |> Task.andThen
            (\body ->
                case Decode.decodeBytes (Decode.field name decoder) body of
                    Ok value ->
                        Task.succeed value

                    Err error ->
                        Task.fail (Decode.errorToString error)
            )


status : Int -> Response -> Expectation
status expected response =
    response.status |> Expect.equal expected


visits : Response -> Task String (List Int)
visits response =
    field "links" (Decode.list (Decode.field "visits" Decode.int)) response
