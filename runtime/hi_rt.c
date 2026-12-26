/* Hi 原生运行时——dict（哈希表）与 strbuf（可变字符串构建器）。
 *
 * 这份 C 源码经 clang -O2 -S -emit-llvm 转成 LLVM IR，再由 runtime/gen_rt.py
 * 清理成 stdlib/native_rt.ll。两端编译器（Rust hi 与自举 hic）在程序用到
 * dict / strbuf 时，把同一份 .ll 追加到输出模块末尾——因此两端的运行时
 * 行为逐字一致（同一份 IR）。
 *
 * 约定（与 stdlib/dict.hi、stdlib/buf.hi 的旧 API 对齐）：
 *   - dict 句柄是不透明指针：char* 只是 Hi 层 `dict` 类型在 IR 里的载体。
 *   - 键与值在 put 时由运行时复制（malloc），调用方传任意 str 都安全。
 *   - 槽数组：keys[i] == NULL 空槽，== HI_TOMB 墓碑，否则为有效键。
 *   - get 返回内部指针（借用：下一次 put 覆盖同键 / del / free 后失效）。
 *   - keys_join / to_json 返回 malloc 的新字符串，调用方可 free_str。
 */

#include <stdlib.h>
#include <string.h>
#include <stdint.h>

/* 哨兵用 1 而不是 -1：ptrtoint 到 i64 在 32 位指针目标（wasm32）
 * 上得到 1，而在 64 位上是 0xFFFF..FF，导致墓碑比较失效、误 free(0xFFFFFFFF)。
 * malloc 返回 16 字节对齐，1 永远不会是有效指针。 */
#define HI_TOMB ((char *)(intptr_t)1)

typedef struct {
    int64_t cap;
    int64_t len;
    int64_t tomb;
    char **keys;
    char **vals;
    uint64_t *hs;
} HDict;

typedef struct {
    int64_t cap;
    int64_t len;
    char *data;
} HSBuf;

/* ---------- dict 内部工具 ---------- */

static uint64_t hi__hash(const char *s) {
    uint64_t h = 1469598103934665603ULL; /* FNV-1a 64，偏移基 */
    while (*s) {
        h ^= (unsigned char)*s++;
        h *= 1099511628211ULL;
    }
    return h;
}

static char *hi__dup(const char *s) {
    size_t n = strlen(s);
    char *p = (char *)malloc(n + 1);
    if (p) memcpy(p, s, n + 1);
    return p;
}

/* 返回槽下标：命中返回键所在槽；未命中返回第一个可插入槽（墓碑优先）。 */
static int64_t hi__find(HDict *d, const char *k, uint64_t h) {
    int64_t mask = d->cap - 1;
    int64_t i = (int64_t)(h & (uint64_t)mask);
    int64_t tomb = -1;
    for (;;) {
        char *ek = d->keys[i];
        if (ek == 0) {
            return tomb >= 0 ? tomb : i;
        }
        if (ek == HI_TOMB) {
            if (tomb < 0) tomb = i;
        } else if (d->hs[i] == h && strcmp(ek, k) == 0) {
            return i;
        }
        i = (i + 1) & mask;
    }
}

static void hi__resize(HDict *d, int64_t ncap) {
    char **nk = (char **)calloc((size_t)ncap, sizeof(char *));
    char **nv = (char **)calloc((size_t)ncap, sizeof(char *));
    uint64_t *nh = (uint64_t *)calloc((size_t)ncap, sizeof(uint64_t));
    int64_t mask = ncap - 1;
    for (int64_t i = 0; i < d->cap; i++) {
        char *ek = d->keys[i];
        if (ek == 0 || ek == HI_TOMB) continue;
        int64_t j = (int64_t)(d->hs[i] & (uint64_t)mask);
        while (nk[j] != 0) j = (j + 1) & mask;
        nk[j] = ek;
        nv[j] = d->vals[i];
        nh[j] = d->hs[i];
    }
    free(d->keys);
    free(d->vals);
    free(d->hs);
    d->keys = nk;
    d->vals = nv;
    d->hs = nh;
    d->cap = ncap;
    d->tomb = 0;
}

