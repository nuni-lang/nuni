module Main exposing (main)

import Bytes
import Console
import File
import Sqlite exposing (Database)
import Sqlite.Decode as Decode exposing (Decoder)
import Sqlite.Encode as Encode
import Task exposing (Task)


type alias Link =
    { id : Int, url : String, note : Maybe String }


link : Decoder Link
link =
    Decode.succeed Link
        |> Decode.required "id" Decode.int
        |> Decode.required "url" Decode.string
        |> Decode.required "note" (Decode.nullable Decode.string)


steps : List String
steps =
    [ "create table links (id integer primary key, url text not null unique, note text); -- the first; of two\ncreate table visits (link integer not null references links(id) deferrable initially deferred, at real)"
    , "create trigger seen after insert on links begin insert into visits values (new.id, 0.5); insert into visits values (new.id, 1); end"
    ]


add : String -> Maybe String -> Database -> Task Sqlite.Error Int
add url note database =
    Sqlite.first Decode.int
        "insert into links (url, note) values (:url, :note) returning id"
        [ ( "url", Encode.string url ), ( "note", Encode.maybe Encode.string note ) ]
        database
        |> Task.map (Maybe.withDefault 0)


count : String -> Database -> Task Sqlite.Error Int
count table database =
    Sqlite.first Decode.int ("select count(*) from " ++ table) [] database |> Task.map (Maybe.withDefault -1)


show : String -> (a -> String) -> Task Sqlite.Error a -> Task Never ()
show name toText task =
    Task.attempt task
        |> Task.andThen
            (\result ->
                Console.print
                    (name
                        ++ ": "
                        ++ (case result of
                                Ok a ->
                                    toText a

                                Err error ->
                                    kind error ++ ": " ++ Sqlite.errorToString error
                           )
                    )
            )


kind : Sqlite.Error -> String
kind error =
    case error of
        Sqlite.Conflict _ ->
            "Conflict"

        Sqlite.Mismatch _ ->
            "Mismatch"

        Sqlite.Refused _ ->
            "Refused"

        Sqlite.Failed _ ->
            "Failed"


all : List (Task Never ()) -> Task Never ()
all tasks =
    Task.sequence tasks |> Task.map (\_ -> ())


get : Decoder a -> String -> Database -> Task Sqlite.Error (Maybe a)
get decoder sql =
    Sqlite.first decoder sql []


statements : Database -> Task Never ()
statements database =
    all
        [ show "migrate" Debug.toString (Sqlite.migrate steps database)
        , show "again" Debug.toString (Sqlite.migrate steps database)
        , show "older program" Debug.toString (Sqlite.migrate (List.take 1 steps) database)
        , show "add" Debug.toString (add "a" Nothing database)
        , show "add" Debug.toString (add "b" (Just "it's; \"b\" 💡") database)
        , show "add" Debug.toString (add "a" Nothing database)
        , show "query" Debug.toString (Sqlite.query link "select * from links order by id" [] database)
        , show "none" Debug.toString (Sqlite.query link "select * from links where id = :id" [ ( "id", Encode.int 9 ) ] database)
        , show "first" Debug.toString (Sqlite.first link "select * from links where id = :id" [ ( "id", Encode.int 2 ) ] database)
        , show "first none" Debug.toString (Sqlite.first link "select * from links where id = :id" [ ( "id", Encode.int 9 ) ] database)
        , show "update" Debug.toString (Sqlite.execute "update links set note = :n where note is null" [ ( "n", Encode.string "" ) ] database)
        , show "update none" Debug.toString (Sqlite.execute "update links set note = :n where id = 9" [ ( "n", Encode.null ) ] database)
        , show "changes nothing" Debug.toString (Sqlite.execute "create table t (x)" [] database)
        , show "trigger" Debug.toString (Sqlite.query (Decode.map2 Tuple.pair (Decode.field "link" Decode.int) (Decode.field "at" Decode.float)) "select * from visits order by link, at" [] database)
        , show "foreign key" Debug.toString (Sqlite.execute "insert into visits values (77, 1)" [] database)
        , show "with that writes" Debug.toString (Sqlite.query Decode.int "with n(x) as (values (5), (6)) insert into t select x from n returning x + 1" [] database)
        , show "values" Debug.toString (values database)
        , show "one twice" Debug.toString (Sqlite.first (Decode.map2 Tuple.pair (Decode.field "p" Decode.int) (Decode.field "q" Decode.int)) "select :x + 1 as p, :x * :y as q" [ ( "y", Encode.int 3 ), ( "x", Encode.int 5 ) ] database)
        , show "vacuum" Debug.toString (Sqlite.execute "vacuum" [] database)
        ]


