/* Where a program stopped: the functions of the program that were being called, as `  in Main.half` and so on. The unwinder of gcc
 * walks the stack, and the symbols of the program's own file say what is there. Without those (`strip`), nothing is said. */

#define NUNI_FRAMES 64 /* looked at, */
#define NUNI_PLACES 8  /* and told */

typedef struct {
    uintptr_t at[NUNI_FRAMES];
    int count;
} nuni_frames;

static _Unwind_Reason_Code nuni_frame(struct _Unwind_Context *context, void *arg) {
    nuni_frames *f = arg;
    int before = 0;
    uintptr_t ip = _Unwind_GetIPInfo(context, &before);
    if (ip == 0 || f->count == NUNI_FRAMES) return _URC_END_OF_STACK;
    /* A return address may be the first byte of the next function. */
    f->at[f->count++] = before ? ip : ip - 1;
    return _URC_NO_REASON;
}

extern const char __ehdr_start[] __attribute__((visibility("hidden")));

/* The name of the program's function at `at`, `nu_f7$Main$half.cold` as `Main.half`, in `n` bytes; its length, 0 if it is another. */
static size_t nuni_name_at(uintptr_t at, const char *file, const Elf64_Shdr *symbols, const char *texts, char *to, size_t n) {
    const Elf64_Sym *s = (const Elf64_Sym *)(file + symbols->sh_offset);
    for (size_t i = 0; i < symbols->sh_size / sizeof *s; i++) {
        if (ELF64_ST_TYPE(s[i].st_info) != STT_FUNC || at < s[i].st_value || at - s[i].st_value >= s[i].st_size) continue;
        const char *name = texts + s[i].st_name;
        if (strncmp(name, "nu_", 3) != 0 || (name = strchr(name, '$')) == NULL) return 0;
        size_t k = 0;
        for (name++; *name && *name != '.' && k < n; name++) to[k++] = *name == '$' ? '.' : *name;
        return k;
    }
    return 0;
}

static void nuni_say_where(void) {
    nuni_frames frames = {.count = 0};
    _Unwind_Backtrace(nuni_frame, &frames);
    int fd = open("/proc/self/exe", O_RDONLY | O_CLOEXEC);
    struct stat about;
    if (fd < 0 || fstat(fd, &about) != 0) return;
    const char *file = mmap(NULL, (size_t)about.st_size, PROT_READ, MAP_PRIVATE, fd, 0);
    if (file == MAP_FAILED) return;
    const Elf64_Ehdr *head = (const Elf64_Ehdr *)file;
    const Elf64_Shdr *all = (const Elf64_Shdr *)(file + head->e_shoff), *symbols = NULL;
    for (int i = 0; i < head->e_shnum; i++)
        if (all[i].sh_type == SHT_SYMTAB) symbols = all + i;
    if (symbols == NULL) return;
    /* What the file calls an address is this far from where it is. */
    const Elf64_Phdr *part = (const Elf64_Phdr *)(file + head->e_phoff);
    while (part->p_type != PT_LOAD) part++;
    uintptr_t base = (uintptr_t)__ehdr_start - part->p_vaddr;
    const char *texts = file + all[symbols->sh_link].sh_offset;
    char names[NUNI_PLACES][260], out[NUNI_PLACES * 270];
    size_t sizes[NUNI_PLACES], used = 0;
    for (int i = 0, told = 0; i < frames.count && told < NUNI_PLACES; i++) {
        char *name = names[told];
        size_t n = nuni_name_at(frames.at[i] - base, file, symbols, texts, name, sizeof names[0]);
        /* `Host` is a part of the library that no program sees. Functions that call each other are told once. */
        int known = n == 0 || (n > 5 && memcmp(name, "Host.", 5) == 0);
        for (int k = 0; k < told; k++) known |= n == sizes[k] && memcmp(name, names[k], n) == 0;
        if (known) continue;
        const char *how = told ? "  from " : "  in ";
        sizes[told++] = n;
        memcpy(out + used, how, strlen(how));
        used += strlen(how);
        memcpy(out + used, name, n);
        used += n;
        out[used++] = '\n';
    }
    nuni_write(2, out, used);
}