/* ---------- dict 对外 API ---------- */

void *hi_dict_new(int64_t cap) {
    if (cap < 8) cap = 8;
    int64_t c = 8;
    while (c < cap) c <<= 1;
    HDict *d = (HDict *)malloc(sizeof(HDict));
    d->cap = c;
    d->len = 0;
    d->tomb = 0;
    d->keys = (char **)calloc((size_t)c, sizeof(char *));
    d->vals = (char **)calloc((size_t)c, sizeof(char *));
    d->hs = (uint64_t *)calloc((size_t)c, sizeof(uint64_t));
    return d;
}

int64_t hi_dict_len(void *p) {
    return ((HDict *)p)->len;
}

int64_t hi_dict_cap(void *p) {
    return ((HDict *)p)->cap;
}

int64_t hi_dict_used(void *p) {
    return ((HDict *)p)->len;
}

int64_t hi_dict_has(void *p, const char *k) {
    HDict *d = (HDict *)p;
    int64_t idx = hi__find(d, k, hi__hash(k));
    char *ek = d->keys[idx];
    return (ek != 0 && ek != HI_TOMB) ? 1 : 0;
}

const char *hi_dict_get(void *p, const char *k) {
    HDict *d = (HDict *)p;
    int64_t idx = hi__find(d, k, hi__hash(k));
    char *ek = d->keys[idx];
    if (ek != 0 && ek != HI_TOMB) return d->vals[idx];
    return "";
}

const char *hi_dict_get_or(void *p, const char *k, const char *fb) {
    HDict *d = (HDict *)p;
    int64_t idx = hi__find(d, k, hi__hash(k));
    char *ek = d->keys[idx];
    if (ek != 0 && ek != HI_TOMB) return d->vals[idx];
    return fb;
}

void *hi_dict_put(void *p, const char *k, const char *v) {
    HDict *d = (HDict *)p;
    uint64_t h = hi__hash(k);
    int64_t idx = hi__find(d, k, h);
    char *ek = d->keys[idx];
    if (ek != 0 && ek != HI_TOMB) {
        char *nv = hi__dup(v);
        free(d->vals[idx]);
        d->vals[idx] = nv;
        return d;
    }
    if ((d->len + d->tomb + 1) * 10 > d->cap * 7) {
        /* 负载过高：有效条目过半则倍增，否则同容量重建（清理墓碑）。 */
        int64_t ncap = ((d->len + 1) * 10 > d->cap * 6) ? d->cap * 2 : d->cap;
        hi__resize(d, ncap);
        idx = hi__find(d, k, h);
    } else if (ek == HI_TOMB) {
        d->tomb--;
    }
    d->keys[idx] = hi__dup(k);
    d->vals[idx] = hi__dup(v);
    d->hs[idx] = h;
    d->len++;
    return d;
}

void *hi_dict_del(void *p, const char *k) {
    HDict *d = (HDict *)p;
    int64_t idx = hi__find(d, k, hi__hash(k));
    char *ek = d->keys[idx];
    if (ek == 0 || ek == HI_TOMB) return d;
    free(ek);
    free(d->vals[idx]);
    d->keys[idx] = HI_TOMB;
    d->vals[idx] = 0;
    d->hs[idx] = 0;
    d->len--;
    d->tomb++;
    return d;
}

int64_t hi_dict_free(void *p) {
    HDict *d = (HDict *)p;
    for (int64_t i = 0; i < d->cap; i++) {
        char *ek = d->keys[i];
        if (ek != 0 && ek != HI_TOMB) {
            free(ek);
            free(d->vals[i]);
        }
    }
    free(d->keys);
    free(d->vals);
    free(d->hs);
    free(d);
    return 0;
}