values : Database -> Task Sqlite.Error ( List Int, List Float, List String )
values database =
    let
        one decoder value =
            Sqlite.first decoder "select :v" [ ( "v", value ) ] database |> Task.map (\m -> Maybe.withDefault [] (Maybe.map List.singleton m))
    in
    Task.map3 (\a b c -> ( List.concat a, List.concat b, List.concat c ))
        (Task.sequence [ one Decode.int (Encode.int 9223372036854775807), one Decode.int (Encode.int -9223372036854775808), one Decode.int (Encode.bool True) ])
        (Task.sequence [ one Decode.float (Encode.float 0.1), one Decode.float (Encode.int 2), one Decode.float (Encode.float -1.0e300) ])
        (Task.sequence
            [ one Decode.string (Encode.string "")
            , one Decode.string (Encode.string "a\u{0000}b")
            , one (Decode.map (\b -> String.fromInt (Bytes.width b)) Decode.bytes) (Encode.bytes (Bytes.fromList [ 0, 255, 7 ]))
            , one (Decode.map (\b -> if b then "yes" else "no") Decode.bool) (Encode.bool False)
            , one (Decode.map (Maybe.withDefault "nothing") (Decode.nullable Decode.string)) (Encode.float (0 / 0))
            ]
        )


mistakes : Database -> Task Never ()
mistakes database =
    all
        [ show "syntax" Debug.toString (get Decode.int "selec 1" database)
        , show "table" Debug.toString (get Decode.int "select * from nowhere" database)
        , show "double quotes" Debug.toString (get Decode.string "select \"text\"" database)
        , show "two" Debug.toString (get Decode.int "select 1; select 2" database)
        , show "one" Debug.toString (get Decode.string "select 'a;b' ; -- and no more\n /* ; */ ;" database)
        , show "nothing" Debug.toString (Sqlite.execute " -- nothing" [] database)
        , show "missing" Debug.toString (get Decode.int "select :a" database)
        , show "too many" Debug.toString (Sqlite.first Decode.int "select 1" [ ( "a", Encode.int 1 ) ] database)
        , show "wrong name" Debug.toString (Sqlite.first Decode.int "select :a, :b" [ ( "a", Encode.int 1 ), ( "c", Encode.int 1 ), ( "b", Encode.int 1 ) ] database)
        , show "two values" Debug.toString (Sqlite.first Decode.int "select :a" [ ( "a", Encode.int 1 ), ( "a", Encode.int 2 ) ] database)
        , show "two values of three" Debug.toString (Sqlite.first Decode.int "select :a, :b" [ ( "a", Encode.int 1 ), ( "a", Encode.int 2 ), ( "b", Encode.int 2 ) ] database)
        , show "at" Debug.toString (Sqlite.first Decode.int "select :a, @a" [ ( "a", Encode.int 1 ), ( "a", Encode.int 1 ) ] database)
        , show "no names" Debug.toString (get (Decode.field "" Decode.int) "select 1 as \"\", 2 as \"\"" database)
        , show "question mark" Debug.toString (Sqlite.first Decode.int "select ?" [ ( "a", Encode.int 1 ) ] database)
        , show "begin" Debug.toString (Sqlite.execute "begin" [] database)
        , show "attach" Debug.toString (Sqlite.execute "attach 'x' as y" [] database)
        , show "character 0" Debug.toString (get Decode.int "select 1\u{0000}" database)
        , show "null" Debug.toString (get (Decode.field "a" Decode.int) "select null as a" database)
        , show "text" Debug.toString (get Decode.int "select 'x' as a" database)
        , show "fraction" Debug.toString (get Decode.int "select 1.5" database)
        , show "not a bool" Debug.toString (get Decode.bool "select 2" database)
        , show "bad text" Debug.toString (get Decode.string "select cast(x'41ff' as text) as t" database)
        , show "bad text as bytes" Debug.toString (get (Decode.map Bytes.toList Decode.bytes) "select cast(x'41ff' as text) as t" database)
        , show "no column" Debug.toString (get (Decode.field "b" Decode.int) "select 1 as a" database)
        , show "same name" Debug.toString (get (Decode.field "a" Decode.int) "select 1 as a, 2 as b, 3 as a" database)
        , show "own error" Debug.toString (get (Decode.field "a" (Decode.string |> Decode.andThen (\_ -> Decode.fail "no such color"))) "select 'x' as a" database)
        , show "own error of a row" Debug.toString (get (Decode.fail "no") "select 'x' as a" database)
        ]


