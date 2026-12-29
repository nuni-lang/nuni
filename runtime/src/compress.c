/* Compressed data, for `Compress`: whole, or as a stream in pieces of at most NUNI_CHUNK bytes.
 *
 * gzip (2), zlib (1) and deflate (0) are libdeflate's if whole and zlib-ng's in a stream, zstd (3) is its own library's.
 * A program has those of its formats: NUNI_DEFLATE, NUNI_ZSTD. */

#ifdef NUNI_DEFLATE
#include "libdeflate.h"
#include "zlib-ng.h"
#endif
#ifdef NUNI_ZSTD
#define ZSTD_STATIC_LINKING_ONLY
#include "zstd.h"
#endif

enum { NUNI_ZLIB_FORMAT = 1, NUNI_GZIP_FORMAT = 2, NUNI_ZSTD_FORMAT = 3 };

/* Why something could not be decompressed. */
enum { NUNI_DAMAGED = 1, NUNI_CUT_SHORT = 2, NUNI_TOO_LARGE = 3 };

/* What a thread keeps to compress with: making it takes longer than a short text does. */
typedef struct {
    int64_t problem;
#ifdef NUNI_DEFLATE
    struct libdeflate_compressor *deflate;
    struct libdeflate_decompressor *inflate;
#endif
#ifdef NUNI_ZSTD
    struct ZSTD_CCtx_s *zstd;
    struct ZSTD_DCtx_s *unzstd;
#endif
} nuni_presses;

static pthread_once_t nuni_presses_once = PTHREAD_ONCE_INIT;
static pthread_key_t nuni_presses_key;

static void nuni_presses_free(void *kept) {
    nuni_presses *p = kept;
#ifdef NUNI_DEFLATE
    libdeflate_free_compressor(p->deflate);
    libdeflate_free_decompressor(p->inflate);
#endif
#ifdef NUNI_ZSTD
    ZSTD_freeCCtx(p->zstd);
    ZSTD_freeDCtx(p->unzstd);
#endif
    free(p);
}

static void nuni_presses_begin(void) { pthread_key_create(&nuni_presses_key, nuni_presses_free); }

static nuni_presses *nuni_presses_here(void) {
    pthread_once(&nuni_presses_once, nuni_presses_begin);
    nuni_presses *p = pthread_getspecific(nuni_presses_key);
    if (p == NULL) {
        p = nuni_need(calloc(1, sizeof *p));
        pthread_setspecific(nuni_presses_key, p);
    }
    return p;
}

/* Why the last could not be decompressed; 0 if it could. */
static int64_t nuni_pack_problem(int64_t unused) {
    (void)unused;
    return nuni_presses_here()->problem;
}

/* The first `size` bytes of string `s`, which is new. */
static nuni_w nuni_pack_cut(nuni_w s, size_t size) {
    size_t had = (size_t)NUNI_F(s)[0];
    if (size == had) return s;
    if (size < had / 2) {
        nuni_w less = nuni_str_of((const char *)(NUNI_F(s) + 1), (int64_t)size);
        nuni_drop(s);
        return less;
    }
    if (NUNI_LARGE(NUNI_H(s))) s = nuni_resize_buffer(s, 16 + ((size + 7) & ~(size_t)7));
    NUNI_F(s)[0] = (nuni_w)size;
    return s;
}

/* A stream's state. */
typedef struct {
    uint8_t format, packs;
    /* In the middle of what is one compressed text of maybe several, one after the other; whether there was a whole one. */
    uint8_t inside, whole;
    /* See nuni_pack_at. */
    int64_t at;
#ifdef NUNI_DEFLATE
    struct zng_stream_s z;
#endif
#ifdef NUNI_ZSTD
    struct ZSTD_CCtx_s *zstd;
    struct ZSTD_DCtx_s *unzstd;
#endif
} nuni_packer;