const char *hi_dict_keys_join(void *p, int64_t sep) {
    HDict *d = (HDict *)p;
    size_t total = 1;
    int64_t cnt = 0;
    for (int64_t i = 0; i < d->cap; i++) {
        char *ek = d->keys[i];
        if (ek == 0 || ek == HI_TOMB) continue;
        total += strlen(ek);
        cnt++;
    }
    if (sep >= 0 && cnt > 0) total += (size_t)(cnt - 1);
    char *out = (char *)malloc(total + 1);
    size_t o = 0;
    int64_t first = 1;
    for (int64_t i = 0; i < d->cap; i++) {
        char *ek = d->keys[i];
        if (ek == 0 || ek == HI_TOMB) continue;
        if (!first && sep >= 0) out[o++] = (char)sep;
        first = 0;
        size_t n = strlen(ek);
        memcpy(out + o, ek, n);
        o += n;
    }
    out[o] = 0;
    return out;
}

const char *hi_dict_to_json(void *p) {
    HDict *d = (HDict *)p;
    size_t total = 4; /* {} + NUL */
    int64_t cnt = 0;
    for (int64_t i = 0; i < d->cap; i++) {
        char *ek = d->keys[i];
        if (ek == 0 || ek == HI_TOMB) continue;
        total += strlen(ek) + strlen(d->vals[i]) + 4; /* "k":v, */
        cnt++;
    }
    char *out = (char *)malloc(total + 8);
    size_t o = 0;
    out[o++] = '{';
    int64_t first = 1;
    for (int64_t i = 0; i < d->cap; i++) {
        char *ek = d->keys[i];
        if (ek == 0 || ek == HI_TOMB) continue;
        if (!first) out[o++] = ',';
        first = 0;
        out[o++] = '"';
        size_t kn = strlen(ek);
        memcpy(out + o, ek, kn);
        o += kn;
        out[o++] = '"';
        out[o++] = ':';
        size_t vn = strlen(d->vals[i]);
        memcpy(out + o, d->vals[i], vn);
        o += vn;
    }
    out[o++] = '}';
    out[o] = 0;
    return out;
}

/* ---------- strbuf：可增长字符串构建器 ---------- */

static void hi__sgrow(HSBuf *b, int64_t need) {
    if (b->len + need <= b->cap) return;
    int64_t nc = b->cap * 2;
    if (nc < 16) nc = 16;
    while (nc < b->len + need) nc *= 2;
    char *nd = (char *)realloc(b->data, (size_t)nc + 1);
    if (!nd) return;
    b->data = nd;
    b->cap = nc;
}

void *hi_sbuf_new(int64_t cap) {
    if (cap < 16) cap = 16;
    HSBuf *b = (HSBuf *)malloc(sizeof(HSBuf));
    b->cap = cap;
    b->len = 0;
    b->data = (char *)malloc((size_t)cap + 1);
    b->data[0] = 0;
    return b;
}

int64_t hi_sbuf_len(void *p) {
    return ((HSBuf *)p)->len;
}

int64_t hi_sbuf_cap(void *p) {
    return ((HSBuf *)p)->cap;
}

const char *hi_sbuf_str(void *p) {
    return ((HSBuf *)p)->data;
}

void *hi_sbuf_append(void *p, const char *s) {
    HSBuf *b = (HSBuf *)p;
    int64_t n = (int64_t)strlen(s);
    hi__sgrow(b, n);
    memcpy(b->data + b->len, s, (size_t)n + 1);
    b->len += n;
    return b;
}

void *hi_sbuf_push(void *p, int64_t c) {
    HSBuf *b = (HSBuf *)p;
    hi__sgrow(b, 1);
    b->data[b->len] = (char)c;
    b->len++;
    b->data[b->len] = 0;
    return b;
}