transactions : Database -> Task Never ()
transactions database =
    all
        [ show "kept"
            Debug.toString
            (Sqlite.transaction identity (\t -> add "t1" Nothing t |> Task.andThen (\_ -> count "links" t)) database)
        , show "undone"
            Debug.toString
            (Sqlite.transaction identity (\t -> add "t2" Nothing t |> Task.andThen (\_ -> add "t1" Nothing t)) database)
        , show "after" Debug.toString (count "links" database)
        , show "inner undone"
            Debug.toString
            (Sqlite.transaction identity
                (\t ->
                    add "t3" Nothing t
                        |> Task.andThen (\_ -> Task.attempt (Sqlite.transaction identity (\u -> add "t4" Nothing u |> Task.andThen (\_ -> add "t3" Nothing u)) t))
                        |> Task.andThen (\_ -> Sqlite.transaction identity (add "t5" Nothing) t)
                        |> Task.andThen (\_ -> Sqlite.query Decode.string "select url from links order by id" [] t)
                )
                database
            )
        , show "fails at its end"
            Debug.toString
            (Sqlite.transaction identity (Sqlite.execute "insert into visits values (77, 1)" []) database)
        , show "visits" Debug.toString (count "visits where link = 77" database)
        , show "cancelled"
            Debug.toString
            (Task.timeout 30 (Sqlite.transaction identity (\t -> add "t6" Nothing t |> Task.andThen (\_ -> Task.sleep 10000)) database))
        , show "after" Debug.toString (count "links" database)
        , show "rollback by a statement"
            Debug.toString
            (Sqlite.transaction identity
                (\t ->
                    add "t7" Nothing t
                        |> Task.andThen (\_ -> Task.attempt (Sqlite.execute "insert or rollback into links (url) values ('t1')" [] t))
                        |> Task.andThen (\_ -> add "t8" Nothing t)
                )
                database
            )
        , show "after" Debug.toString (count "links" database)
        , show "a transaction in one that was undone"
            Debug.toString
            (Sqlite.transaction identity
                (\t ->
                    Task.attempt (Sqlite.execute "insert or rollback into links (url) values ('t1')" [] t)
                        |> Task.andThen (\_ -> Sqlite.transaction identity (add "t9" Nothing) t)
                )
                database
            )
        , show "after" Debug.toString (count "links" database)
        , show "the outer one in the inner one is stopped"
            Debug.toString
            (Sqlite.transaction identity (\t -> Sqlite.transaction identity (\_ -> Task.timeout 30 (count "links" t)) t) database)
        , show "used after its end"
            Debug.toString
            (Sqlite.transaction identity Task.succeed database |> Task.andThen (count "links"))
        , show "a slow one is stopped"
            Debug.toString
            (Task.timeout 30 (get Decode.int "with recursive n(x) as (values (1) union all select x + 1 from n) select max(x) from n" database))
        , show "one that waits is stopped"
            Debug.toString
            (Sqlite.transaction identity (\_ -> Task.timeout 30 (add "never" Nothing database)) database)
        ]


