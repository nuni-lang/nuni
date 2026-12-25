module Main exposing (main)

-- A list of small records, moved step by step: updates that could happen in place.


type alias Point =
    { x : Float, y : Float, dx : Float, dy : Float }


move : Point -> Point
move p =
    { p | x = p.x + p.dx, y = p.y + p.dy }


steps : Int -> List Point -> List Point
steps n points =
    if n == 0 then
        points

    else
        steps (n - 1) (List.map move points)


point : Int -> Point
point i =
    { x = toFloat i, y = 0, dx = 1, dy = toFloat (modBy 7 i) }


main : String
main =
    List.range 1 100000
        |> List.map point
        |> steps 100
        |> List.foldl (\p acc -> acc + p.x + p.y) 0
        |> String.fromFloat
