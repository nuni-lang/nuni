module Main exposing (main)

import Dict exposing (Dict)
import Json
import Set


type Status
    = Draft
    | Published { by : String, at : Int }
    | Moved Int (List String)
    | Gone String
    deriving (Encode, Decode)


type Tree a
    = Leaf
    | Node (Tree a) a (Tree a)
    deriving (Encode, Decode)


type Url
    = Url String


type alias Post =
    { title : String, status : Status, tags : List String, note : Maybe String, size : ( Int, Float ) }


posts : List Post
posts =
    [ { title = "a \"b\"", status = Draft, tags = [], note = Nothing, size = ( 1, 2.5 ) }
    , { title = "é", status = Published { by = "Ann", at = 5 }, tags = [ "x", "y" ], note = Just "n", size = ( -1, 1.0e30 ) }
    , { title = "", status = Moved 3 [ "p" ], tags = [], note = Just "", size = ( 0, 0 ) }
    , { title = "", status = Gone "g", tags = [], note = Nothing, size = ( 0, 0 ) }
    ]


again : String -> Result Json.Error (List Post)
again =
    Json.decodeString


try : String -> String
try text =
    case again text of
        Ok ps ->
            Debug.toString ps

        Err e ->
            Json.errorToString e


tree : Result Json.Error (Tree Int)
tree =
    Json.decodeString (Json.encode (Node (Node Leaf 1 Leaf) 2 Leaf))


main : String
main =
    String.join "\n"
        [ Json.encode posts
        , Debug.toString (again (Json.encode posts) == Ok posts)
        , Debug.toString tree
        , Json.encode (Dict.fromList [ ( "a", [ Just 1, Nothing ] ), ( "b", [] ) ])
        , Json.encode ( Dict.fromList [ ( 1, 'x' ) ], Set.fromList [ 2, 1 ], () )
        , Debug.toString (Result.map Dict.toList (Json.decodeString """{"x":[1,2],"y":[]}""" |> Result.map (Dict.map (\k v -> k ++ String.fromInt (List.sum v)))))
        , try """[{"title":"t"}]"""
        , try """[{"title":"t","tags":[1],"status":"Draft","size":[1,2]}]"""
        , try """[{"title":"t","tags":[],"status":"Drafty","size":[1,2]}]"""
        , try """[{"title":"t","tags":[],"status":{"Draft":1},"size":[1,2]}]"""
        , try """[{"title":"t","tags":[],"status":"Gone","size":[1,2]}]"""
        , try """[{"title":"t","tags":[],"status":{"Moved":[1]},"size":[1,2]}]"""
        , try """[{"title":"t","tags":[],"status":{"Moved":[1,["a",2]]},"size":[1,2]}]"""
        , try """[{"title":"t","tags":[],"status":{"Published":{"by":"x","at":1.5}},"size":[1,2]}]"""
        , try """[{"title":"t","tags":[],"status":"Draft","size":[1,2],"extra":[1]}]"""
        , try """[3]"""
        , try """[{"title":"t","tags":[],"status":"Draft","size":[1,2,3]}]"""
        , Json.encode {}
        , Debug.toString (Result.map (\r -> r == { a = 1 }) (Json.decodeString "{\"a\":1}"))
        ]
