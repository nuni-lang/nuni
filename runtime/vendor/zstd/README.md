# zstd 1.6.0

`zstd.c` is made from the official [release](https://github.com/facebook/zstd/releases/download/v1.6.0/zstd-1.6.0.tar.gz) by its
own script: in `build/single_file_libs`,

    python3 combine.py -r ../../lib -x legacy/zstd_legacy.h -o zstd.c zstd-in.c

The headers and the licence are unchanged. The SHA-256 digest of the archive, which is also
[beside it](https://github.com/facebook/zstd/releases/download/v1.6.0/zstd-1.6.0.tar.gz.sha256):

    2ba599ae2a257976278e7e71e998433a387bfd18aa7b78678229fd5d84f5e9b8
