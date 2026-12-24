module Main exposing (main)

import Env
import Http
import Sqlite exposing (Database)
import Sqlite.Decode as D
import Sqlite.Encode as E
import Task exposing (Task)


run : String -> Int -> Database -> Task Sqlite.Error Int
run op key db =
    let
        params = [ ( "k", E.int key ) ]
        bump = Sqlite.execute "update lanes set n=n+1 where k=:k" params
        read sql = Sqlite.first D.int sql params db |> Task.map (Maybe.withDefault -1)
        conflict = Sqlite.execute "insert into lanes values (:k,0)" params
        expectError expected task =
            Task.attempt task
                |> Task.andThen (\r ->
                    case r of
                        Err (Sqlite.Conflict _) -> Task.succeed expected
                        Err other -> Task.fail other
                        Ok _ -> Task.fail (Sqlite.Failed "missing conflict")
                   )
    in
    case op of
        "get" -> read "select n from lanes where k=:k"
        "add" -> bump db
        "handoff" -> read "with a as (select :k as k) update lanes set n=n+1 where k in a returning n"
        "fail" -> expectError 0 (conflict db)
        "tx" -> Sqlite.transaction identity (\t -> bump t |> Task.andThen (\_ -> bump t)) db
        "undo" -> expectError 0 (Sqlite.transaction identity (\t -> bump t |> Task.andThen (\_ -> conflict t)) db)
        "nest" ->
            Sqlite.transaction identity
                (\t ->
                    bump t
                        |> Task.andThen (\_ -> run "undo" key t)
                        |> Task.andThen (\_ -> run "get" key t)
                ) db
        "cancel" ->
            Task.timeout 2 (Sqlite.transaction identity (\t -> bump t |> Task.andThen (\_ -> Task.sleep 1000)) db)
                |> Task.map (\r -> if r == Nothing then 0 else -1)
        "scan" ->
            Task.timeout 1 (Sqlite.first D.int "with recursive n(x) as (values(1) union all select x+1 from n) select max(x) from n" [] db)
                |> Task.map (\r -> if r == Nothing then 0 else -1)
        _ -> Task.fail (Sqlite.Failed "bad op")


handle db request =
    case Http.segments request of
        [ op, lane ] ->
            run op (Maybe.withDefault -1 (String.toInt lane)) db
                |> Task.map (String.fromInt >> Http.text)
                |> Task.onError (\e -> Task.succeed (Http.text (Sqlite.errorToString e)))
        _ -> Task.succeed (Http.status 404)


main : Task String ()
main =
    Sqlite.withDatabase "model.db" Sqlite.errorToString <|
        \db ->
            Sqlite.migrate [ "create table lanes(k integer primary key,n integer not null); with recursive l(k) as (values(0) union all select k+1 from l where k<31) insert into lanes select k,0 from l" ] db
                |> Task.mapError Sqlite.errorToString
                |> Task.andThen (\_ ->
                    Http.serve { host = "127.0.0.1", port_ = Maybe.withDefault 0 (Maybe.andThen String.toInt (List.head Env.arguments)), limit = 64 } (handle db))
