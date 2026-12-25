module Main exposing (main)

import Console
import Dict
import Json.Decode as Decode exposing (Decoder)
import Json.Encode as Encode
import Task exposing (Task)


type alias Link =
    { url : String, tags : List String, size : Int, ratio : Float, note : Maybe String }


link : Decoder Link
link =
    Decode.succeed Link
        |> Decode.required "url" Decode.string
        |> Decode.optional "tags" (Decode.list Decode.string) []
        |> Decode.required "size" Decode.int
        |> Decode.optional "ratio" Decode.float 0.5
        |> Decode.required "note" (Decode.nullable Decode.string)


type Tree
    = Tree Int (List Tree)


tree : Decoder Tree
tree =
    Decode.map2 Tree (Decode.index 0 Decode.int) (Decode.index 1 (Decode.list (Decode.lazy (\_ -> tree))))


port_ : Decoder Int
port_ =
    Decode.int
        |> Decode.andThen
            (\n ->
                if n > 0 && n < 65536 then
                    Decode.succeed n

                else
                    Decode.fail "no such port"
            )


type alias Eight =
    { a : Int, b : Int, c : Int, d : Int, e : Int, f : Int, g : Int, h : Int }


eight : Decoder Eight
eight =
    let
        at name =
            Decode.field name Decode.int
    in
    Decode.map8 Eight (at "a") (at "b") (at "c") (at "d") (at "e") (at "f") (at "g") (at "h")


read : Decoder a -> String -> String
read decoder text =
    case Decode.decodeString decoder text of
        Ok a ->
            Debug.toString a

        Err error ->
            "error: " ++ Decode.errorToString error


long : String
long =
    String.repeat 40 "0123456789"


main : Task String ()
main =
    [ "-- records"
    , read link """{"url":"a","tags":["x","y"],"size":3,"ratio":-1.5e3,"note":null}"""
    , read link """ { "note" : "n" , "other" : { "url" : 1 } , "size" : -9223372036854775808 , "tags" : null , "url" : "\\u00e9\\ud83d\\ude00\\n\\/" } """
    , read link """{"\\u0075rl":"a","size":9223372036854775807,"n\\u006fte":"b"}"""
    , read link """{"url":"a","note":null}"""
    , read link """{"url":"a","tags":["x",2],"size":3,"note":null}"""
    , read link "[]"
    , read (Decode.at [ "data", "links" ] (Decode.list link)) """{"data":{"links":[{"url":"a","size":1,"note":null},{"url":"b","size":"1"}]}}"""
    , read eight """{"h":8,"g":7,"f":6,"e":5,"d":4,"c":3,"b":2,"a":1}"""
    , read (Decode.at [ "a.b", "", "c d" ] Decode.int) """{"a.b":{"":{"c d":[]}}}"""
    , read (Decode.field "" Decode.int) "{}"
    , "-- values"
    , read Decode.int "-0"
    , read Decode.int "3.0"
    , read Decode.int "9223372036854775808"
    , read Decode.int "-9223372036854775809"
    , read Decode.float "3"
    , read Decode.float "0.1"
    , read Decode.float "-65.613616999999977"
    , read Decode.float "123456789012345678901234567890"
    , read Decode.float "2.2250738585072014e-308"
    , read Decode.float "4.9406564584124654e-324"
    , read Decode.float "1.7976931348623157e308"
    , read Decode.float "\"1\""
    , read Decode.bool "true"
    , read Decode.bool "0"
    , read (Decode.null 7) "null"
    , read (Decode.null 7) "7"
    , read (Decode.list (Decode.nullable Decode.int)) "[1,null,3]"
    , read (Decode.dict Decode.int) """{"b":1,"a":2}"""
    , read (Decode.keyValuePairs Decode.int) """{"b":1,"\\u0061":2}"""
    , read (Decode.dict Decode.int) """{"b":1,"a":{}}"""
    , read (Decode.index 2 Decode.int) "[1,2]"
    , read (Decode.index -1 Decode.int) "[1,2]"
    , read (Decode.index 1 Decode.int) "[1,\"2\"]"
    , "-- choices"
    , read (Decode.list (Decode.oneOf [ Decode.map String.fromInt Decode.int, Decode.field "x" Decode.string ])) """[1,{"x":"y"}]"""
    , read (Decode.list (Decode.oneOf [ Decode.map String.fromInt Decode.int, Decode.field "x" Decode.string ])) """[1,{"x":2}]"""
    , read (Decode.oneOf [ Decode.fail "first", Decode.succeed 2 ]) "1"
    , read (Decode.maybe (Decode.field "x" Decode.int)) """{"x":"y"}"""
    , read port_ "80"
    , read port_ "65536"
    , read tree "[1,[[2,[]],[3,[[4,[]]]]]]"
    , read tree "[1,[[2,[]],[3,[[\"4\",[]]]]]]"
    , "-- malformed"
    , read Decode.value ""
    , read Decode.value "{\"a\":1,\n \"é\" 2}"
    , read Decode.value "[1,2"
    , read Decode.value "[1 2]"
    , read Decode.value "{\"a\":1,}"
    , read Decode.value """{"a":1,"\\u0061":2}"""
    , read Decode.value "\"a\tb\""
    , read Decode.value "\"\\ud83d\""
    , read Decode.value "1e999"
    , read Decode.value "01"
    , read Decode.value "nul"
    , read Decode.value "1 1"
    , read Decode.value (String.repeat 501 "[" ++ String.repeat 501 "]")
    , "-- writing"
    , Encode.encode 0 written
    , Encode.encode 2 written
    , read Decode.value (Encode.encode 4 written) |> (==) (read Decode.value (Encode.encode 0 written)) |> Debug.toString

    -- Pieces of the text live longer than it does.
    , Decode.decodeString (Decode.list Decode.string) ("[\"" ++ long ++ "\",\"" ++ long ++ "\\n\"]")
        |> Result.map (List.map String.length)
        |> Debug.toString
    , Debug.toString (Result.map (Encode.encode 0) (Decode.decodeString Decode.value (String.repeat 500 "[" ++ String.repeat 500 "]")) == Ok (String.repeat 500 "[" ++ String.repeat 500 "]"))
    ]
        |> String.join "\n"
        |> Console.print


written : Encode.Value
written =
    Encode.object
        [ ( "text", Encode.string "a \"b\" \\ \n\t\u{0001} é 😀" )
        , ( "long", Encode.string (String.repeat 3 "sixteen bytes on" ++ "\n" ++ "x") )
        , ( "numbers", Encode.list Encode.int [ 0, -1, 9223372036854775807, -9223372036854775808 ] )
        , ( "floats", Encode.list Encode.float [ 0.1, -2.5, 1.0e21, 1.0e-7, 3, 0 / 0, 1 / 0 ] )
        , ( "", Encode.dict Encode.bool (Dict.fromList [ ( "yes", True ), ( "\"", False ) ]) )
        , ( "empty", Encode.list identity [ Encode.object [], Encode.list Encode.int [], Encode.null, Encode.string "" ] )
        ]
