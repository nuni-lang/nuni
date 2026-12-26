# The test prelude

elm/core 1.0.5 and elm/json 1.1.3 as published (sources, kernel JavaScript,
`elm.json`, licenses): the packages every test depends on. They are test fixtures, the one
exception to "no Elm packages", loaded by `nuni_suite`'s loader. Two
things differ from what was published. `Task` is a plain module, without `perform` and `attempt`,
since nuni has no effect modules. And elm/core declares the classes `Eq`, `Ord`, `Num`, `Power`,
`Append` and `Chain` with their instances, and its annotations use them, since nuni has no `comparable`,
`number` or `appendable`. Change nothing else.
