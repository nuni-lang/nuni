//! C libraries as objects to link (`runtime/vendor`): each is compiled once for a C compiler and a
//! profile, and kept in the user's cache.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use nuni_c::{CRYPTO_MARK, DEFLATE_MARK, SQLITE_MARK, TLS_MARK, Uses, ZSTD_MARK};

use super::{CompileError, Profile, cache, run_cc};

/// How many files are compiled at a time.
const JOBS: usize = 4;

/// One of them.
struct Library {
    name: &'static str,
    /// What a person knows it by.
    title: &'static str,
    /// What it is made of, by name. Each `.c` gives an object.
    files: &'static [(&'static str, &'static str)],
    options: &'static [&'static str],
    /// More for one of them, by its name.
    more: fn(&str) -> &'static [&'static str],
}

fn no_more(_: &str) -> &'static [&'static str] {
    &[]
}

/// The files of a directory of `runtime/vendor`.
macro_rules! files {
    ($dir:literal: $($name:literal),+) => {
        &[$(($name, include_str!(concat!("../../../../runtime/vendor/", $dir, "/", $name)))),+]
    };
}

/// A connection is of one thread, a text in double quotes is no string, and what no program here
/// can reach is left out.
const SQLITE: Library = Library {
    name: "sqlite",
    title: "SQLite",
    files: files!("sqlite": "sqlite3.c", "sqlite3.h"),
    options: &[
        "-DSQLITE_THREADSAFE=2",
        "-DSQLITE_DQS=0",
        "-DSQLITE_OMIT_LOAD_EXTENSION",
        "-DSQLITE_OMIT_DEPRECATED",
        "-DSQLITE_OMIT_SHARED_CACHE",
        "-DSQLITE_DEFAULT_MEMSTATUS=0",
        "-DSQLITE_DEFAULT_FOREIGN_KEYS=1",
        "-DSQLITE_ENABLE_FTS5",
    ],
    more: no_more,
};

const MONOCYPHER: Library = Library {
    name: "monocypher",
    title: "Monocypher",
    files: files!("monocypher": "monocypher.c", "monocypher.h"),
    options: &[],
    more: no_more,
};

/// It finds what the processor has by itself.
const LIBDEFLATE: Library = Library {
    name: "libdeflate",
    title: "libdeflate",
    files: files!("libdeflate": "common_defs.h", "lib/adler32.c", "lib/arm/adler32_impl.h", "lib/arm/cpu_features.c", "lib/arm/cpu_features.h", "lib/arm/crc32_impl.h", "lib/arm/crc32_pmull_helpers.h", "lib/arm/crc32_pmull_wide.h", "lib/arm/matchfinder_impl.h", "lib/bt_matchfinder.h", "lib/cpu_features_common.h", "lib/crc32.c", "lib/crc32_multipliers.h", "lib/crc32_tables.h", "lib/decompress_template.h", "lib/deflate_compress.c", "lib/deflate_compress.h", "lib/deflate_constants.h", "lib/deflate_decompress.c", "lib/gzip_compress.c", "lib/gzip_constants.h", "lib/gzip_decompress.c", "lib/hc_matchfinder.h", "lib/ht_matchfinder.h", "lib/lib_common.h", "lib/matchfinder_common.h", "lib/utils.c", "lib/x86/adler32_impl.h", "lib/x86/adler32_template.h", "lib/x86/cpu_features.c", "lib/x86/cpu_features.h", "lib/x86/crc32_impl.h", "lib/x86/crc32_pclmul_template.h", "lib/x86/decompress_impl.h", "lib/x86/matchfinder_impl.h", "lib/zlib_compress.c", "lib/zlib_constants.h", "lib/zlib_decompress.c", "libdeflate.h"),
    // ARM's part asks the system with a name that plain C11 hides.
    options: &["-ffunction-sections", "-D_GNU_SOURCE"],
    more: no_more,
};

