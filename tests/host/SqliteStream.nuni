module Main exposing (main)

import Console
import Sqlite exposing (Database, Error)
import Sqlite.Decode as Decode
import Sqlite.Encode as Encode
import Stream exposing (Stream)
import Task exposing (Task)


rows : Database -> Stream Error Int
rows =
    Sqlite.stream Decode.int "select n from numbers where :tag = 'yes' order by n" [ ( "tag", Encode.string "yes" ) ]


ordered : Int -> Int -> Int
ordered n before =
    if n == before + 1 then n else -1


show : Task Error a -> Task Error ()
show task =
    Task.attempt task |> Task.andThen (Debug.toString >> Console.print)


-- Keep all readers between pulls while another task runs.
holding : Int -> Database -> Task Error a -> Task Error a
holding n db task =
    if n == 0 then
        task

    else
        rows db
            |> Stream.mapTask 1 (\_ -> holding (n - 1) db task)
            |> Stream.first
            |> Task.andThen
                (\found ->
                    case found of
                        Just a ->
                            Task.succeed a

                        Nothing ->
                            Task.fail (Sqlite.Failed "no rows")
                )


check : Database -> Task Error ()
check db =
    let
        first sql =
            Sqlite.stream Decode.int sql [] db |> Stream.first

        change ( a, b ) before =
            (if a == 1 then
                Sqlite.execute "delete from numbers where n > 50000" [] db

             else
                Task.succeed 0
            )
                |> Task.map (\_ -> if a == b then ordered a before else -1)

        all =
            rows db |> Stream.fold ordered 0
    in
    Task.sequence
        [ show (Sqlite.migrate [ "create table numbers(n integer primary key); with recursive t(i) as (values(1) union all select i+1 from t where i<100000) insert into numbers select i from t" ] db)
        , show all
        , show (Task.timeout 1000 (first "with recursive t(i) as (values(1) union all select i+1 from t) select i from t"))
        , show (Sqlite.stream Decode.int "select n from numbers order by n limit 512" [] db |> Stream.fold ordered 0)
        , show (rows db |> Stream.take 3 |> Stream.toList)
        , show (Sqlite.stream Decode.int "select case n when 1234 then 'bad' else n end from numbers" [] db |> Stream.fold (+) 0)
        , show (first "select absent from numbers")
        , show (first "delete from numbers returning n")
        , show (first "select :missing")
        , show (first "select 1 where 0")
        , show (Sqlite.transaction identity (rows >> Stream.first) db)
        , show (Task.timeout 20 (first "with recursive t(i) as (values(1) union all select i+1 from t) select max(i) from t"))
        , show (Task.timeout 20 (holding 1 db (Task.sleep 10000)))
        , show
            (holding 16 db
                (Task.attempt (Stream.first (rows db))
                    |> Task.andThen (\limit -> Sqlite.execute "create table extra(x)" [] db |> Task.map (\_ -> limit))
                    |> Task.andThen (\limit -> Sqlite.query Decode.int "select count(*) from numbers" [] db |> Task.map (Tuple.pair limit))
                )
            )
        , show (Stream.zip (rows db) (rows db) |> Stream.foldTask change 0)
        , show all
        , show (Stream.first (rows db))
        ]
        |> Task.map (\_ -> ())


main : Task String ()
main =
    Sqlite.withDatabase "files/stream.db" identity check
        |> Task.andThen (\_ -> Sqlite.withMemory identity (rows >> Stream.first >> show))
        |> Task.mapError Sqlite.errorToString