static nuni_packer *nuni_packer_new(int64_t format, int64_t packs) {
    nuni_packer *p = nuni_need(calloc(1, sizeof *p));
    p->format = (uint8_t)format;
    p->packs = (uint8_t)packs;
    int made = 0;
#ifdef NUNI_ZSTD
    if (format == NUNI_ZSTD_FORMAT) {
        made = packs ? (p->zstd = ZSTD_createCCtx()) != NULL : (p->unzstd = ZSTD_createDCtx()) != NULL;
    }
#endif
#ifdef NUNI_DEFLATE
    if (format != NUNI_ZSTD_FORMAT) {
        int bits = format == NUNI_GZIP_FORMAT ? 31 : format == NUNI_ZLIB_FORMAT ? 15 : -15;
        made = (packs ? zng_deflateInit2(&p->z, 6, Z_DEFLATED, bits, 8, Z_DEFAULT_STRATEGY) : zng_inflateInit2(&p->z, bits)) == Z_OK;
    }
#endif
    if (!made) nuni_need(NULL);
    return p;
}

static int64_t nuni_pack_close(int64_t packer) {
    nuni_packer *p = (nuni_packer *)(intptr_t)packer;
#ifdef NUNI_ZSTD
    ZSTD_freeCCtx(p->zstd);
    ZSTD_freeDCtx(p->unzstd);
#endif
#ifdef NUNI_DEFLATE
    if (p->format != NUNI_ZSTD_FORMAT) {
        if (p->packs) zng_deflateEnd(&p->z);
        else zng_inflateEnd(&p->z);
    }
#endif
    free(p);
    return 0;
}

/* Reads from `in` on and writes to `out`, until one of them is at its end: 0 if that is damaged. After the last of the
 * input `ends` is 1. Each counts what it did. */
static int nuni_pack_some(nuni_packer *p, const uint8_t *in, size_t size, size_t *used, uint8_t *out, size_t room, size_t *made, int ends) {
#ifdef NUNI_ZSTD
    if (p->format == NUNI_ZSTD_FORMAT) {
        ZSTD_inBuffer from = {in, size, 0};
        ZSTD_outBuffer to = {out, room, 0};
        int fine = 1;
        while (to.pos < room && (from.pos < size || (p->packs && ends && !p->whole))) {
            size_t left = p->packs ? ZSTD_compressStream2(p->zstd, &to, &from, ends ? ZSTD_e_end : ZSTD_e_continue)
                                   : ZSTD_decompressStream(p->unzstd, &to, &from);
            if (ZSTD_isError(left)) {
                fine = 0;
                break;
            }
            if (!p->packs) p->inside = left != 0;
            if (left == 0 && (ends || !p->packs)) p->whole = 1;
        }
        /* What it still holds, if there was no room for it. */
        if (fine && !p->packs && p->inside && to.pos < room && from.pos == size) {
            size_t left = ZSTD_decompressStream(p->unzstd, &to, &from);
            if (ZSTD_isError(left)) fine = 0;
            else if (left == 0) p->inside = 0, p->whole = 1;
        }
        *used = from.pos;
        *made = to.pos;
        return fine;
    }
#endif
#ifdef NUNI_DEFLATE
    zng_stream *z = &p->z;
    z->next_in = in;
    z->next_out = out;
    size_t left = size, space = room;
    int fine = 1;
    for (;;) {
        /* It counts in 32 bits. */
        uint32_t give = left > 1 << 30 ? 1 << 30 : (uint32_t)left, take = space > 1 << 30 ? 1 << 30 : (uint32_t)space;
        int result;
        if (space == 0) break;
        z->avail_in = give;
        z->avail_out = take;
        if (p->packs) {
            if (p->whole || (left == 0 && !ends)) break;
            result = zng_deflate(z, ends && give == left ? Z_FINISH : Z_NO_FLUSH);
            if (result == Z_STREAM_END) p->whole = 1;
        } else {
            if (!p->inside) {
                if (left == 0) break;
                /* Only gzip's may follow one another. */
                if (p->whole && (p->format != NUNI_GZIP_FORMAT || zng_inflateReset(z) != Z_OK)) {
                    fine = 0;
                    break;
                }
                p->inside = 1;
            }
            result = zng_inflate(z, Z_NO_FLUSH);
            if (result == Z_STREAM_END) p->inside = 0, p->whole = 1;
        }
        left -= give - z->avail_in;
        space -= take - z->avail_out;
        if (result == Z_BUF_ERROR) break;
        if (result != Z_OK && result != Z_STREAM_END) {
            fine = 0;
            break;
        }
        if (!p->packs && p->inside && left == 0 && space > 0) break;
    }
    *used = size - left;
    *made = room - space;
    return fine;
#endif
}

