module Main exposing (..)

-- The Check R spike (milestone 3, checkpoint 1): shapes where Elm's optimized output reorders
-- what the source says. Expected digests are worked by hand in tests/elmo_digest.rs.


f : Int -> Int
f x =
    x


ops a b c =
    a + f (b * c)


precedence =
    1 + 2 * 3


pipe x =
    x |> f |> f


neg x =
    -x


record x y =
    { b = x + 1, a = y * 2 }


cases n =
    case n of
        0 ->
            n + 1

        1 ->
            n * 2

        _ ->
            n - 3


lets x =
    let
        a =
            x + 1

        b =
            x * 2
    in
    a - b


count n =
    if n <= 0 then
        0

    else
        count (n - 1)


isEven n =
    if n == 0 then
        True

    else
        isOdd (n - 1)


isOdd n =
    if n == 0 then
        False

    else
        isEven (n - 1)
