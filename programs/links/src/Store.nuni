module Store exposing (Link, NewLink, User, create, inMemory, list, open, remove, user, visit)

{-| What the service keeps in its database.
-}

import Sqlite exposing (Database)
import Sqlite.Decode as Decode exposing (Decoder)
import Sqlite.Encode as Encode
import Task exposing (Task)
import Token
import Url exposing (Url)


type alias User =
    Int


type alias Link =
    { code : String, url : String, note : Maybe String, visits : Int }


type alias NewLink =
    { url : Url, note : Maybe String }


open : String -> (Database -> Task String a) -> Task String a
open path use =
    Sqlite.withDatabase path Sqlite.errorToString (prepared use)


{-| A new one that is gone at the end, for tests.
-}
inMemory : (Database -> Task String a) -> Task String a
inMemory use =
    Sqlite.withMemory Sqlite.errorToString (prepared use)


prepared : (Database -> Task String a) -> Database -> Task String a
prepared use database =
    Sqlite.migrate migrations database
        |> Task.mapError Sqlite.errorToString
        |> Task.andThen (\_ -> use database)


migrations : List String
migrations =
    [ """
      create table if not exists users (
          id integer primary key,
          name text not null unique
      );
      create table if not exists links (
          id integer primary key,
          user integer not null references users(id),
          code text not null unique,
          url text not null,
          note text,
          visits integer not null default 0
      );
      create index if not exists links_user on links(user);
      """
    ]


link : Decoder Link
link =
    Decode.succeed Link
        |> Decode.required "code" Decode.string
        |> Decode.required "url" Decode.string
        |> Decode.required "note" (Decode.nullable Decode.string)
        |> Decode.required "visits" Decode.int


{-| The user of a name, who is made if there is none.
-}
user : String -> Database -> Task Sqlite.Error User
user name database =
    Sqlite.first Decode.int
        "insert into users (name) values (:name) on conflict (name) do update set name = name returning id"
        [ ( "name", Encode.string name ) ]
        database
        |> Task.map (Maybe.withDefault 0)


{-| The user's newest links.
-}
list : User -> Database -> Task Sqlite.Error (List Link)
list owner =
    Sqlite.query link
        "select code, url, note, visits from links where user = :user order by id desc limit 100"
        [ ( "user", Encode.int owner ) ]


create : User -> NewLink -> Database -> Task Sqlite.Error Link
create owner new database =
    let
        url =
            Url.toString new.url

        insert code =
            Sqlite.execute
                "insert into links (user, code, url, note) values (:user, :code, :url, :note)"
                [ ( "user", Encode.int owner )
                , ( "code", Encode.string code )
                , ( "url", Encode.string url )
                , ( "note", Encode.maybe Encode.string new.note )
                ]
                database
                |> Task.map (\_ -> { code = code, url = url, note = new.note, visits = 0 })

        try left =
            Token.new 4
                |> Task.andThen insert
                |> Task.onError
                    (\error ->
                        case error of
                            Sqlite.Conflict _ ->
                                -- The code is taken.
                                if left > 0 then
                                    try (left - 1)

                                else
                                    Task.fail error

                            _ ->
                                Task.fail error
                    )
    in
    try 10


{-| Whether the user had such a link.
-}
remove : User -> String -> Database -> Task Sqlite.Error Bool
remove owner code database =
    Sqlite.execute "delete from links where user = :user and code = :code"
        [ ( "user", Encode.int owner ), ( "code", Encode.string code ) ]
        database
        |> Task.map (\count -> count > 0)


{-| Count a visit: where it goes.
-}
visit : String -> Database -> Task Sqlite.Error (Maybe String)
visit code =
    Sqlite.first Decode.string
        "update links set visits = visits + 1 where code = :code returning url"
        [ ( "code", Encode.string code ) ]