void *hi_sbuf_append_int(void *p, int64_t n) {
    HSBuf *b = (HSBuf *)p;
    char tmp[24];
    int k = 0;
    uint64_t v;
    if (n < 0) {
        hi_sbuf_push(b, '-');
        v = (uint64_t)(-(n + 1)) + 1ULL;
    } else {
        v = (uint64_t)n;
    }
    if (v == 0) {
        tmp[k++] = '0';
    } else {
        while (v > 0 && k < 24) {
            tmp[k++] = (char)('0' + (v % 10));
            v /= 10;
        }
    }
    while (k > 0) {
        k--;
        hi__sgrow(b, 1);
        b->data[b->len] = tmp[k];
        b->len++;
    }
    b->data[b->len] = 0;
    return b;
}

void *hi_sbuf_clear(void *p) {
    HSBuf *b = (HSBuf *)p;
    b->len = 0;
    b->data[0] = 0;
    return b;
}

int64_t hi_sbuf_free(void *p) {
    HSBuf *b = (HSBuf *)p;
    free(b->data);
    free(b);
    return 0;
}

/* ===== 0.2 #9 闭包运行时（hic 侧 IR 内置通过 extern 声明引用；hi 侧直接用 malloc） ===== */
typedef struct HiClosure { void *fn; void *env; } HiClosure;

void *hi_clo_new(void *fn, void *env) {
    HiClosure *c = (HiClosure *)malloc(sizeof(HiClosure));
    if (!c) return 0;
    c->fn = fn;
    c->env = env;
    return c;
}

void *hi_env_new(int64_t n) {
    if (n <= 0) return 0;
    return calloc((size_t)n, sizeof(int64_t));
}

int64_t hi_env_set(void *env, int64_t i, int64_t v) {
    if (env && i >= 0) ((int64_t *)env)[i] = v;
    return 0;
}

int64_t hi_env_get(void *env, int64_t i) {
    if (!env || i < 0) return 0;
    return ((int64_t *)env)[i];
}

/* 0.2 #9 hic 侧：int64 句柄化包装（hic 源码只见 int/float/str，位转换集中在此） */
int64_t hi_clo_make(int64_t id, int64_t env) {
    HiClosure *c = (HiClosure *)malloc(sizeof(HiClosure));
    if (!c) return 0;
    c->fn = (void *)(intptr_t)id;
    c->env = (void *)(intptr_t)env;
    return (int64_t)(intptr_t)c;
}
int64_t hi_clo_id(int64_t h) {
    HiClosure *c = (HiClosure *)(intptr_t)h;
    if (!c) return 0;
    return (int64_t)(intptr_t)c->fn;
}
int64_t hi_clo_env(int64_t h) {
    HiClosure *c = (HiClosure *)(intptr_t)h;
    if (!c) return 0;
    return (int64_t)(intptr_t)c->env;
}
int64_t hi_clo_env_alloc(int64_t n) {
    return (int64_t)(intptr_t)hi_env_new(n);
}
int64_t hi_clo_env_set(int64_t e, int64_t i, int64_t v) {
    return hi_env_set((void *)(intptr_t)e, i, v);
}
int64_t hi_clo_env_get(int64_t e, int64_t i) {
    return hi_env_get((void *)(intptr_t)e, i);
}
int64_t hi_clo_f2b(double x) {
    union { double d; int64_t i; } u;
    u.d = x;
    return u.i;
}
double hi_clo_b2f(int64_t x) {
    union { double d; int64_t i; } u;
    u.i = x;
    return u.d;
}
int64_t hi_clo_p2i(void *p) {
    return (int64_t)(intptr_t)p;
}
void *hi_clo_i2p(int64_t x) {
    return (void *)(intptr_t)x;
}

/* ===== 0.2 #10 Result<T, E> 运行时（源码级 pass 注入的包装函数调用；两端共用） =====
 * 表示：堆上 HiResult 句柄，对 Hi 层是不透明 i64（写入变量/参数/返回均为 int）。
 * 负载：
 *   ok  : kind 0=int/bool、1=float 位模式(i64)、2=str（构造时复制）
 *   err : kind 0=int/bool、1=str（构造时复制）
 * 函数句柄不自动释放；可用 free_result / hi_res_free 释放（字符串副本一并释放）。
 */