/* The next of a stream's output for `text` from byte `from` on. With `ends`, nothing comes after it. */
static nuni_w nuni_pack_step(int64_t packer, nuni_w text, int64_t from, int64_t ends) {
    nuni_packer *p = (nuni_packer *)(intptr_t)packer;
    size_t size = (size_t)(nuni_str_len(text) - from), used = 0, made = 0;
    /* Little is written aside first, not to take a chunk's memory for it. */
    int little = size < 2048;
    char *out = nuni_input;
    nuni_w result = little ? 0 : nuni_str_new(NUNI_CHUNK, &out);
    int fine = nuni_pack_some(p, (const uint8_t *)nuni_str_bytes(text) + from, size, &used, (uint8_t *)out, NUNI_CHUNK, &made, ends != 0);
    if (!fine) p->at = -1 - NUNI_DAMAGED;
    else if (made == NUNI_CHUNK && !(p->packs && ends && p->whole)) p->at = from + (int64_t)used;
    else if (ends && !p->packs && (p->inside || !p->whole)) p->at = -1 - NUNI_CUT_SHORT;
    else p->at = -1;
    return little ? nuni_str_of(out, (int64_t)made) : nuni_pack_cut(result, made);
}

/* Where to go on in the same text; -1 if it is done, or less if something is wrong with it. */
static int64_t nuni_pack_at(int64_t packer) { return ((nuni_packer *)(intptr_t)packer)->at; }

/* Why `text` cannot be decompressed to at most `most` bytes, which failed. The libraries for whole ones do not say, or say
 * something else: for one that is cut short they go on with zeros, and that may give more than there is room for. */
static int64_t nuni_pack_why(int64_t format, size_t most, nuni_w text) {
    nuni_packer *p = nuni_packer_new(format, 0);
    const uint8_t *in = (const uint8_t *)nuni_str_bytes(text);
    size_t size = (size_t)nuni_str_len(text), used, made, all = 0;
    int fine;
    do {
        fine = nuni_pack_some(p, in, size, &used, (uint8_t *)nuni_input, NUNI_CHUNK, &made, 0);
        in += used;
        size -= used;
        all += made;
    } while (fine && made == NUNI_CHUNK && all <= most);
    int64_t why = all > most ? NUNI_TOO_LARGE : !fine ? NUNI_DAMAGED : p->inside || !p->whole ? NUNI_CUT_SHORT : NUNI_DAMAGED;
    nuni_pack_close((int64_t)(intptr_t)p);
    return why;
}

#ifdef NUNI_DEFLATE
static int64_t nuni_deflate_open(int64_t format, int64_t packs) { return (int64_t)(intptr_t)nuni_packer_new(format, packs); }

/* The CRC-32 of a ZIP, going on from that of what came before. */
static int64_t nuni_crc32(int64_t before, nuni_w text) {
    return libdeflate_crc32((uint32_t)before, nuni_str_bytes(text), (size_t)nuni_str_len(text));
}

static nuni_w nuni_deflate_whole(int64_t format, nuni_w text) {
    nuni_presses *with = nuni_presses_here();
    if (with->deflate == NULL) with->deflate = nuni_need(libdeflate_alloc_compressor(6));
    size_t size = (size_t)nuni_str_len(text);
    size_t room = format == NUNI_GZIP_FORMAT   ? libdeflate_gzip_compress_bound(with->deflate, size)
                  : format == NUNI_ZLIB_FORMAT ? libdeflate_zlib_compress_bound(with->deflate, size)
                                               : libdeflate_deflate_compress_bound(with->deflate, size);
    const char *in = nuni_str_bytes(text);
    char *out;
    nuni_w result = nuni_str_new((int64_t)room, &out);
    size_t made = format == NUNI_GZIP_FORMAT   ? libdeflate_gzip_compress(with->deflate, in, size, out, room)
                  : format == NUNI_ZLIB_FORMAT ? libdeflate_zlib_compress(with->deflate, in, size, out, room)
                                               : libdeflate_deflate_compress(with->deflate, in, size, out, room);
    if (made == 0) nuni_internal("deflate");
    return nuni_pack_cut(result, made);
}

