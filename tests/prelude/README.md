# The test prelude

elm/core 1.0.5 and elm/json 1.1.3 exactly as published (sources, kernel JavaScript,
`elm.json`, licenses): the packages every test depends on. They are test fixtures, the one
exception to "no Elm packages" (architecture D20), loaded by `elmx_suite`'s loader. Never edit
them; they stay until elmx replaces its core.
