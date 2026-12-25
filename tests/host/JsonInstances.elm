module Main exposing (main)

import Json


type Vector
    = Vector Float Float


instance Num Vector where
    fromInt n =
        Vector (toFloat n) (toFloat n)

    add (Vector a b) (Vector c d) =
        Vector (a + c) (b + d)

    sub (Vector a b) (Vector c d) =
        Vector (a - c) (b - d)

    mul (Vector a b) (Vector c d) =
        Vector (a * c) (b * d)

    neg (Vector a b) =
        Vector -a -b


type Url
    = Url String


instance Encode Url where
    encode =
        Codec.via (\(Url text) -> text)


instance Decode Url where
    decode =
        Codec.check
            (\text ->
                if String.startsWith "https://" text then
                    Ok (Url text)

                else
                    Err "expected https://"
            )


class Container f where
    empty : f a

    insert : a -> f a -> f a


instance Container List where
    empty =
        []

    insert =
        (::)


type Level
    = Low
    | Middle
    | High
    deriving (Ord)


main : String
main =
    Debug.toString (Vector 1 2 + 3)
        ++ Json.encode [ Url "https://a" ]
        ++ Debug.toString (Json.decodeString """{"links":[{"url":"https://x"},{"url":"y"}]}""" == Ok { links = [ { url = Url "" } ] })
        ++
            (case Json.decodeString """{"links":[{"url":"https://x"},{"url":"y"}]}""" of
                Ok r ->
                    String.join "," (List.map (\{ url } -> show url) (same { links = [ { url = Url "" } ] } r).links)

                Err e ->
                    Json.errorToString e
            )
        ++ Debug.toString (insert 1 empty == [ 1 ])
        ++ Debug.toString (List.sort [ High, Low, Middle ])


same : a -> a -> a
same _ b =
    b


show : Url -> String
show (Url t) =
    t