static nuni_w nuni_inflate_whole(int64_t format, int64_t limit, nuni_w text) {
    nuni_presses *with = nuni_presses_here();
    if (with->inflate == NULL) with->inflate = nuni_need(libdeflate_alloc_decompressor());
    const uint8_t *in = (const uint8_t *)nuni_str_bytes(text);
    size_t size = (size_t)nuni_str_len(text), most = limit < 0 ? 0 : (size_t)limit;
    /* A byte gives at most 1032. gzip ends with its size, unless that is a lie or of the last of several. */
    size_t room = 4 * size + 64, largest = size > most / 1032 ? most : 1032 * size;
    if (format == NUNI_GZIP_FORMAT && size >= 18) {
        uint32_t said;
        memcpy(&said, in + size - 4, 4);
        room = said;
    }
    for (;;) {
        if (room > largest) room = largest;
        char *out;
        nuni_w result = nuni_str_new((int64_t)room, &out);
        size_t used = 0, made = 0;
        enum libdeflate_result how;
        do {
            size_t read = 0, wrote = 0;
            how = format == NUNI_GZIP_FORMAT ? libdeflate_gzip_decompress_ex(with->inflate, in + used, size - used, out + made, room - made, &read, &wrote)
                  : format == NUNI_ZLIB_FORMAT ? libdeflate_zlib_decompress_ex(with->inflate, in, size, out, room, &read, &wrote)
                                               : libdeflate_deflate_decompress_ex(with->inflate, in, size, out, room, &read, &wrote);
            if (how == LIBDEFLATE_SUCCESS) used += read, made += wrote;
        } while (how == LIBDEFLATE_SUCCESS && used < size && format == NUNI_GZIP_FORMAT);
        if (how == LIBDEFLATE_SUCCESS && used == size) {
            with->problem = 0;
            return nuni_pack_cut(result, made);
        }
        nuni_drop(result);
        if (how != LIBDEFLATE_INSUFFICIENT_SPACE || room == largest) {
            with->problem = nuni_pack_why(format, most, text);
            return nuni_no_text();
        }
        room = room > largest / 4 ? largest : 4 * room + 64;
    }
}
#endif

#ifdef NUNI_ZSTD
static int64_t nuni_zstd_open(int64_t packs) { return (int64_t)(intptr_t)nuni_packer_new(NUNI_ZSTD_FORMAT, packs); }

static nuni_w nuni_zstd_whole(nuni_w text) {
    nuni_presses *with = nuni_presses_here();
    if (with->zstd == NULL) with->zstd = nuni_need(ZSTD_createCCtx());
    size_t size = (size_t)nuni_str_len(text), room = ZSTD_compressBound(size);
    char *out;
    nuni_w result = nuni_str_new((int64_t)room, &out);
    size_t made = ZSTD_compressCCtx(with->zstd, out, room, nuni_str_bytes(text), size, ZSTD_CLEVEL_DEFAULT);
    if (ZSTD_isError(made)) nuni_internal("zstd");
    return nuni_pack_cut(result, made);
}

static nuni_w nuni_unzstd_whole(int64_t limit, nuni_w text) {
    nuni_presses *with = nuni_presses_here();
    if (with->unzstd == NULL) with->unzstd = nuni_need(ZSTD_createDCtx());
    const char *in = nuni_str_bytes(text);
    size_t size = (size_t)nuni_str_len(text), most = limit < 0 ? 0 : (size_t)limit;
    /* No more than its blocks can hold; an error if they are not whole. */
    unsigned long long bound = size ? ZSTD_decompressBound(in, size) : ZSTD_CONTENTSIZE_ERROR;
    if (bound == ZSTD_CONTENTSIZE_ERROR) {
        with->problem = nuni_pack_why(NUNI_ZSTD_FORMAT, most, text);
        return nuni_no_text();
    }
    size_t room = bound < most ? (size_t)bound : most;
    char *out;
    nuni_w result = nuni_str_new((int64_t)room, &out);
    size_t made = ZSTD_decompressDCtx(with->unzstd, out, room, in, size);
    with->problem = 0;
    if (!ZSTD_isError(made)) return nuni_pack_cut(result, made);
    nuni_drop(result);
    with->problem = nuni_pack_why(NUNI_ZSTD_FORMAT, most, text);
    return nuni_no_text();
}
#endif
