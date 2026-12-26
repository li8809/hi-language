/* Hi 跨平台运行时垫片（标准库 / 工具使用）
 *
 * 标准库的 dir/env/io/toml/net 与工具 hip/HiIDE 原先借 system() 调用 POSIX
 * shell 工具（ls/find/cp/rm/mktemp/zip/sha256sum 等），Windows 原生不可用。
 * 本文件提供一组最小文件系统 / 环境变量 / 子进程 / SHA-256 接口，POSIX 与
 * Windows 同一套语义，由 hi / hic 在链接用户程序时自动附带（内嵌在编译器里）。
 *
 * 所有返回 char* 的函数均用 malloc 分配（调用方可 free_str）。
 */
#define _CRT_SECURE_NO_WARNINGS
#define _CRT_RAND_S
#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#include <direct.h>
#include <io.h>
#include <process.h>
#else
#include <dirent.h>
#include <limits.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <unistd.h>
#endif
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static char *shim_dup(const char *s);

#ifdef _WIN32
#include <wchar.h>
/* UTF-8 与 UTF-16 转换（malloc）：Hi 字符串为 UTF-8，Windows 宽字符 API 才能处理中文路径。
 * 先严格按 UTF-8 解析；若含非法 UTF-8 序列（如命令行 argv 带来的 ANSI/GBK 字节）再退回 CP_ACP。 */
static wchar_t *shim_u16_cp(UINT cp, DWORD flags, const char *s) {
    int n = MultiByteToWideChar(cp, flags, s, -1, NULL, 0);
    if (n <= 0) {
        return NULL;
    }
    wchar_t *w = (wchar_t *)malloc((size_t)n * sizeof(wchar_t));
    if (!w) {
        return NULL;
    }
    if (MultiByteToWideChar(cp, flags, s, -1, w, n) <= 0) {
        free(w);
        return NULL;
    }
    return w;
}

static wchar_t *shim_u16(const char *s) {
    if (!s) {
        return NULL;
    }
    wchar_t *w = shim_u16_cp(CP_UTF8, MB_ERR_INVALID_CHARS, s);
    if (w) {
        return w;
    }
    return shim_u16_cp(CP_ACP, 0, s);
}

static char *shim_u8(const wchar_t *w) {
    if (!w) {
        return shim_dup("");
    }
    int n = WideCharToMultiByte(CP_UTF8, 0, w, -1, NULL, 0, NULL, NULL);
    if (n <= 0) {
        return shim_dup("");
    }
    char *s = (char *)malloc((size_t)n);
    if (!s) {
        return shim_dup("");
    }
    if (WideCharToMultiByte(CP_UTF8, 0, w, -1, s, n, NULL, NULL) <= 0) {
        free(s);
        return shim_dup("");
    }
    return s;
}

static DWORD shim_attr(const char *p) {
    wchar_t *w = shim_u16(p);
    DWORD a = w ? GetFileAttributesW(w) : INVALID_FILE_ATTRIBUTES;
    free(w);
    return a;
}

static int shim_create_dir_w(const char *path) {
    wchar_t *w = shim_u16(path);
    int r = (w && CreateDirectoryW(w, NULL)) ? 0 : -1;
    free(w);
    return r;
}

static FILE *shim_fopen(const char *path, const char *mode) {
    wchar_t *wp = shim_u16(path);
    wchar_t *wm = shim_u16(mode);
    FILE *f = (wp && wm) ? _wfopen(wp, wm) : NULL;
    free(wp);
    free(wm);
    return f;
}
#else
static FILE *shim_fopen(const char *path, const char *mode) {
    return fopen(path, mode);
}
#endif

/* ---------- 基础工具 ---------- */

static char *shim_dup(const char *s) {
    if (!s) {
        s = "";
    }
    size_t n = strlen(s);
    char *p = (char *)malloc(n + 1);
    if (p) {
        memcpy(p, s, n + 1);
    }
    return p;
}

typedef struct {
    char *p;
    size_t n;
    size_t cap;
} shim_sb;

static void sb_init(shim_sb *b) {
    b->cap = 256;
    b->n = 0;
    b->p = (char *)malloc(b->cap);
    if (b->p) {
        b->p[0] = 0;
    }
}

static void sb_add(shim_sb *b, const char *s, size_t n) {
    if (!b->p) {
        return;
    }
    if (b->n + n + 1 > b->cap) {
        size_t nc = b->cap;
        while (nc < b->n + n + 1) {
            nc *= 2;
        }
        char *np = (char *)realloc(b->p, nc);
        if (!np) {
            return;
        }
        b->p = np;
        b->cap = nc;
    }
    memcpy(b->p + b->n, s, n);
    b->n += n;
    b->p[b->n] = 0;
}

static void sb_adds(shim_sb *b, const char *s) {
    sb_add(b, s, strlen(s));
}

static char *sb_take(shim_sb *b) {
    if (!b->p) {
        return shim_dup("");
    }
    return b->p;
}

#ifdef _WIN32
/* Windows 侧与 runtime/win32_compat.c 一致的 /tmp 映射（C:\tmp，可由 HI_WIN_TMP 覆盖），
 * 其余路径把 '/' 归一为 '\\' 方便 Win32 API 与 tar 等工具处理。 */
