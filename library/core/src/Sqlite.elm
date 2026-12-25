module Sqlite exposing
    ( Database, withDatabase, withMemory
    , query, stream, first, execute
    , transaction, migrate
    , Error(..), errorToString
    )

{-| Databases of [SQLite](https://www.sqlite.org), which is part of the program.

    import Sqlite exposing (Database)
    import Sqlite.Decode as Decode
    import Sqlite.Encode as Encode

    main : Task String ()
    main =
        Sqlite.withDatabase "links.db" Sqlite.errorToString <|
            \database ->
                Sqlite.migrate
                    [ "create table links (id integer primary key, url text not null)" ]
                    database
                    |> Task.andThen (\_ -> add "https://elm-lang.org" database)
                    |> Task.mapError Sqlite.errorToString
                    |> Task.andThen (\id -> Console.print (String.fromInt id))

    add : String -> Database -> Task Sqlite.Error Int
    add url database =
        Sqlite.first Decode.int
            "insert into links (url) values (:url) returning id"
            [ ( "url", Encode.string url ) ]
            database
            |> Task.map (Maybe.withDefault 0)


# Databases

@docs Database, withDatabase, withMemory


# Statements

@docs query, stream, first, execute


# Several statements

@docs transaction, migrate


# Errors

@docs Error, errorToString

-}

import Basics exposing (..)
import Elm.Kernel.Host
import Host exposing (Sql(..), SqlDecoder(..), SqlMistake(..), Step(..), Stream(..))
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import String exposing (String)
import Task exposing (Task)


{-| An open database, or a transaction in one. All tasks may use it at once, on all cores: those that read do
so side by side, and those that write take turns.
-}
type Database
    = Database Int Int


{-| `Conflict` is a rule of the tables that refused a change: something that has to be unique, is there twice, or a
row that another refers to is not there. `Mismatch` is a row the decoder does not read. `Refused` is a mistake in
the statement or its values. `Failed` is all else, such as a full disk, or a file that is no database.
-}
type Error
    = Conflict String
    | Mismatch { column : String, reason : String }
    | Refused { sql : String, reason : String }
    | Failed String


{-| An error in words.
-}
errorToString : Error -> String
errorToString error =
    case error of
        Conflict reason ->
            reason

        Mismatch { column, reason } ->
            if column == "" then
                reason

            else
                "column " ++ column ++ ": " ++ reason

        Refused { sql, reason } ->
            reason ++ ", in: " ++ sql

        Failed reason ->
            reason


errorOf : String -> Int -> String -> Error
errorOf sql code reason =
    if code == -1 then
        Conflict reason

    else if code == -2 then
        Refused { sql = sql, reason = reason }

    else
        Failed reason


{-| Open the database in a file, which is made if there is none, and close it whatever happens. It keeps a log
beside it (`links.db-wal`), so that nobody who reads waits for one who writes, and foreign keys are checked.
-}
withDatabase : String -> (Error -> x) -> (Database -> Task x a) -> Task x a
withDatabase path failure use =
    if path == "" then
        Task.fail (failure (Failed "a database needs a path"))

    else
        with path failure use


{-| The same with a new database in memory, which is gone at the end: for tests.
-}
withMemory : (Error -> x) -> (Database -> Task x a) -> Task x a
withMemory =
    with ""


with : String -> (Error -> x) -> (Database -> Task x a) -> Task x a
with path failure use =
    Task.bracket
        (ask open (Database 0 0) path "" (\id _ -> Ok (Database id 0))
            |> Task.mapError
                (\error ->
                    case error of
                        Failed reason ->
                            failure (Failed ("cannot open " ++ path ++ ": " ++ reason))

                        _ ->
                            failure error
                )
        )
        (ending close)
        use


{-| All rows a statement gives.

    byUser : Int -> Database -> Task Sqlite.Error (List Link)
    byUser user =
        Sqlite.query link
            "select id, url, note from links where user = :user order by id"
            [ ( "user", Encode.int user ) ]

The values are never part of the text, so nothing in them can change what the statement does. Each `:name` in the
text needs one value, and each value its `:name`.

A statement on its own may run on any connection to the database, so functions that tell what the last one did, such
as `last_insert_rowid()`, only work in a `transaction`. Better let the statement itself tell, with `returning`.

-}
query : SqlDecoder a -> String -> List ( String, Sql ) -> Database -> Task Error (List a)
query (SqlDecoder run) sql values database =
    ask rowsOf database sql (pushAll values "") (\_ rows -> rowsFrom run rows (countOf rows 1) 1 (countOf rows 0) [])


rowsFrom : (String -> Int -> Int -> Result SqlMistake a) -> String -> Int -> Int -> Int -> List a -> Result Error (List a)
rowsFrom run rows columns row last done =
    if row > last then
        Ok done

    else
        case run rows (row * columns) -1 of
            Ok a ->
                rowsFrom run rows columns (row + 1) last (List.push a done)

            Err (SqlMistake column reason) ->
                Err (Mismatch { column = column, reason = reason })


{-| The rows of a query as a stream, for results too large for a list. Each run reads one snapshot, a few
hundred rows at a time. Writes can go on while it is open and do not show in it.

Only read statements on a file database work here. A database in memory, a transaction and opening a
seventeenth stream on the same database all give `Failed` without waiting for another stream to end.

-}
stream : SqlDecoder a -> String -> List ( String, Sql ) -> Database -> Stream Error a
stream (SqlDecoder run) sql values ((Database id _) as database) =
    Stream
        (\scope ->
            Host.acquire scope
                (ask startStream database sql (pushAll values "") (\number _ -> Ok (Database id number)))
                (ending endStream)
                |> Task.andThen (pull run sql)
        )


pull : (String -> Int -> Int -> Result SqlMistake a) -> String -> Database -> Task Error (Step Error a)
pull run sql cursor =
    askFor sql moreRows cursor "" ""
        (\done rows ->
            if countOf rows 0 == 0 then
                Ok End

            else
                rowsFrom run rows (countOf rows 1) 1 (countOf rows 0) []
                    |> Result.map (\list -> More list (if done == 1 then Task.succeed End else pull run sql cursor))
        )


{-| The first row, if there is any. This is also for a change that tells of itself:
`insert into links (url) values (:url) returning id`.
-}
first : SqlDecoder a -> String -> List ( String, Sql ) -> Database -> Task Error (Maybe a)
first (SqlDecoder run) sql values database =
    ask firstOf
        database
        sql
        (pushAll values "")
        (\_ rows ->
            if countOf rows 0 == 0 then
                Ok Nothing

            else
                case run rows (countOf rows 1) -1 of
                    Ok a ->
                        Ok (Just a)

                    Err (SqlMistake column reason) ->
                        Err (Mismatch { column = column, reason = reason })
        )


{-| Run a statement for what it does: how many rows it inserted, updated or deleted. Once the task succeeds, the
change is on the disk.
-}
execute : String -> List ( String, Sql ) -> Database -> Task Error Int
execute sql values database =
    ask changesOf database sql (pushAll values "") (\n _ -> Ok n)


{-| Several statements that all happen, or none. The function gets the database to use in it; if its task fails or
is cancelled, all is undone.

    move : Int -> Int -> Int -> Database -> Task Sqlite.Error ()
    move amount from to =
        Sqlite.transaction identity
            (\database ->
                add -amount from database
                    |> Task.andThen (\_ -> add amount to database)
            )

Others that write wait until it ends, so do not let it wait for something slow. Those that read see what was
before. A change through the outer `Database` in the function would wait for the end of the transaction it is in:
that fails after five seconds. A transaction in a transaction can be undone on its own.

-}
transaction : (Error -> x) -> (Database -> Task x a) -> Database -> Task x a
transaction failure use ((Database id _) as database) =
    Task.bracket
        (Task.mapError failure (ask begin database "" "" (\token _ -> Ok (Database id token))))
        (ending rollback)
        (\inner ->
            use inner
                |> Task.andThen (\a -> Task.mapError failure (ask commit inner "" "" (\_ _ -> Ok a)))
        )


{-| Bring the tables up to date. The list is all that was ever done to them, in order: a database that has had the
first three gets the rest, all or none.

    migrate
        [ "create table links (id integer primary key, url text not null)"
        , "alter table links add column note text; create index by_url on links(url)"
        ]

Only ever add to its end. How many a database has had is its `user_version`.

-}
migrate : List String -> Database -> Task Error ()
migrate steps =
    transaction identity
        (\database ->
            first (SqlDecoder (\rows start _ -> Ok (intAt rows start))) "pragma user_version" [] database
                |> Task.andThen
                    (\found ->
                        let
                            had =
                                Maybe.withDefault 0 found
                        in
                        if had > List.length steps then
                            Task.fail
                                (Failed
                                    ("the database has had "
                                        ++ String.fromInt had
                                        ++ " migrations, and this program knows "
                                        ++ String.fromInt (List.length steps)
                                    )
                                )

                        else if had == List.length steps then
                            Task.succeed ()

                        else
                            runAll (List.drop had steps) database
                                |> Task.andThen (\_ -> runText ("pragma user_version = " ++ String.fromInt (List.length steps)) database)
                    )
        )


runAll : List String -> Database -> Task Error ()
runAll steps database =
    case steps of
        [] ->
            Task.succeed ()

        step :: rest ->
            runText step database |> Task.andThen (\_ -> runAll rest database)


runText : String -> Database -> Task Error ()
runText text database =
    ask script database text "" (\_ _ -> Ok ())



-- THE RUNTIME (runtime/src/sqlite.c)


open : Int
open =
    0


close : Int
close =
    1


rowsOf : Int
rowsOf =
    2


firstOf : Int
firstOf =
    3


changesOf : Int
changesOf =
    4


begin : Int
begin =
    5


commit : Int
commit =
    6


rollback : Int
rollback =
    7


script : Int
script =
    8


startStream : Int
startStream =
    9


moreRows : Int
moreRows =
    10


endStream : Int
endStream =
    11


ask : Int -> Database -> String -> String -> (Int -> String -> Result Error a) -> Task Error a
ask what database sql =
    askFor sql what database sql


askFor : String -> Int -> Database -> String -> String -> (Int -> String -> Result Error a) -> Task Error a
askFor statement what (Database id token) sql values answer =
    Host.Task
        (\ok err ->
            sqlite what
                id
                token
                sql
                values
                (\code text ->
                    if code < 0 then
                        err (errorOf statement code text)

                    else
                        case answer code text of
                            Ok a ->
                                ok a

                            Err error ->
                                err error
                )
        )


ending : Int -> Database -> Task Never ()
ending what (Database id token) =
    Host.Task (\ok _ -> sqlite what id token "" "" (\_ _ -> ok ()))


sqlite : Int -> Int -> Int -> String -> String -> (Int -> String -> Int) -> Int
sqlite =
    Elm.Kernel.Host.sql


pushAll : List ( String, Sql ) -> String -> String
pushAll values text =
    case values of
        [] ->
            text

        ( name, value ) :: rest ->
            pushAll rest
                (case value of
                    SqlNull ->
                        pushInt text name 0 0

                    SqlInt n ->
                        pushInt text name 1 n

                    SqlFloat x ->
                        pushFloat text name x

                    SqlText s ->
                        pushText text name 3 s

                    SqlBytes s ->
                        pushText text name 4 s
                )


pushInt : String -> String -> Int -> Int -> String
pushInt =
    Elm.Kernel.Host.sqlPushInt


pushFloat : String -> String -> Float -> String
pushFloat =
    Elm.Kernel.Host.sqlPushFloat


pushText : String -> String -> Int -> String -> String
pushText =
    Elm.Kernel.Host.sqlPushText


countOf : String -> Int -> Int
countOf =
    Elm.Kernel.Host.sqlCount


intAt : String -> Int -> Int
intAt =
    Elm.Kernel.Host.sqlInt
