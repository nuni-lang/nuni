# 4. Modules and imports

A project is a set of modules: the root application's or package's own, found in `src/`
(`src/A/B.nuni` is module `A.B`), and its dependencies', which `nuni.toml` names (`nuni help`,
PROJECTS). There, a module of a dependency can be given another name for this project. This chapter
says which module an import names and when a module is not compiled at all because of its imports,
and what a module's `main` may be. The imports rules are Imports-phase rules; the `main` rules are
Main-phase rules, checked after a module's patterns.

## Imports

<a id="imports.default"></a>
**[imports.default]** Every module outside nuni/core imports, before its own imports, `Basics`
(exposing everything), `Debug`, `List` (exposing `(::)`), `Maybe` (exposing `Maybe(..)`),
`Result` (exposing `Result(..)`), `String` (exposing the type `String`), `Char` (the type `Char`),
`Tuple` and `Codec` (the classes `Encode` and `Decode`). No other module is ever added to them. They resolve like written ones: a project module
named `List` makes every module's default import of `List` ambiguous (`imports.ambiguous`).

<a id="imports.resolve"></a>
**[imports.resolve]** An import in a module of package `P` names a module of `P` or a module that
one of `P`'s *direct* dependencies lists as `exposed`, by the name `P` gives it if it does. Modules
of indirect dependencies, and unexposed modules of direct ones, cannot be imported. If two direct
dependencies expose one name, an import of it is ambiguous, unless one of them is nuni/core or nuni/test; without
such an import nothing is wrong. Two files of one package that are the same module (`src/A.nuni` and `tests/A.nuni`)
are an error of the project, whoever imports it: every module has one name in its package.

<a id="imports.not-found"></a>
**[imports.not-found]** An import that names no such module is an error on the importing module
(`MODULE NOT FOUND`), at the import's module name.

<a id="imports.ambiguous"></a>
**[imports.ambiguous]** A module of `P` may have the name of one that a direct dependency of `P` exposes. Then an import in `P`
means that of `P`; if several dependencies have the name, that of a package and not that of nuni/core or nuni/test. What only tests see
(a module for tests, a dependency for them) counts only in those. Each package still uses its
own, so what the library or a package gains takes no name away from a program. The modules that are imported by default are the
exception: a module of `P` with the name of one is never read, an import of that name is an error on the importer
(`AMBIGUOUS IMPORT`), and the module itself is not compiled (blocked), whatever its contents. A module of a dependency that has the name of one
in `P`, by itself or because `P` calls it so, is an error of the project.

<a id="imports.kernel"></a>
**[imports.kernel]** `import Nuni.Kernel.X` is allowed only in nuni's own packages, `nuni/core` and
`nuni/test`: it names functions of the runtime. Anywhere else the import is not found. A kernel
module is not part of the import graph.

<a id="imports.cycle"></a>
**[imports.cycle]** Modules whose imports form a cycle (a module importing itself included) are an
error of the whole project (`IMPORT CYCLE`), found before any module is checked: a cycle member with
an import error is reported as part of the cycle, and no other module of the project is reported. A
module with syntax errors has no imports in this graph. Every member is noted (`IMPORT_CYCLE`), at
its first import (in source order) whose module is in the same cycle: "this import is part of an
import cycle of N modules, through `B`", or "this module imports itself" for a cycle of one module.
N is the size of the strongly connected component: every module that imports one another in the
tangle, even when two cycles share only one member.

<a id="imports.blocked"></a>
**[imports.blocked]** A module is compiled only when every module it imports compiled. Otherwise it
is blocked. A module's own import errors are reported even when another of its imports failed. nuni
notes a blocked module (`BLOCKED_BY`) once per module it imports that did not compile, at the first
import of it: "`B` has problems, so this module is not checked". An import that is only a default
one is noted at the module header's name, or at the file's start without a header. A module a
dependency's module shadows has no note, and a module with syntax errors is decided by them.

## `main`

A module that defines a top-level `main` is checked as a program entry point, whatever the module's name. Only a `main`
that is a function is one like any other, such as an element of a page, unless the module is named `Main`; a program cannot
begin with it. Each error is at `main`'s name. A `main` whose type has an error elsewhere is not checked for
its type.

<a id="main.type"></a>
**[main.type]** `main`'s type, after its aliases are expanded, is `Task String ()`, or `String`: a text to
print. Any other type is an error (`BAD MAIN TYPE`). A type variable in place of the task's `String` or `()`
is allowed, but not the same one for both: a task that never ends has the type `Task x a`.

<a id="main.recursive"></a>
**[main.recursive]** A `main` that is a `String` and is in a group of mutually dependent definitions
(names.cycle), or refers to itself, is an error (`BAD MAIN`). A task may repeat itself.