static const char *shim_path(const char *path, char *buf, size_t cap) {
    if (!path) {
        return "";
    }
    const char *base = NULL;
    const char *rest = NULL;
    size_t bl = 0;
    if ((path[0] == '/' || path[0] == '\\') && path[1] == 't' && path[2] == 'm' && path[3] == 'p' &&
        (path[4] == '/' || path[4] == '\\' || path[4] == 0)) {
        base = getenv("HI_WIN_TMP");
        if (!base || !*base) {
            base = "C:\\tmp";
        }
        rest = path + (path[4] ? 5 : 4);
        bl = strlen(base);
        if (bl + 2 + strlen(rest) >= cap) {
            return path;
        }
        memcpy(buf, base, bl);
        size_t n = bl;
        if (rest[0] && buf[n - 1] != '\\') {
            buf[n++] = '\\';
        }
        for (const char *p = rest; *p && n + 1 < cap; p++) {
            buf[n++] = (*p == '/') ? '\\' : *p;
        }
        buf[n] = 0;
        return buf;
    }
    size_t len = strlen(path);
    if (len + 1 > cap) {
        return path;
    }
    for (size_t i = 0; i <= len; i++) {
        buf[i] = (path[i] == '/') ? '\\' : path[i];
    }
    return buf;
}
#else
static const char *shim_path(const char *path, char *buf, size_t cap) {
    (void)buf;
    (void)cap;
    return path ? path : "";
}
#endif

/* 递归创建目录（类似 mkdir -p）。返回 0 成功。 */
static int shim_mkdir_p_raw(const char *path) {
    if (!path || !*path) {
        return -1;
    }
    char tmp[4096];
#ifdef _WIN32
    char mapped[4096];
    const char *p = shim_path(path, mapped, sizeof(mapped));
    size_t n = strlen(p);
    if (n == 0 || n + 1 > sizeof(tmp)) {
        return -1;
    }
    memcpy(tmp, p, n + 1);
    if (n >= 2 && tmp[n - 1] == '\\' && tmp[n - 2] != ':') {
        tmp[n - 1] = 0;
    }
    for (size_t i = 0; tmp[i]; i++) {
        if (tmp[i] == '/' || tmp[i] == '\\') {
            if (i == 0) {
                continue;
            }
            if (i == 2 && tmp[1] == ':') {
                continue;
            }
            char saved = tmp[i];
            tmp[i] = 0;
            shim_create_dir_w(tmp);
            tmp[i] = saved;
        }
    }
    if (shim_create_dir_w(tmp) == 0) {
        return 0;
    }
    DWORD attr = shim_attr(tmp);
    if (attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY)) {
        return 0;
    }
    return -1;
#else
    size_t n = strlen(path);
    if (n + 1 > sizeof(tmp)) {
        return -1;
    }
    memcpy(tmp, path, n + 1);
    while (n > 1 && tmp[n - 1] == '/') {
        tmp[--n] = 0;
    }
    for (size_t i = 1; tmp[i]; i++) {
        if (tmp[i] == '/') {
            tmp[i] = 0;
            if (mkdir(tmp, 0755) != 0) {
                struct stat st;
                if (stat(tmp, &st) != 0 || !S_ISDIR(st.st_mode)) {
                    tmp[i] = '/';
                    return -1;
                }
            }
            tmp[i] = '/';
        }
    }
    if (mkdir(tmp, 0755) != 0) {
        struct stat st;
        if (stat(tmp, &st) != 0 || !S_ISDIR(st.st_mode)) {
            return -1;
        }
    }
    return 0;
#endif
}

/* ---------- 环境与平台 ---------- */

int hi_shim_is_windows(void) {
#ifdef _WIN32
    return 1;
#else
    return 0;
#endif
}

char *hi_shim_env_get(const char *name) {
    if (!name || !*name) {
        return shim_dup("");
    }
#ifdef _WIN32
    wchar_t *wn = shim_u16(name);
    if (!wn) {
        return shim_dup("");
    }
    DWORD need = GetEnvironmentVariableW(wn, NULL, 0);
    if (need == 0) {
        free(wn);
        return shim_dup("");
    }
    wchar_t *wv = (wchar_t *)malloc((size_t)need * sizeof(wchar_t));
    if (!wv) {
        free(wn);
        return shim_dup("");
    }
    DWORD got = GetEnvironmentVariableW(wn, wv, need);
    free(wn);
    if (got == 0) {
        free(wv);
        return shim_dup("");
    }
    char *r = shim_u8(wv);
    free(wv);
    return r;
#else
    const char *v = getenv(name);
    return shim_dup(v ? v : "");
#endif
}

int hi_shim_setenv(const char *name, const char *value) {
    if (!name) {
        return -1;
    }
    if (!value) {
        value = "";
    }
#ifdef _WIN32
    wchar_t *wn = shim_u16(name);
    wchar_t *wv = shim_u16(value);
    int r = (wn && wv && SetEnvironmentVariableW(wn, wv)) ? 0 : -1;
    free(wn);
    free(wv);
    return r;
#else
    return setenv(name, value, 1) == 0 ? 0 : -1;
#endif
}

char *hi_shim_system_temp(void) {
#ifdef _WIN32
    wchar_t buf[1024];
    DWORD n = GetTempPathW((DWORD)(sizeof(buf) / sizeof(buf[0])), buf);
    if (n > 0 && n < (DWORD)(sizeof(buf) / sizeof(buf[0]))) {
        while (n > 0 && (buf[n - 1] == L'\\' || buf[n - 1] == L'/')) {
            buf[--n] = 0;
        }
        if (n > 0) {
            return shim_u8(buf);
        }
    }
    return shim_dup("C:\\tmp");
#else
    const char *t = getenv("TMPDIR");
    if (t && *t) {
        char buf[1024];
        size_t n = strlen(t);
        if (n + 1 < sizeof(buf)) {
            memcpy(buf, t, n + 1);
            while (n > 1 && buf[n - 1] == '/') {
                buf[--n] = 0;
            }
            return shim_dup(buf);
        }
    }
    return shim_dup("/tmp");
#endif
}

