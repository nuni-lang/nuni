# Monocypher 4.0.3

The files here are unchanged from the official [archive](https://monocypher.org/download/monocypher-4.0.3.tar.gz): `src/monocypher.c`
and its header, and the licence. Before extracting them, compare the SHA-512 digest of the archive with the one
[beside it](https://monocypher.org/download/monocypher-4.0.3.tar.gz.sha512).

    40904ada5c7ee4f7741733e38b69a30a4b0561cbffba5ffe7c2dce16136d5402
    51ec0d9056ff606510d3b5b708fb8a40db7e0870d4a0b2dc17ba2bfb880f8965

`Crypto` takes Argon2 from it. It also has what later parts of `Crypto` need: ChaCha20-Poly1305, and in
`src/optional` Ed25519.
