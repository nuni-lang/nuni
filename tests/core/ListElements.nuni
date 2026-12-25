module Main exposing (main)


type alias Row =
    { id : Int, name : String, tags : List String }


label : Row -> String -> String
label row suffix =
    row.name ++ String.fromInt row.id ++ String.concat row.tags ++ suffix


main : String
main =
    let
        names = String.words "oak birch 松"
        tags = List.drop 1 names
        groups = [ names, "elm" :: tags, [], tags ]
        rows = List.indexedMap (\i group -> { id = i, name = String.fromInt (i + 7), tags = group }) groups
        edited = List.map (\r -> { r | name = "x", tags = "!" :: r.tags }) (List.drop 1 rows)
        functions = List.map label rows
        more = String.reverse :: List.drop 1 functions
        options = Nothing :: List.map Just (List.reverse groups)
    in
    String.join "\n"
        [ Debug.toString (List.map (\f -> f "ab") more)
        , Debug.toString (List.map (\f -> f ".") functions)
        , Debug.toString (List.map (\r -> label r "?") edited)
        , Debug.toString (List.map .tags rows)
        , Debug.toString (List.filterMap identity options, options)
        , Debug.toString (names, tags)
        ]