/* 系统临时目录下固定名字的临时文件路径（malloc；不创建文件）。 */
char *hi_shim_temp_path(const char *name) {
    char *base = hi_shim_system_temp();
    if (!name) {
        name = "hi_tmp";
    }
    char path[4096];
#ifdef _WIN32
    snprintf(path, sizeof(path), "%s\\%s", base, name);
#else
    snprintf(path, sizeof(path), "%s/%s", base, name);
#endif
    free(base);
    return shim_dup(path);
}

/* 在系统临时目录下新建唯一目录并返回其路径（malloc）。 */
char *hi_shim_temp_dir(const char *prefix) {
    static unsigned long seq = 0;
    char *base = hi_shim_system_temp();
    shim_mkdir_p_raw(base);
    if (!prefix || !*prefix) {
        prefix = "hi";
    }
    for (int tries = 0; tries < 200; tries++) {
        seq++;
        char path[4096];
#ifdef _WIN32
        snprintf(path, sizeof(path), "%s\\%s_%lu_%lu", base, prefix,
                 (unsigned long)GetCurrentProcessId(), seq);
        if (shim_create_dir_w(path) == 0) {
            free(base);
            return shim_dup(path);
        }
#else
        snprintf(path, sizeof(path), "%s/%s_%lu_%lu", base, prefix,
                 (unsigned long)getpid(), seq);
        if (mkdir(path, 0755) == 0) {
            free(base);
            return shim_dup(path);
        }
#endif
    }
    free(base);
    return shim_dup("");
}

/* ---------- 路径存在性与类型 ---------- */

int hi_shim_is_file(const char *path) {
    char buf[4096];
    const char *p = shim_path(path, buf, sizeof(buf));
    if (!p || !*p) {
        return 0;
    }
#ifdef _WIN32
    DWORD a = shim_attr(p);
    return (a != INVALID_FILE_ATTRIBUTES && !(a & FILE_ATTRIBUTE_DIRECTORY)) ? 1 : 0;
#else
    struct stat st;
    return (stat(p, &st) == 0 && S_ISREG(st.st_mode)) ? 1 : 0;
#endif
}

int hi_shim_is_dir(const char *path) {
    char buf[4096];
    const char *p = shim_path(path, buf, sizeof(buf));
    if (!p || !*p) {
        return 0;
    }
#ifdef _WIN32
    DWORD a = shim_attr(p);
    return (a != INVALID_FILE_ATTRIBUTES && (a & FILE_ATTRIBUTE_DIRECTORY)) ? 1 : 0;
#else
    struct stat st;
    return (stat(p, &st) == 0 && S_ISDIR(st.st_mode)) ? 1 : 0;
#endif
}

int hi_shim_path_exists(const char *path) {
    char buf[4096];
    const char *p = shim_path(path, buf, sizeof(buf));
    if (!p || !*p) {
        return 0;
    }
#ifdef _WIN32
    return shim_attr(p) != INVALID_FILE_ATTRIBUTES ? 1 : 0;
#else
    struct stat st;
    return stat(p, &st) == 0 ? 1 : 0;
#endif
}

int hi_shim_is_exec(const char *path) {
    if (!hi_shim_is_file(path)) {
        return 0;
    }
#ifndef _WIN32
    return access(path, X_OK) == 0 ? 1 : 0;
#else
    return 1;
#endif
}

int hi_shim_mkdir_p(const char *path) {
    return shim_mkdir_p_raw(path);
}

/* ---------- 删除（rm -rf 语义；不存在视为成功） ---------- */

#ifdef _WIN32
static int shim_remove_tree_w(const wchar_t *p) {
    DWORD a = GetFileAttributesW(p);
    if (a == INVALID_FILE_ATTRIBUTES) {
        return 0;
    }
    if (!(a & FILE_ATTRIBUTE_DIRECTORY)) {
        SetFileAttributesW(p, FILE_ATTRIBUTE_NORMAL);
        return DeleteFileW(p) ? 0 : -1;
    }
    size_t n = wcslen(p);
    wchar_t pat[4096];
    if (n + 3 >= 4096) {
        return -1;
    }
    wmemcpy(pat, p, n);
    if (n > 0 && pat[n - 1] != L'\\' && pat[n - 1] != L'/') {
        pat[n++] = L'\\';
    }
    pat[n++] = L'*';
    pat[n] = 0;
    WIN32_FIND_DATAW fd;
    HANDLE h = FindFirstFileW(pat, &fd);
    if (h != INVALID_HANDLE_VALUE) {
        do {
            if (wcscmp(fd.cFileName, L".") == 0 || wcscmp(fd.cFileName, L"..") == 0) {
                continue;
            }
            wchar_t child[4096];
            size_t m = wcslen(p);
            if (m + 1 + wcslen(fd.cFileName) + 1 >= 4096) {
                continue;
            }
            wmemcpy(child, p, m);
            if (m > 0 && child[m - 1] != L'\\' && child[m - 1] != L'/') {
                child[m++] = L'\\';
            }
            wcscpy(child + m, fd.cFileName);
            shim_remove_tree_w(child);
        } while (FindNextFileW(h, &fd));
        FindClose(h);
    }
    SetFileAttributesW(p, FILE_ATTRIBUTE_NORMAL);
    return RemoveDirectoryW(p) ? 0 : -1;
}

