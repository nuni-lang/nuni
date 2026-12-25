module Main exposing (main)

-- Walks that look ahead, build something else than a list, or read one list while another is
-- built; and lists added to at one end while taken from at the other.


ends : List Int -> List Int
ends xs =
    case xs of
        [] ->
            []

        x :: rest ->
            (if List.isEmpty rest then
                x * 100

             else
                x
            )
                :: ends rest


type alias Word =
    { text : String, last : Bool }


mark : List Word -> List Word
mark words =
    case words of
        [] ->
            []

        word :: rest ->
            { word | last = List.isEmpty rest } :: mark rest


type Chain
    = End
    | Link Int Chain


chain : List Int -> Chain -> Chain
chain xs end =
    case xs of
        [] ->
            end

        x :: rest ->
            Link x (chain rest end)


join : Chain -> Chain -> Chain
join a b =
    case a of
        End ->
            b

        Link x rest ->
            Link x (join rest b)


sums : Chain -> ( Int, Int )
sums c =
    case c of
        End ->
            ( 0, 0 )

        Link x rest ->
            let
                ( n, total ) =
                    sums rest
            in
            ( n + 1, total * 3 + x )


shorter : List String -> List String -> List String
shorter ys xs =
    case xs of
        [] ->
            ys

        _ :: rest ->
            "a" :: shorter (List.filter (\y -> String.length y < List.length xs) ys) rest


queue : Int -> List Int -> List Int
queue n q =
    if n <= 0 then
        q

    else
        case q of
            x :: rest ->
                queue (n - 1) (rest ++ [ x + n ])

            [] ->
                []


pushed : Int -> List String -> List String
pushed n q =
    if n <= 0 then
        q

    else
        pushed (n - 1) (List.push (String.fromInt n) (List.drop 1 q))


before : Int -> List String -> List String
before n acc =
    if n <= 0 then
        acc

    else
        before (n - 1)
            ((if modBy 3 n == 0 then
                [ String.fromInt n, "b" ]

              else
                [ String.fromInt n ]
             )
                ++ acc
            )


main : String
main =
    let
        down n =
            List.reverse (List.range 1 n)

        ended =
            ends (down 4)

        marked =
            mark (List.map (\i -> { text = String.fromInt i, last = False }) (down 4))

        linked =
            chain (down 4) (Link 5 End)

        few =
            List.filter (\x -> x == 7) (down 3000)
    in
    String.join "\n"
        [ Debug.toString ( ended, List.reverse ended )
        , Debug.toString ( marked, List.reverse marked )
        , Debug.toString ( linked, sums linked, sums (join linked (join linked linked)) )
        , String.join " " (shorter [ "xxx", "y" ] (List.map String.fromInt (down 6)))
        , Debug.toString (queue 100000 (List.range 1 10))
        , Debug.toString (pushed 1000 (List.map String.fromInt (down 5)))
        , String.fromInt (List.length (before 30000 []))
        , Debug.toString ( few, few ++ [ 1 ] )
        ]
