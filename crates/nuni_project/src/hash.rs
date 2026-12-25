//! SHA-256 (FIPS 180-4), and of a package.

use std::path::{Path, PathBuf};

/// The hash of what the compiler reads of the package in `dir`: its manifest and its sources, by
/// their names.
pub fn package(dir: &Path) -> std::io::Result<String> {
    let mut files: Vec<PathBuf> = vec![dir.join(crate::manifest::FILE)];
    let mut sources = Vec::new();
    crate::walk(&dir.join("src"), &mut sources)?;
    sources.sort();
    files.append(&mut sources);
    let mut all = Vec::new();
    for file in files {
        let text = std::fs::read(&file)?;
        let name = file.strip_prefix(dir).expect("in it").as_os_str().as_encoded_bytes();
        for part in [name, &text] {
            all.extend((part.len() as u64).to_be_bytes());
            all.extend(part);
        }
    }
    Ok(sha256(&all))
}

/// The first 32 bits of the fractional parts of the `root`th roots of the first `N` primes.
fn roots<const N: usize>(root: f64) -> [u32; N] {
    let prime = |p: &u32| (2..*p).take_while(|d| d * d <= *p).all(|d| !p.is_multiple_of(d));
    // A double has 52 bits: enough for the 9 before the point and these.
    let part = |p: u32| {
        let r = f64::from(p).powf(1.0 / root);
        ((r - r.floor()) * 4_294_967_296.0) as u32
    };
    let mut primes = (2..).filter(prime);
    std::array::from_fn(|_| part(primes.next().expect("there is no last one")))
}

/// SHA-256 of `data`, in hexadecimal.
pub fn sha256(data: &[u8]) -> String {
    let k: [u32; 64] = roots(3.0);
    let mut h: [u32; 8] = roots(2.0);
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend((data.len() as u64 * 8).to_be_bytes());
    for block in message.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (w, b) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *w = u32::from_be_bytes(*b);
        }
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let choice = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = [s1, choice, k[i], w[i]].iter().fold(v[7], |a, &b| a.wrapping_add(b));
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let most = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            v.rotate_right(1);
            v[4] = v[4].wrapping_add(t1);
            v[0] = t1.wrapping_add(s0).wrapping_add(most);
        }
        h.iter_mut().zip(v).for_each(|(h, v)| *h = h.wrapping_add(v));
    }
    h.iter().map(|w| format!("{w:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standards_examples() {
        for (text, hash) in [
            ("", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            ("abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ] {
            assert_eq!(sha256(text.as_bytes()), hash, "{text}");
        }
        // Every length around a block's end.
        let long = sha256(&[b'a'; 1_000_000]);
        assert_eq!(long, "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
        assert_eq!(
            sha256(&[b'a'; 55]),
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"
        );
        assert_eq!(
            sha256(&[b'a'; 56]),
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
        assert_eq!(
            sha256(&[b'a'; 64]),
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"
        );
    }
}