static int shim_remove_tree_win(const char *p) {
    wchar_t *w = shim_u16(p);
    if (!w) {
        return -1;
    }
    int r = shim_remove_tree_w(w);
    free(w);
    return r;
}
#endif

int hi_shim_remove_all(const char *path) {
    char buf[4096];
    const char *p = shim_path(path, buf, sizeof(buf));
    if (!p || !*p) {
        return -1;
    }
#ifdef _WIN32
    return shim_remove_tree_win(p);
#else
    struct stat st;
    if (lstat(p, &st) != 0) {
        return 0;
    }
    if (!S_ISDIR(st.st_mode)) {
        return unlink(p) == 0 ? 0 : -1;
    }
    DIR *d = opendir(p);
    if (!d) {
        return -1;
    }
    struct dirent *e;
    while ((e = readdir(d)) != NULL) {
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) {
            continue;
        }
        char child[4096];
        size_t pl = strlen(p);
        if (pl + 1 + strlen(e->d_name) + 1 >= sizeof(child)) {
            continue;
        }
        memcpy(child, p, pl);
        child[pl] = '/';
        strcpy(child + pl + 1, e->d_name);
        hi_shim_remove_all(child);
    }
    closedir(d);
    return rmdir(p) == 0 ? 0 : -1;
#endif
}

/* ---------- 复制 ---------- */

int hi_shim_copy_file(const char *src, const char *dst) {
    char sbuf[4096], dbuf[4096];
    const char *s = shim_path(src, sbuf, sizeof(sbuf));
    const char *d = shim_path(dst, dbuf, sizeof(dbuf));
    FILE *fi = shim_fopen(s, "rb");
    if (!fi) {
        return -1;
    }
    FILE *fo = shim_fopen(d, "wb");
    if (!fo) {
        fclose(fi);
        return -1;
    }
    char tmp[65536];
    size_t n;
    int rc = 0;
    while ((n = fread(tmp, 1, sizeof(tmp), fi)) > 0) {
        if (fwrite(tmp, 1, n, fo) != n) {
            rc = -1;
            break;
        }
    }
    fclose(fi);
    fclose(fo);
    return rc;
}

/* 返回 0 非目录，1 目录，-1 不存在 */
static int shim_entry_kind(const char *path) {
    char buf[4096];
    const char *p = shim_path(path, buf, sizeof(buf));
#ifdef _WIN32
    DWORD a = shim_attr(p);
    if (a == INVALID_FILE_ATTRIBUTES) {
        return -1;
    }
    return (a & FILE_ATTRIBUTE_DIRECTORY) ? 1 : 0;
#else
    struct stat st;
    if (stat(p, &st) != 0) {
        return -1;
    }
    return S_ISDIR(st.st_mode) ? 1 : 0;
#endif
}

int hi_shim_copy_tree(const char *src, const char *dst) {
    char sbuf[4096], dbuf[4096];
    const char *s = shim_path(src, sbuf, sizeof(sbuf));
    const char *d = shim_path(dst, dbuf, sizeof(dbuf));
    if (shim_entry_kind(s) != 1) {
        return -1;
    }
    if (shim_mkdir_p_raw(d) != 0) {
        return -1;
    }
    char **entries = NULL;
    size_t ecnt = 0, ecap = 0;
#ifdef _WIN32
    char pat[4096];
    size_t n = strlen(s);
    if (n + 3 >= sizeof(pat)) {
        return -1;
    }
    memcpy(pat, s, n);
    if (n > 0 && pat[n - 1] != '\\' && pat[n - 1] != '/') {
        pat[n++] = '/';
    }
    strcpy(pat + n, "*");
    wchar_t *wpat = shim_u16(pat);
    if (wpat) {
        WIN32_FIND_DATAW fd;
        HANDLE h = FindFirstFileW(wpat, &fd);
        if (h != INVALID_HANDLE_VALUE) {
            do {
                if (wcscmp(fd.cFileName, L".") == 0 || wcscmp(fd.cFileName, L"..") == 0) {
                    continue;
                }
                if (ecnt == ecap) {
                    ecap = ecap ? ecap * 2 : 32;
                    entries = (char **)realloc(entries, ecap * sizeof(char *));
                }
                entries[ecnt++] = shim_u8(fd.cFileName);
            } while (FindNextFileW(h, &fd));
            FindClose(h);
        }
        free(wpat);
    }
#else
    DIR *dir = opendir(s);
    if (!dir) {
        return -1;
    }
    struct dirent *e;
    while ((e = readdir(dir)) != NULL) {
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) {
            continue;
        }
        if (ecnt == ecap) {
            ecap = ecap ? ecap * 2 : 32;
            entries = (char **)realloc(entries, ecap * sizeof(char *));
        }
        entries[ecnt++] = shim_dup(e->d_name);
    }
    closedir(dir);
#endif
    for (size_t i = 0; i < ecnt; i++) {
        char cs[4096], cd[4096];
        size_t ls = strlen(s), ld = strlen(d), ln = strlen(entries[i]);
        if (ls + 1 + ln + 1 < sizeof(cs) && ld + 1 + ln + 1 < sizeof(cd)) {
            memcpy(cs, s, ls);
            cs[ls] = '/';
            strcpy(cs + ls + 1, entries[i]);
            memcpy(cd, d, ld);
            cd[ld] = '/';
            strcpy(cd + ld + 1, entries[i]);
            int k = shim_entry_kind(cs);
            if (k == 1) {
                hi_shim_copy_tree(cs, cd);
            } else if (k == 0) {
                hi_shim_copy_file(cs, cd);
            }
        }
        free(entries[i]);
    }
    free(entries);
    return 0;
}

