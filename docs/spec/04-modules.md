# 4. Modules and imports

A project is a set of modules: the root application's or package's own, found in `src/`
(`src/A/B.nuni` is module `A.B`), and its dependencies', which `nuni.toml` names (`nuni help`,
PROJECTS). There, a module of a dependency can be given another name for this project. This
chapter says which module an import names and when a module is not compiled at all because of
its imports (elm 0.19.1 `builder/src/Build.hs`, `builder/src/Elm/Details.hs`), and what a
module's `main` may be. The imports rules are Imports-phase rules; the `main` rules are
Main-phase rules, checked after a module's patterns.

## Imports

<a id="imports.default"></a>
**[imports.default]** Every module outside elm/core imports, before its own imports, `Basics`
(exposing everything), `Debug`, `List` (exposing `(::)`), `Maybe` (exposing `Maybe(..)`),
`Result` (exposing `Result(..)`), `String` (exposing the type `String`), `Char` (the type `Char`),
`Tuple`, `Platform` (the type `Program`), `Platform.Cmd as Cmd` (the type `Cmd`) and
`Platform.Sub as Sub` (the type `Sub`). These imports resolve like written ones: a project module
named `List` makes every module's default import of `List` ambiguous (`imports.ambiguous`).

<a id="imports.resolve"></a>
**[imports.resolve]** An import in a module of package `P` names a module of `P` or a module that one of `P`'s *direct* dependencies lists as
`exposed`, by the name `P` gives it if it does. Modules of indirect dependencies, and unexposed modules of direct ones, cannot
be imported. Two files of one module name in different source directories make an import of it
ambiguous, as do two direct dependencies exposing one name; elm 0.19.1 cannot be asked to judge
the first case on its own, since it rejects two roots of one name before reading any import.

<a id="imports.not-found"></a>
**[imports.not-found]** An import that names no such module is an error on the importing module
(`MODULE NOT FOUND`), at the import's module name.

<a id="imports.ambiguous"></a>
**[imports.ambiguous]** A module of `P` whose name a direct dependency of `P` also exposes is
never read: an import of that name is an error on the importer (`AMBIGUOUS IMPORT`), and the
module itself is not compiled (blocked), whatever its contents.

<a id="imports.kernel"></a>
**[imports.kernel]** `import Elm.Kernel.X` is allowed only in a kernel package (author `elm` or
`elm-explorations`). In the package being built it needs `src/Elm/Kernel/X.js`; in a dependency
it always resolves, since the JavaScript may belong to another kernel package (elm/html imports
`Elm.Kernel.VirtualDom`). Anywhere else the import is not found. A kernel module is not part of
the import graph.

<a id="imports.cycle"></a>
**[imports.cycle]** Modules whose imports form a cycle (a module importing itself included) are
an error of the whole project (`IMPORT CYCLE`), found before any module is checked: a cycle
member with an import error is reported as part of the cycle, and no other module of the
project is reported. A module with syntax errors has no imports in this graph. Elm names one
cycle per build; nuni notes every member (`IMPORT_CYCLE`), at its first import (in source order)
whose module is in the same cycle: "this import is part of an import cycle of N modules,
through `B`", or "this module imports itself" for a cycle of one module. N is the size
of the strongly connected component: every module that imports one another in the tangle,
even when two cycles share only one member.

<a id="imports.blocked"></a>
**[imports.blocked]** A module is compiled only when every module it imports compiled. Otherwise
it is blocked: Elm reports nothing about it. A module's own import errors are reported even when
another of its imports failed. nuni notes a blocked module (`BLOCKED_BY`) once per module it
imports that did not compile, at the first import of it: "`B` has problems, so this module is
not checked". An import that is only a default one is noted at the module header's name, or at
the file's start without a header. A module a dependency's module shadows has no note, and a
module with syntax errors is decided by them.

## `main`

A module that defines a top-level `main`, whatever the module's name, is checked as a program
entry point (elm 0.19.1 `compiler/src/Optimize/Module.hs`, `addDecls` and `addDefHelp`). Each
error is at `main`'s name. A `main` whose type has an error elsewhere is not checked for its
type.

<a id="main.type"></a>
**[main.type]** `main`'s type, after its aliases are expanded, is elm/virtual-dom's
`VirtualDom.Node msg` (which `Html msg` is) or elm/core's `Platform.Program flags model msg`;
otherwise it is an error (`BAD MAIN TYPE`). A module's own type of the same name is not
`VirtualDom.Node`.

<a id="main.flags"></a>
**[main.flags]** A `Program`'s `flags` is what JSON can carry: `Int`, `Float`, `Bool`, `String`,
`Json.Encode.Value`, `()`, `List` or `Maybe` of such a type, a tuple of them, or a record of them
that is not extensible. Any other type is an error (`BAD FLAGS`).

<a id="main.recursive"></a>
**[main.recursive]** `main` in a group of mutually dependent definitions (names.cycle), or
alone but referring to itself, is an error (`BAD MAIN`), whatever its type.
