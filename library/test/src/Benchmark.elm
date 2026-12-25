module Benchmark exposing (Benchmark, benchmark, describe)

{-| How long things take, which `elmx bench` measures: every `Benchmark` that a module in
`benchmarks/` exposes.

    module SortBenchmark exposing (sorting)

    import Benchmark exposing (Benchmark, benchmark, describe)

    sorting : Benchmark
    sorting =
        describe "sorting 1,000 numbers"
            [ benchmark "sort" (\_ -> List.sort numbers)
            , benchmark "sortBy" (\_ -> List.sortBy negate numbers)
            ]

    numbers : List Int
    numbers =
        List.map (\n -> modBy 1009 (n * 7919)) (List.range 1 1000)

What a benchmark needs is best made outside it, as `numbers` is, so that it is not measured.

@docs Benchmark, benchmark, describe

-}

import Benchmark.Case exposing (Benchmark(..))
import Elm.Kernel.Host


{-| Something to measure, or some with a name for them all.
-}
type alias Benchmark =
    Benchmark.Case.Benchmark


{-| How long a function takes. It is called as often as it takes to tell.
-}
benchmark : String -> (() -> a) -> Benchmark
benchmark name body =
    Case name (\_ -> use (body ()))


{-| Keeps what was computed from being left out, as nobody reads it.
-}
use : a -> Int
use value =
    let
        give : () -> a
        give _ =
            value
    in
    Elm.Kernel.Host.use give


{-| Benchmarks to compare: each is shown beside the first.
-}
describe : String -> List Benchmark -> Benchmark
describe name benchmarks =
    Group name benchmarks