/* ---------- 列目录 / 递归列文件 ---------- */

static int shim_cmp_str(const void *a, const void *b) {
    return strcmp(*(const char *const *)a, *(const char *const *)b);
}

static void shim_sort_names(char **arr, size_t n) {
    if (n > 1) {
        qsort(arr, n, sizeof(char *), shim_cmp_str);
    }
}

char *hi_shim_dir_list(const char *path) {
    char buf[4096];
    const char *p = shim_path(path, buf, sizeof(buf));
    shim_sb out;
    sb_init(&out);
    if (!hi_shim_is_dir(p)) {
        return sb_take(&out);
    }
    char **names = NULL;
    size_t cnt = 0, cap = 0;
#ifdef _WIN32
    char pat[4096];
    size_t n = strlen(p);
    if (n + 3 >= sizeof(pat)) {
        return sb_take(&out);
    }
    memcpy(pat, p, n);
    if (n > 0 && pat[n - 1] != '\\' && pat[n - 1] != '/') {
        pat[n++] = '\\';
    }
    strcpy(pat + n, "*");
    wchar_t *wpat = shim_u16(pat);
    if (wpat) {
        WIN32_FIND_DATAW fd;
        HANDLE h = FindFirstFileW(wpat, &fd);
        if (h != INVALID_HANDLE_VALUE) {
            do {
                if (wcscmp(fd.cFileName, L".") == 0 || wcscmp(fd.cFileName, L"..") == 0) {
                    continue;
                }
                if (fd.cFileName[0] == L'.') {
                    continue;
                }
                if (cnt == cap) {
                    cap = cap ? cap * 2 : 64;
                    names = (char **)realloc(names, cap * sizeof(char *));
                }
                names[cnt++] = shim_u8(fd.cFileName);
            } while (FindNextFileW(h, &fd));
            FindClose(h);
        }
        free(wpat);
    }
#else
    DIR *d = opendir(p);
    if (d) {
        struct dirent *e;
        while ((e = readdir(d)) != NULL) {
            if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) {
                continue;
            }
            if (e->d_name[0] == '.') {
                continue;
            }
            if (cnt == cap) {
                cap = cap ? cap * 2 : 64;
                names = (char **)realloc(names, cap * sizeof(char *));
            }
            names[cnt++] = shim_dup(e->d_name);
        }
        closedir(d);
    }
#endif
    shim_sort_names(names, cnt);
    for (size_t i = 0; i < cnt; i++) {
        sb_adds(&out, names[i]);
        sb_add(&out, "\n", 1);
        free(names[i]);
    }
    free(names);
    return sb_take(&out);
}

static void shim_walk_rec(const char *base, const char *rel, char ***names, size_t *cnt, size_t *cap) {
    char full[4096];
    if (rel && *rel) {
        snprintf(full, sizeof(full), "%s/%s", base, rel);
    } else {
        snprintf(full, sizeof(full), "%s", base);
    }
    char **entries = NULL;
    size_t ecnt = 0, ecap = 0;
#ifdef _WIN32
    char pat[4096];
    size_t n = strlen(full);
    if (n + 3 >= sizeof(pat)) {
        return;
    }
    memcpy(pat, full, n);
    if (n > 0 && pat[n - 1] != '\\' && pat[n - 1] != '/') {
        pat[n++] = '/';
    }
    strcpy(pat + n, "*");
    wchar_t *wpat = shim_u16(pat);
    if (wpat) {
        WIN32_FIND_DATAW fd;
        HANDLE h = FindFirstFileW(wpat, &fd);
        if (h != INVALID_HANDLE_VALUE) {
            do {
                if (wcscmp(fd.cFileName, L".") == 0 || wcscmp(fd.cFileName, L"..") == 0) {
                    continue;
                }
                if (ecnt == ecap) {
                    ecap = ecap ? ecap * 2 : 32;
                    entries = (char **)realloc(entries, ecap * sizeof(char *));
                }
                entries[ecnt++] = shim_u8(fd.cFileName);
            } while (FindNextFileW(h, &fd));
            FindClose(h);
        }
        free(wpat);
    }
#else
    DIR *d = opendir(full);
    if (d) {
        struct dirent *e;
        while ((e = readdir(d)) != NULL) {
            if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) {
                continue;
            }
            if (ecnt == ecap) {
                ecap = ecap ? ecap * 2 : 32;
                entries = (char **)realloc(entries, ecap * sizeof(char *));
            }
            entries[ecnt++] = shim_dup(e->d_name);
        }
        closedir(d);
    }
#endif
    shim_sort_names(entries, ecnt);
    for (size_t i = 0; i < ecnt; i++) {
        char child_full[4096], child_rel[4096];
        snprintf(child_full, sizeof(child_full), "%s/%s", full, entries[i]);
        if (rel && *rel) {
            snprintf(child_rel, sizeof(child_rel), "%s/%s", rel, entries[i]);
        } else {
            snprintf(child_rel, sizeof(child_rel), "%s", entries[i]);
        }
        if (shim_entry_kind(child_full) == 1) {
            shim_walk_rec(base, child_rel, names, cnt, cap);
        } else {
            if (*cnt == *cap) {
                *cap = *cap ? *cap * 2 : 64;
                *names = (char **)realloc(*names, *cap * sizeof(char *));
            }
            (*names)[(*cnt)++] = shim_dup(child_rel);
        }
        free(entries[i]);
    }
    free(entries);
}