/// Set up as its own build does.
const ZLIB_NG: Library = Library {
    name: "zlib-ng",
    title: "zlib-ng",
    files: files!("zlib-ng": "adler32.c", "adler32_p.h", "arch/generic/adler32_c.c", "arch/generic/adler32_fold_c.c", "arch/generic/chunk_128bit_perm_idx_lut.h", "arch/generic/chunk_256bit_perm_idx_lut.h", "arch/generic/chunk_permute_table.h", "arch/generic/chunkset_c.c", "arch/generic/compare256_c.c", "arch/generic/compare256_p.h", "arch/generic/crc32_braid_c.c", "arch/generic/crc32_fold_c.c", "arch/generic/generic_functions.h", "arch/generic/slide_hash_c.c", "arch/x86/adler32_avx2.c", "arch/x86/adler32_avx2_p.h", "arch/x86/adler32_sse42.c", "arch/x86/adler32_ssse3.c", "arch/x86/adler32_ssse3_p.h", "arch/x86/chunkset_avx2.c", "arch/x86/chunkset_sse2.c", "arch/x86/chunkset_ssse3.c", "arch/x86/compare256_avx2.c", "arch/x86/compare256_sse2.c", "arch/x86/crc32_fold_pclmulqdq_tpl.h", "arch/x86/crc32_pclmulqdq.c", "arch/x86/crc32_pclmulqdq_tpl.h", "arch/x86/slide_hash_avx2.c", "arch/x86/slide_hash_sse2.c", "arch/x86/x86_features.c", "arch/x86/x86_features.h", "arch/x86/x86_functions.h", "arch/x86/x86_intrins.h", "arch_functions.h", "chunkset_tpl.h", "compare256_rle.h", "cpu_features.c", "cpu_features.h", "crc32.c", "crc32.h", "crc32_braid_comb.c", "crc32_braid_comb_p.h", "crc32_braid_p.h", "crc32_braid_tbl.h", "deflate.c", "deflate.h", "deflate_fast.c", "deflate_huff.c", "deflate_medium.c", "deflate_p.h", "deflate_quick.c", "deflate_rle.c", "deflate_slow.c", "deflate_stored.c", "fallback_builtins.h", "functable.c", "functable.h", "inffast_tpl.h", "inffixed_tbl.h", "inflate.c", "inflate.h", "inflate_p.h", "inftrees.c", "inftrees.h", "insert_string.c", "insert_string_roll.c", "insert_string_tpl.h", "match_tpl.h", "trees.c", "trees.h", "trees_emit.h", "trees_tbl.h", "zbuild.h", "zconf-ng.h", "zendian.h", "zlib-ng.h", "zlib_name_mangling-ng.h", "zmemory.h", "zutil.c", "zutil.h", "zutil_p.h"),
    options: &[
        "-ffunction-sections",
        "-DHAVE_ATTRIBUTE_ALIGNED",
        "-DHAVE_BUILTIN_ASSUME_ALIGNED",
        "-DHAVE_BUILTIN_CTZ",
        "-DHAVE_BUILTIN_CTZLL",
        "-DHAVE_VISIBILITY_HIDDEN",
        "-DHAVE_VISIBILITY_INTERNAL",
        "-DWITH_ALL_FALLBACKS",
        "-DWITH_OPTIM",
        "-DWITHOUT_CHORBA",
        "-DWITHOUT_CHORBA_SSE",
        "-DZLIBNG_NATIVE_API",
        #[cfg(target_arch = "x86_64")]
        "-DHAVE_CPUID_GNU",
        #[cfg(target_arch = "x86_64")]
        "-DX86_FEATURES",
        #[cfg(target_arch = "x86_64")]
        "-DX86_HAVE_XSAVE_INTRIN",
        #[cfg(target_arch = "x86_64")]
        "-DX86_SSE2",
        #[cfg(target_arch = "x86_64")]
        "-DX86_SSSE3",
        #[cfg(target_arch = "x86_64")]
        "-DX86_SSE41",
        #[cfg(target_arch = "x86_64")]
        "-DX86_SSE42",
        #[cfg(target_arch = "x86_64")]
        "-DX86_PCLMULQDQ_CRC",
        #[cfg(target_arch = "x86_64")]
        "-DX86_AVX2",
    ],
    more: |name| match name {
        _ if !cfg!(target_arch = "x86_64") => &[],
        "arch/x86/x86_features.c" => &["-mxsave"],
        "arch/x86/crc32_pclmulqdq.c" => &["-msse4.2", "-mpclmul"],
        _ if name.ends_with("_ssse3.c") => &["-mssse3"],
        _ if name.ends_with("_sse42.c") => &["-msse4.2"],
        _ if name.ends_with("_avx2.c") => &["-mavx2", "-mbmi2"],
        _ => &[],
    },
};

const ZSTD: Library = Library {
    name: "zstd",
    title: "zstd",
    files: files!("zstd": "zstd.c", "zstd.h", "zstd_errors.h"),
    options: &["-ffunction-sections"],
    more: no_more,
};

/// What a program is compiled and linked with besides the runtime.
#[derive(Default)]
pub(super) struct Linked {
    /// Where the headers are.
    pub includes: Vec<OsString>,
    pub objects: Vec<OsString>,
}