typedef struct HiResult {
    int64_t is_ok;
    int64_t ok_kind;
    int64_t ok_ival;
    char *ok_sval;
    int64_t err_kind;
    int64_t err_ival;
    char *err_sval;
} HiResult;

static char *hi_res_dup(const char *s) {
    if (!s) return 0;
    size_t n = strlen(s);
    char *p = (char *)malloc(n + 1);
    if (!p) return 0;
    memcpy(p, s, n + 1);
    return p;
}

static int64_t hi_res_alloc(void) {
    return (int64_t)(intptr_t)calloc(1, sizeof(HiResult));
}

int64_t hi_res_ok_int(int64_t v) {
    HiResult *r = (HiResult *)(intptr_t)hi_res_alloc();
    if (r) { r->is_ok = 1; r->ok_kind = 0; r->ok_ival = v; }
    return (int64_t)(intptr_t)r;
}
int64_t hi_res_ok_fb(int64_t bits) {
    HiResult *r = (HiResult *)(intptr_t)hi_res_alloc();
    if (r) { r->is_ok = 1; r->ok_kind = 1; r->ok_ival = bits; }
    return (int64_t)(intptr_t)r;
}
int64_t hi_res_ok_bool(int64_t v) {
    return hi_res_ok_int(v != 0 ? 1 : 0);
}
int64_t hi_res_ok_str(const char *s) {
    HiResult *r = (HiResult *)(intptr_t)hi_res_alloc();
    if (r) { r->is_ok = 1; r->ok_kind = 2; r->ok_sval = hi_res_dup(s); }
    return (int64_t)(intptr_t)r;
}
int64_t hi_res_err_int(int64_t v) {
    HiResult *r = (HiResult *)(intptr_t)hi_res_alloc();
    if (r) { r->is_ok = 0; r->err_kind = 0; r->err_ival = v; }
    return (int64_t)(intptr_t)r;
}
int64_t hi_res_err_bool(int64_t v) {
    return hi_res_err_int(v != 0 ? 1 : 0);
}
int64_t hi_res_err_str(const char *s) {
    HiResult *r = (HiResult *)(intptr_t)hi_res_alloc();
    if (r) { r->is_ok = 0; r->err_kind = 1; r->err_sval = hi_res_dup(s); }
    return (int64_t)(intptr_t)r;
}
int64_t hi_res_is_ok(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    return (r && r->is_ok) ? 1 : 0;
}
int64_t hi_res_is_err(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    return (r && r->is_ok) ? 0 : 1;
}
int64_t hi_res_val_int(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    if (r && r->is_ok && r->ok_kind == 0) return r->ok_ival;
    return 0;
}
int64_t hi_res_val_fb(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    if (r && r->is_ok && r->ok_kind == 1) return r->ok_ival;
    return 0;
}
int64_t hi_res_val_bool(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    if (r && r->is_ok && r->ok_kind == 0) return r->ok_ival != 0 ? 1 : 0;
    return 0;
}
const char *hi_res_val_str(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    if (r && r->is_ok && r->ok_kind == 2 && r->ok_sval) return r->ok_sval;
    return "";
}
int64_t hi_res_get_err_int(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    if (r && !r->is_ok && r->err_kind == 0) return r->err_ival;
    return 0;
}
const char *hi_res_get_err_str(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    if (r && !r->is_ok && r->err_kind == 1 && r->err_sval) return r->err_sval;
    return "";
}
int64_t hi_res_free(int64_t h) {
    HiResult *r = (HiResult *)(intptr_t)h;
    if (!r) return 0;
    if (r->ok_sval) free(r->ok_sval);
    if (r->err_sval) free(r->err_sval);
    free(r);
    return 0;
}