pair : Int -> Int -> Database -> Task Sqlite.Error String
pair a b database =
    Sqlite.execute "insert into pairs values (:a, :b)" [ ( "a", Encode.int a ), ( "b", Encode.int b ) ] database
        |> Task.attempt
        |> Task.map
            (\result ->
                case result of
                    Ok _ ->
                        "kept"

                    Err error ->
                        kind error
            )


{-| Fifty at once, some of which fail: each has its own answer.
-}
together : Database -> Task Never ()
together database =
    let
        one n =
            Task.attempt
                (if modBy 10 n == 3 then
                    Sqlite.execute "insert into visits values (77, 1)" [] database

                 else if modBy 10 n == 4 then
                    Sqlite.execute "insert or rollback into links (url) values ('a')" [] database

                 else
                    add ("n" ++ String.fromInt (modBy 45 n)) Nothing database |> Task.map (\_ -> 1)
                )
                |> Task.map
                    (\result ->
                        case result of
                            Ok _ ->
                                "."

                            Err error ->
                                String.left 1 (kind error)
                    )
    in
    all
        [ show "together" (\marks -> String.fromInt (List.length (List.filter (\m -> m == ".") marks)) ++ " " ++ String.concat (List.sort marks)) (Task.concurrent (List.map one (List.range 0 49)))
        , show "after" Debug.toString (count "links where url like 'n%'" database)
        , show "wrong alone, right together"
            Debug.toString
            (Sqlite.execute "create table pairs (k primary key, p references pairs(k) deferrable initially deferred)" [] database
                |> Task.andThen
                    (\_ ->
                        Task.concurrent
                            [ Sqlite.transaction identity (\_ -> Task.sleep 50 |> Task.map (\_ -> "")) database
                            , Task.sleep 5 |> Task.andThen (\_ -> pair 1 2 database)
                            , Task.sleep 5 |> Task.andThen (\_ -> pair 2 1 database)
                            ]
                    )
            )
        , show "a reader sees what was written"
            Debug.toString
            (Task.concurrent
                (List.map
                    (\n ->
                        add ("r" ++ String.fromInt n) Nothing database
                            |> Task.andThen (\id -> Sqlite.first link "select * from links where id = :id" [ ( "id", Encode.int id ) ] database)
                            |> Task.map (Maybe.map (\l -> l.url == "r" ++ String.fromInt n))
                    )
                    (List.range 1 100)
                )
                |> Task.map (List.all ((==) (Just True)))
            )
        ]


main : Task String ()
main =
    let
        file =
            "files/links.db"

        never =
            Task.mapError (\_ -> "")
    in
    Sqlite.withDatabase file Sqlite.errorToString (\database -> all [ statements database, mistakes database, transactions database, together database ] |> never)
        |> Task.andThen (\_ -> Sqlite.withDatabase file Sqlite.errorToString (\database -> all [ show "kept in the file" Debug.toString (count "links" database), show "two of one file" Debug.toString (Sqlite.withDatabase file identity (\other -> add "other" Nothing other |> Task.andThen (\_ -> count "links" database))) ] |> never))
        |> Task.andThen (\_ -> Sqlite.withMemory Sqlite.errorToString (\database -> all [ Console.print "-- in memory", statements database, transactions database, together database ] |> never))
        |> Task.andThen (\_ -> show "closed" Debug.toString (Sqlite.withMemory identity Task.succeed |> Task.andThen (count "links")) |> never)
        |> Task.andThen (\_ -> show "no directory" Debug.toString (Sqlite.withDatabase "nowhere/x.db" identity (count "links")) |> never)
        |> Task.andThen (\_ -> File.write "files/text" "this is no database, only a text that is a bit longer than its header would be: more than a hundred bytes of it" |> Task.mapError File.errorToString)
        |> Task.andThen (\_ -> show "no database" Debug.toString (Sqlite.withDatabase "files/text" identity (count "links")) |> never)