char *hi_shim_walk_files(const char *dir) {
    char buf[4096];
    const char *p = shim_path(dir, buf, sizeof(buf));
    shim_sb out;
    sb_init(&out);
    if (!hi_shim_is_dir(p)) {
        return sb_take(&out);
    }
    char **names = NULL;
    size_t cnt = 0, cap = 0;
    shim_walk_rec(p, "", &names, &cnt, &cap);
    shim_sort_names(names, cnt);
    for (size_t i = 0; i < cnt; i++) {
        sb_adds(&out, names[i]);
        sb_add(&out, "\n", 1);
        free(names[i]);
    }
    free(names);
    return sb_take(&out);
}

/* ---------- 子进程 ---------- */

#ifdef _WIN32
/* Windows：不经过命令行解释器，自行拆分命令行后 CreateProcess 捕获 stdout
 * （_popen 遇到以引号开头的程序路径会被引号规则破坏）。 */
static int shim_split_cmd(const char *cmd, char **argv, int maxargs) {
    int argc = 0;
    const char *p = cmd;
    while (*p && argc < maxargs) {
        while (*p == ' ' || *p == '\t') {
            p++;
        }
        if (!*p) {
            break;
        }
        char tmp[4096];
        size_t n = 0;
        if (*p == '"') {
            p++;
            while (*p && *p != '"') {
                if (n + 1 < sizeof(tmp)) {
                    tmp[n++] = *p;
                }
                p++;
            }
            if (*p == '"') {
                p++;
            }
        } else {
            while (*p && *p != ' ' && *p != '\t') {
                if (n + 1 < sizeof(tmp)) {
                    tmp[n++] = *p;
                }
                p++;
            }
        }
        tmp[n] = 0;
        argv[argc] = (char *)malloc(n + 1);
        memcpy(argv[argc], tmp, n + 1);
        argc++;
    }
    return argc;
}
#endif