/// The libraries `uses` needs, built first if this is their first use. `beside` is a place for them
/// if there is no cache to write to.
pub(super) fn linked(uses: Uses, profile: Profile, beside: &Path) -> Result<Linked, CompileError> {
    let mut linked = Linked::default();
    let libraries = [
        (uses.sqlite, &SQLITE),
        (uses.crypto, &MONOCYPHER),
        (uses.deflate, &LIBDEFLATE),
        (uses.deflate, &ZLIB_NG),
        (uses.zstd, &ZSTD),
    ];
    // At the same time, as the first use of some takes long.
    let built = std::thread::scope(|scope| {
        let builds = libraries.iter().filter(|(used, _)| *used);
        let builds: Vec<_> = builds
            .map(|&(_, library)| (library, scope.spawn(move || built(library, profile, beside))))
            .collect();
        let built = builds
            .into_iter()
            .map(|(library, build)| Ok((library, build.join().expect("a build")?)));
        built.collect::<Result<Vec<_>, CompileError>>()
    })?;
    for (library, dir) in built {
        linked.objects.extend(objects(library).map(|name| dir.join(name).into()));
        linked.includes.extend(["-I".into(), dir.into()]);
    }
    if uses.deflate || uses.zstd {
        // Much of them is for what no program here can ask for.
        linked.objects.push("-Wl,--gc-sections".into());
    }
    if uses.tls {
        // The system's.
        linked.objects.extend(["-lssl".into(), "-lcrypto".into()]);
    }
    Ok(linked)
}

/// What a program in C starts with says which it needs.
pub(super) fn uses_of(c: &str) -> Uses {
    let marks = || c.split_inclusive('\n').take_while(|line| line.starts_with("#define "));
    Uses {
        sqlite: marks().any(|line| line == SQLITE_MARK),
        crypto: marks().any(|line| line == CRYPTO_MARK),
        tls: marks().any(|line| line == TLS_MARK),
        deflate: marks().any(|line| line == DEFLATE_MARK),
        zstd: marks().any(|line| line == ZSTD_MARK),
        ..Uses::default()
    }
}

/// The names of its objects, without those for another processor.
fn objects(library: &Library) -> impl Iterator<Item = String> {
    let here = |name: &str| cfg!(target_arch = "x86_64") || !name.starts_with("arch/x86/");
    let sources = library.files.iter().filter(move |(name, _)| here(name));
    sources.filter_map(|(name, _)| Some(format!("{}.o", name.strip_suffix(".c")?)))
}

/// The directory with its headers and objects.
fn built(library: &Library, profile: Profile, beside: &Path) -> Result<PathBuf, CompileError> {
    // A development build is not about the library: it takes the same as others.
    let profile = if profile == Profile::Development { Profile::Normal } else { profile };
    let more: Vec<_> = library.files.iter().map(|(name, _)| (library.more)(name)).collect();
    let name = cache::name(library.name, profile, (library.files, library.options, more))?;
    let last = objects(library).last().expect("a source");
    cache::kept(&name, &last, beside, |dir| {
        cache::notice(library.title);
        for (name, text) in library.files {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().expect("a directory"))
                .map_err(CompileError::Io)?;
            std::fs::write(path, text).map_err(CompileError::Io)?;
        }
        // Some have many files, and one is large.
        let next = AtomicUsize::new(0);
        let all: Vec<String> = objects(library).collect();
        let work = || {
            while let Some(object) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                compiled(library, profile, dir, object)?;
            }
            Ok(())
        };
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..all.len().min(JOBS)).map(|_| scope.spawn(work)).collect();
            workers.into_iter().try_for_each(|worker| worker.join().expect("a worker"))
        })?;
        Ok(())
    })
}

/// Compiles the source of `object`, both in `dir`.
fn compiled(
    library: &Library,
    profile: Profile,
    dir: &Path,
    object: &str,
) -> Result<(), CompileError> {
    let source = dir.join(object).with_extension("c");
    let mut args: Vec<OsString> = library.options.iter().map(OsString::from).collect();
    args.extend((library.more)(&object.replace(".o", ".c")).iter().map(OsString::from));
    args.extend([
        "-I".into(),
        dir.into(),
        "-w".into(),
        "-c".into(),
        "-o".into(),
        dir.join(object).into(),
        (&source).into(),
    ]);
    run_cc(profile, &args)?;
    std::fs::remove_file(&source).map_err(CompileError::Io)
}
