//! The licences of what nuni is made of, which come with it and with the programs that have some of it inside.

/// Each part, where it goes, and its licence.
const PARTS: &[(&str, &str, &str)] = &[
    ("nuni", "It is under the MIT licence or the Apache License 2.0, as you like. This is the first; the second is at\nhttps://www.apache.org/licenses/LICENSE-2.0", include_str!("../../../LICENSE-MIT")),
    ("Elm's syntax, types and part of its core library", "In every program.", include_str!("../../../library/core/LICENSE")),
    ("SQLite", "In programs that use `Sqlite`. It is in the public domain: https://www.sqlite.org/copyright.html", ""),
    ("libdeflate", "In programs that use `Compress` or `Archive`.", include_str!("../../../runtime/vendor/libdeflate/COPYING")),
    ("zlib-ng", "In programs that use `Compress` or `Archive`.", include_str!("../../../runtime/vendor/zlib-ng/LICENSE.md")),
    ("Zstandard", "In programs that use zstd of `Compress`.", include_str!("../../../runtime/vendor/zstd/LICENSE")),
    ("Monocypher", "In programs that use `Crypto`.", include_str!("../../../runtime/vendor/monocypher/LICENCE.md")),
    ("The Rust standard library", "In nuni itself, not in your programs. It is under the MIT licence or the Apache License 2.0:\nhttps://www.rust-lang.org/policies/licenses", ""),
    ("The GNU C Library", "In nuni itself as it is downloaded, not in your programs, which use the system's. It is under the GNU Lesser\nGeneral Public License 2.1: https://www.gnu.org/software/libc/. nuni can be built with another from its source, at\nhttps://github.com/nuni-lang/nuni", ""),
];

/// All of them, each under its name.
pub fn text() -> String {
    let mut out = String::from("If you give others a program made with nuni, give them the notices of what is in it.\n");
    for (name, about, licence) in PARTS {
        let line = "=".repeat(name.chars().count());
        out += &format!("\n\n{name}\n{line}\n\n{about}\n");
        if !licence.is_empty() {
            out += &format!("\n{}\n", licence.trim());
        }
    }
    out
}