char *hi_shim_exec_out(const char *cmd) {
    shim_sb out;
    sb_init(&out);
    if (!cmd || !*cmd) {
        return sb_take(&out);
    }
#ifdef _WIN32
    char *argv[256];
    int argc = shim_split_cmd(cmd, argv, 256);
    int redir_out = 0;   /* 2>&1 */
    int null_err = 0;    /* 2>nul */
    int use = 0;
    for (int i = 0; i < argc; i++) {
        if (i > 0) {
            if (strcmp(argv[i], "2>&1") == 0) {
                redir_out = 1;
                continue;
            }
            if (_stricmp(argv[i], "2>nul") == 0) {
                null_err = 1;
                continue;
            }
        }
        argv[use++] = argv[i];
    }
    argc = use;
    if (argc == 0) {
        return sb_take(&out);
    }
    for (char *q = argv[0]; *q; q++) {
        if (*q == '/') {
            *q = '\\';
        }
    }
    shim_sb cl;
    sb_init(&cl);
    for (int i = 0; i < argc; i++) {
        if (i > 0) {
            sb_add(&cl, " ", 1);
        }
        sb_add(&cl, "\"", 1);
        sb_adds(&cl, argv[i]);
        sb_add(&cl, "\"", 1);
    }
    for (int i = 0; i < argc; i++) {
        free(argv[i]);
    }
    SECURITY_ATTRIBUTES sa;
    memset(&sa, 0, sizeof(sa));
    sa.nLength = sizeof(sa);
    sa.bInheritHandle = TRUE;
    HANDLE rd = NULL, wr = NULL;
    if (!CreatePipe(&rd, &wr, &sa, 0)) {
        free(cl.p);
        return sb_take(&out);
    }
    SetHandleInformation(rd, HANDLE_FLAG_INHERIT, 0);
    HANDLE hnul = INVALID_HANDLE_VALUE;
    if (null_err) {
        hnul = CreateFileA("NUL", GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, &sa, OPEN_EXISTING, 0, NULL);
    }
    STARTUPINFOW si;
    memset(&si, 0, sizeof(si));
    si.cb = sizeof(si);
    si.dwFlags = STARTF_USESTDHANDLES;
    si.hStdOutput = wr;
    si.hStdError = redir_out ? wr : (hnul != INVALID_HANDLE_VALUE ? hnul : GetStdHandle(STD_ERROR_HANDLE));
    si.hStdInput = GetStdHandle(STD_INPUT_HANDLE);
    PROCESS_INFORMATION pi;
    memset(&pi, 0, sizeof(pi));
    wchar_t *wcmd = shim_u16(cl.p ? cl.p : "");
    BOOL ok = wcmd ? CreateProcessW(NULL, wcmd, NULL, NULL, TRUE, 0, NULL, NULL, &si, &pi) : FALSE;
    free(wcmd);
    free(cl.p);
    CloseHandle(wr);
    if (hnul != INVALID_HANDLE_VALUE) {
        CloseHandle(hnul);
    }
    if (ok) {
        char tmp[4096];
        DWORD got = 0;
        while (ReadFile(rd, tmp, sizeof(tmp), &got, NULL) && got > 0) {
            sb_add(&out, tmp, got);
        }
        WaitForSingleObject(pi.hProcess, INFINITE);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
    CloseHandle(rd);
    return sb_take(&out);
#else
    FILE *fp = popen(cmd, "r");
    if (!fp) {
        return sb_take(&out);
    }
    char tmp[4096];
    size_t n;
    while ((n = fread(tmp, 1, sizeof(tmp), fp)) > 0) {
        sb_add(&out, tmp, n);
    }
    pclose(fp);
    return sb_take(&out);
#endif
}

/* 交互式读一行：打印 prompt（无换行，flush），从 stdin 读一行并去掉行尾 CR/LF；
 * EOF 返回哨兵 "__HI_EOF__"。Hi 没有 stdin 读入内建，供 HiIDE 终端会话使用。 */
char *hi_shim_read_line(const char *prompt) {
    if (prompt && *prompt) {
        fputs(prompt, stdout);
        fflush(stdout);
    }
    shim_sb b;
    sb_init(&b);
    int c;
    int got = 0;
    while ((c = getchar()) != EOF) {
        got = 1;
        if (c == '\n') {
            break;
        }
        char ch = (char)c;
        sb_add(&b, &ch, 1);
    }
    if (!got && c == EOF) {
        free(b.p);
        return shim_dup("__HI_EOF__");
    }
    while (b.n > 0 && b.p[b.n - 1] == '\r') {
        b.p[--b.n] = 0;
    }
    return sb_take(&b);
}

/* ---------- ZIP 打包 / 解压（Windows 用系统自带 tar.exe，POSIX 用 zip/unzip） ---------- */

/* 用 system() 执行命令行；所有参数需由调用方完成双引号包裹。 */
int hi_shim_zip_dir(const char *src_dir, const char *folder, const char *zip_path) {
    char sbuf[4096];
    const char *s = shim_path(src_dir, sbuf, sizeof(sbuf));
    /* 建临时舞台：stage/<folder> = 拷贝 src_dir */
    char stage[4096];
    char *tmpbase = hi_shim_system_temp();
    int rc = 0;
    static unsigned long seq = 0;
    seq++;
#ifdef _WIN32
    snprintf(stage, sizeof(stage), "%s\\hi_zip_stage_%lu_%lu", tmpbase, (unsigned long)GetCurrentProcessId(), seq);
#else
    snprintf(stage, sizeof(stage), "%s/hi_zip_stage_%lu_%lu", tmpbase, (unsigned long)getpid(), seq);
#endif
    free(tmpbase);
    if (shim_mkdir_p_raw(stage) != 0) {
        return -1;
    }
    char payload[4096];
    snprintf(payload, sizeof(payload), "%s/%s", stage, folder);
    if (hi_shim_copy_tree(s, payload) != 0) {
        hi_shim_remove_all(stage);
        return -1;
    }
#ifdef _WIN32
    char zbuf[4096];
    const char *z = shim_path(zip_path, zbuf, sizeof(zbuf));
    wchar_t sysdir[1024];
    wchar_t tarexe[1200];
    GetSystemDirectoryW(sysdir, (UINT)(sizeof(sysdir) / sizeof(sysdir[0])));
    _snwprintf(tarexe, sizeof(tarexe) / sizeof(tarexe[0]) - 1, L"%s\\tar.exe", sysdir);
    tarexe[sizeof(tarexe) / sizeof(tarexe[0]) - 1] = 0;
    wchar_t *wz = shim_u16(z);
    wchar_t *wstage = shim_u16(stage);
    wchar_t *wfolder = shim_u16(folder);
    const wchar_t *wargv[9];
    wargv[0] = tarexe;
    wargv[1] = L"-a";
    wargv[2] = L"-c";
    wargv[3] = L"-f";
    wargv[4] = wz;
    wargv[5] = L"-C";
    wargv[6] = wstage;
    wargv[7] = wfolder;
    wargv[8] = NULL;
    intptr_t sp = _wspawnv(_P_WAIT, tarexe, wargv);
    free(wz);
    free(wstage);
    free(wfolder);
    rc = (sp == 0) ? 0 : -1;
#else
    char cmd[16384];
    snprintf(cmd, sizeof(cmd),
             "cd \"%s\" && zip -qr \"%s\" \"%s\" >/dev/null 2>&1", stage, zip_path, folder);
    rc = system(cmd) == 0 ? 0 : -1;
#endif
    hi_shim_remove_all(stage);
    return rc;
}

int hi_shim_unzip(const char *zip_path, const char *dest_dir) {
    char zbuf[4096], dbuf[4096];
    const char *z = shim_path(zip_path, zbuf, sizeof(zbuf));
    const char *d = shim_path(dest_dir, dbuf, sizeof(dbuf));
    if (shim_mkdir_p_raw(d) != 0) {
        return -1;
    }
#ifdef _WIN32
    wchar_t sysdir[1024];
    wchar_t tarexe[1200];
    GetSystemDirectoryW(sysdir, (UINT)(sizeof(sysdir) / sizeof(sysdir[0])));
    _snwprintf(tarexe, sizeof(tarexe) / sizeof(tarexe[0]) - 1, L"%s\\tar.exe", sysdir);
    tarexe[sizeof(tarexe) / sizeof(tarexe[0]) - 1] = 0;
    wchar_t *wz = shim_u16(z);
    wchar_t *wd = shim_u16(d);
    const wchar_t *wargv[6];
    wargv[0] = tarexe;
    wargv[1] = L"-xf";
    wargv[2] = wz;
    wargv[3] = L"-C";
    wargv[4] = wd;
    wargv[5] = NULL;
    intptr_t sp = _wspawnv(_P_WAIT, tarexe, wargv);
    free(wz);
    free(wd);
    return (sp == 0) ? 0 : -1;
#else
    char cmd[16384];
    snprintf(cmd, sizeof(cmd),
             "unzip -q \"%s\" -d \"%s\" >/dev/null 2>&1", z, d);
    return system(cmd) == 0 ? 0 : -1;
#endif
}

/* ---------- SHA-256（文件内容十六进制摘要） ---------- */

typedef struct {
    uint32_t h[8];
    uint64_t len;
    uint8_t buf[64];
    size_t n;
} shim_sha256_ctx;

static const uint32_t SHIM_SHA_K[64] = {
    0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u, 0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u,
    0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u, 0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u,
    0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu, 0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau,
    0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u, 0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u,
    0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u, 0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u,
    0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u, 0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u,
    0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u, 0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
    0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u, 0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u
};

static uint32_t shim_rotr(uint32_t x, int n) {
    return (x >> n) | (x << (32 - n));
}

static void shim_sha256_compress(shim_sha256_ctx *c, const uint8_t *p) {
    uint32_t w[64];
    for (int i = 0; i < 16; i++) {
        w[i] = ((uint32_t)p[i * 4] << 24) | ((uint32_t)p[i * 4 + 1] << 16) |
               ((uint32_t)p[i * 4 + 2] << 8) | (uint32_t)p[i * 4 + 3];
    }
    for (int i = 16; i < 64; i++) {
        uint32_t s0 = shim_rotr(w[i - 15], 7) ^ shim_rotr(w[i - 15], 18) ^ (w[i - 15] >> 3);
        uint32_t s1 = shim_rotr(w[i - 2], 17) ^ shim_rotr(w[i - 2], 19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16] + s0 + w[i - 7] + s1;
    }
    uint32_t a = c->h[0], b = c->h[1], cc = c->h[2], d = c->h[3];
    uint32_t e = c->h[4], f = c->h[5], g = c->h[6], h = c->h[7];
    for (int i = 0; i < 64; i++) {
        uint32_t S1 = shim_rotr(e, 6) ^ shim_rotr(e, 11) ^ shim_rotr(e, 25);
        uint32_t ch = (e & f) ^ ((~e) & g);
        uint32_t t1 = h + S1 + ch + SHIM_SHA_K[i] + w[i];
        uint32_t S0 = shim_rotr(a, 2) ^ shim_rotr(a, 13) ^ shim_rotr(a, 22);
        uint32_t maj = (a & b) ^ (a & cc) ^ (b & cc);
        uint32_t t2 = S0 + maj;
        h = g;
        g = f;
        f = e;
        e = d + t1;
        d = cc;
        cc = b;
        b = a;
        a = t1 + t2;
    }
    c->h[0] += a;
    c->h[1] += b;
    c->h[2] += cc;
    c->h[3] += d;
    c->h[4] += e;
    c->h[5] += f;
    c->h[6] += g;
    c->h[7] += h;
}

static void shim_sha256_init(shim_sha256_ctx *c) {
    c->h[0] = 0x6a09e667u;
    c->h[1] = 0xbb67ae85u;
    c->h[2] = 0x3c6ef372u;
    c->h[3] = 0xa54ff53au;
    c->h[4] = 0x510e527fu;
    c->h[5] = 0x9b05688cu;
    c->h[6] = 0x1f83d9abu;
    c->h[7] = 0x5be0cd19u;
    c->len = 0;
    c->n = 0;
}

static void shim_sha256_update(shim_sha256_ctx *c, const uint8_t *data, size_t len) {
    c->len += len;
    while (len > 0) {
        size_t take = 64 - c->n;
        if (take > len) {
            take = len;
        }
        memcpy(c->buf + c->n, data, take);
        c->n += take;
        data += take;
        len -= take;
        if (c->n == 64) {
            shim_sha256_compress(c, c->buf);
            c->n = 0;
        }
    }
}

static void shim_sha256_final(shim_sha256_ctx *c, uint8_t out[32]) {
    uint64_t bits = c->len * 8u;
    uint8_t pad = 0x80;
    shim_sha256_update(c, &pad, 1);
    uint8_t zero = 0;
    while (c->n != 56) {
        shim_sha256_update(c, &zero, 1);
    }
    uint8_t lenb[8];
    for (int i = 0; i < 8; i++) {
        lenb[i] = (uint8_t)(bits >> (56 - i * 8));
    }
    shim_sha256_update(c, lenb, 8);
    for (int i = 0; i < 8; i++) {
        out[i * 4] = (uint8_t)(c->h[i] >> 24);
        out[i * 4 + 1] = (uint8_t)(c->h[i] >> 16);
        out[i * 4 + 2] = (uint8_t)(c->h[i] >> 8);
        out[i * 4 + 3] = (uint8_t)(c->h[i]);
    }
}

char *hi_shim_sha256_file(const char *path) {
    char buf[4096];
    const char *p = shim_path(path, buf, sizeof(buf));
    FILE *fp = shim_fopen(p, "rb");
    if (!fp) {
        return shim_dup("");
    }
    shim_sha256_ctx c;
    shim_sha256_init(&c);
    uint8_t chunk[65536];
    size_t n;
    while ((n = fread(chunk, 1, sizeof(chunk), fp)) > 0) {
        shim_sha256_update(&c, chunk, n);
    }
    fclose(fp);
    uint8_t dig[32];
    shim_sha256_final(&c, dig);
    char hex[65];
    static const char *hx = "0123456789abcdef";
    for (int i = 0; i < 32; i++) {
        hex[i * 2] = hx[dig[i] >> 4];
        hex[i * 2 + 1] = hx[dig[i] & 15];
    }
    hex[64] = 0;
    return shim_dup(hex);
}
