# zlib-ng 2.3.3

The files here are from the official [release](https://github.com/zlib-ng/zlib-ng/archive/refs/tags/2.3.3.tar.gz): what its streams
need, for x86-64 up to AVX2 and in plain C, and the licence. The SHA-256 digest of the archive, which is also Homebrew's:

    f9c65aa9c852eb8255b636fd9f07ce1c406f061ec19a2e7d508b318ca0c907d1

They are unchanged. `zlib-ng.h`, `zconf-ng.h` and `zlib_name_mangling-ng.h` are not in the archive: its `cmake` makes them, with
`-DWITH_GZFILEOP=OFF`. The options it is compiled with are in `crates/nuni/src/toolchain/vendored.rs`.

`Compress` takes the streams of gzip, zlib and deflate from it.
