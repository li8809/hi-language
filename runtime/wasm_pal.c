/*
 * Hi WASM PAL 运行时（wasm32-unknown-unknown，零系统依赖）
 *
 * 目的：在不改动 Hi 现有 LLVM IR 调用约定的前提下，为 wasm32 目标提供
 *       Hi 生成代码与 stdlib/native_rt.ll 实际引用到的 C 运行时子集：
 *         - malloc / free / calloc / realloc（带 16 字节块头的线性内存 arena）
 *         - printf / sprintf / snprintf / putchar / puts（输出经导入函数
 *           env.hi_wasm_write(ptr, len) 交给 JS 侧）
 *         - strlen / strcmp / strstr / memcpy / memset / memmove / strtoll
 *         - 基础数学：sqrt / fabs / floor / ceil / round / sin / cos / tan /
 *           log / log2 / exp / pow
 *         - exit / abort（触发 trap）
 *
 * 约定：Hi 的 IR 把 size_t / 长度写成 i64，因此这里的长度参数统一用
 *       long long（wasm32 下 i64），返回指针为 i32；必须用 -fno-builtin 编译，
 *       避免 clang 按 wasm32 的 32 位 size_t 改写内置签名。
 *
 * 不支持：文件 IO / 网络 / 线程（用到时会链接失败或运行时返回 0/-1）。
 */
typedef unsigned char u8;
typedef unsigned int u32;
typedef long long i64;
typedef unsigned long long u64;

extern void hi_wasm_write(const char *p, int len);

/* 前置声明（供 calloc/realloc 内部调用，非 builtin 签名） */
void *memcpy(void *d, const void *s, i64 n);
void *memset(void *d, int c, i64 n);

/* ---------------- 内存分配：带块头的 bump arena ---------------- */
#define HI_HEAP_SIZE (32u * 1024u * 1024u)
static u8 heap[HI_HEAP_SIZE] __attribute__((aligned(16)));
static u32 heap_pos = 0;

typedef struct {
    u64 size;
    u64 magic;
} BlkHdr;

#define BLK_MAGIC 0x4849424C4B303031ULL

void *malloc(i64 n) {
    if (n < 0) return 0;
    u64 sz = (u64)n;
    u32 total = (u32)((sz + sizeof(BlkHdr) + 15u) & ~15u);
    if (heap_pos + total > HI_HEAP_SIZE) return 0;
    BlkHdr *h = (BlkHdr *)(void *)(heap + heap_pos);
    heap_pos += total;
    h->size = sz;
    h->magic = BLK_MAGIC;
    return (void *)(h + 1);
}

void free(void *p) {
    /* bump arena：不回收（与 WASM 短生命周期进程模型一致）；清零块头便于排查重复释放 */
    if (p) {
        BlkHdr *h = ((BlkHdr *)p) - 1;
        if (h->magic == BLK_MAGIC) h->magic = 0;
    }
}

void *calloc(i64 cnt, i64 sz) {
    i64 total = cnt * sz;
    void *p = malloc(total);
    if (p) memset(p, 0, total);
    return p;
}

void *realloc(void *p, i64 n) {
    if (!p) return malloc(n);
    BlkHdr *h = ((BlkHdr *)p) - 1;
    u64 old = h->size;
    void *q = malloc(n);
    if (!q) return 0;
    u64 cp = old < (u64)n ? old : (u64)n;
    memcpy(q, p, (i64)cp);
    free(p);
    return q;
}

/* ---------------- 字符串与内存 ---------------- */
i64 strlen(const char *s) {
    i64 n = 0;
    if (!s) return 0;
    while (s[n]) n++;
    return n;
}

int strcmp(const char *a, const char *b) {
    while (*a && *a == *b) { a++; b++; }
    return (int)(u8)*a - (int)(u8)*b;
}

char *strstr(const char *hay, const char *needle) {
    if (!hay || !needle) return 0;
    if (!*needle) return (char *)hay;
    for (; *hay; hay++) {
        const char *a = hay;
        const char *b = needle;
        while (*a && *b && *a == *b) { a++; b++; }
        if (!*b) return (char *)hay;
    }
    return 0;
}

void *memcpy(void *d, const void *s, i64 n) {
    u8 *a = (u8 *)d;
    const u8 *b = (const u8 *)s;
    for (i64 i = 0; i < n; i++) a[i] = b[i];
    return d;
}

void *memmove(void *d, const void *s, i64 n) {
    u8 *a = (u8 *)d;
    const u8 *b = (const u8 *)s;
    if (a < b) {
        for (i64 i = 0; i < n; i++) a[i] = b[i];
    } else if (a > b) {
        for (i64 i = n; i > 0; i--) a[i - 1] = b[i - 1];
    }
    return d;
}

void *memset(void *d, int c, i64 n) {
    u8 *a = (u8 *)d;
    for (i64 i = 0; i < n; i++) a[i] = (u8)c;
    return d;
}

i64 strtoll(const char *s, char **end, int base) {
    const char *p = s;
    int neg = 0;
    i64 v = 0;
    if (base == 0) base = 10;
    while (*p == ' ' || *p == '\t' || *p == '\n' || *p == '\r') p++;
    if (*p == '-' || *p == '+') { neg = (*p == '-'); p++; }
    if (base == 16 && p[0] == '0' && (p[1] == 'x' || p[1] == 'X')) p += 2;
    while (*p) {
        int d;
        char ch = *p;
        if (ch >= '0' && ch <= '9') d = ch - '0';
        else if (ch >= 'a' && ch <= 'f') d = ch - 'a' + 10;
        else if (ch >= 'A' && ch <= 'F') d = ch - 'A' + 10;
        else break;
        if (d >= base) break;
        v = v * base + d;
        p++;
    }
    if (end) *end = (char *)p;
    return neg ? -v : v;
}

/* ---------------- 输出与格式化 ---------------- */
typedef __builtin_va_list va_list;
#define va_start(v, l) __builtin_va_start(v, l)
#define va_arg(v, t) __builtin_va_arg(v, t)
#define va_end(v) __builtin_va_end(v)

typedef struct {
    char *buf;      /* 非空：写入缓冲区 */
    int cap;
    int len;        /* 已写字符数（含被截断部分） */
} Sink;

static void sink_put(Sink *s, char c) {
    if (s->buf) {
        if (s->len + 1 < s->cap) s->buf[s->len] = c;
    } else {
        hi_wasm_write(&c, 1);
    }
    s->len++;
}

static void sink_strn(Sink *s, const char *p, int n) {
    if (s->buf) {
        for (int i = 0; i < n; i++) sink_put(s, p[i]);
    } else if (n > 0) {
        hi_wasm_write(p, n);
        s->len += n;
    }
}

static void sink_pad(Sink *s, char c, int n) {
    for (int i = 0; i < n; i++) sink_put(s, c);
}

/* 无符号整数转字符串（base 10/16），返回长度 */
static int utoa(u64 v, int base, int upper, char *out) {
    const char *digits = upper ? "0123456789ABCDEF" : "0123456789abcdef";
    char tmp[32];
    int n = 0;
    if (v == 0) tmp[n++] = '0';
    while (v > 0) {
        tmp[n++] = digits[v % (u64)base];
        v /= (u64)base;
    }
    for (int i = 0; i < n; i++) out[i] = tmp[n - 1 - i];
    return n;
}

/* 简单整数次幂 10^n */
static double pow10i(int n) {
    double r = 1.0;
    double b = n >= 0 ? 10.0 : 0.1;
    int k = n >= 0 ? n : -n;
    while (k > 0) {
        if (k & 1) r *= b;
        b *= b;
        k >>= 1;
    }
    return r;
}

/* 保底取整：正数 floor(x+0.5)，负数 ceil(x-0.5)（避免依赖 libm round） */
static double round_half_away(double x) {
    if (x >= 0.0) {
        double f = __builtin_floor(x);
        return (x - f >= 0.5) ? f + 1.0 : f;
    } else {
        double c = __builtin_ceil(x);
        return (c - x >= 0.5) ? c - 1.0 : c;
    }
}

/* 按 fixed 格式输出 double，prec 位小数 */
static void fmt_fixed(Sink *s, double v, int prec, int width, char padc, int left) {
    char body[64];
    int blen = 0;
    if (v < 0) { body[blen++] = '-'; v = -v; }
    double scale = pow10i(prec);
    double scaled = round_half_away(v * scale);
    /* 拆整数/小数；超出 i64 范围时退化为 0（不常见） */
    u64 iv;
    if (scaled >= 9.2e18) iv = 0;
    else iv = (u64)scaled;
    u64 ip = prec > 0 ? iv / 1000000000000000000ULL : 0;
    (void)ip;
    /* 直接以十进制展开 scaled（scaled = round(v * 10^prec)） */
    char digs[40];
    int dn = utoa(iv, 10, 0, digs);
    if (prec == 0) {
        for (int i = 0; i < dn; i++) body[blen++] = digs[i];
    } else {
        if (dn <= prec) {
            body[blen++] = '0';
            body[blen++] = '.';
            for (int i = 0; i < prec - dn; i++) body[blen++] = '0';
            for (int i = 0; i < dn; i++) body[blen++] = digs[i];
        } else {
            int ipn = dn - prec;
            for (int i = 0; i < ipn; i++) body[blen++] = digs[i];
            body[blen++] = '.';
            for (int i = ipn; i < dn; i++) body[blen++] = digs[i];
        }
    }
    int pad = width - blen;
    if (pad > 0 && !left) sink_pad(s, padc, pad);
    sink_strn(s, body, blen);
    if (pad > 0 && left) sink_pad(s, ' ', pad);
}

/* %g 格式：prec 位有效数字，按需去掉尾随 0 与小数点 */
static void fmt_g(Sink *s, double v, int prec, int alt) {
    if (prec <= 0) prec = 6;
    char body[80];
    int blen = 0;
    if (v < 0) { body[blen++] = '-'; v = -v; }
    if (v == 0.0) {
        body[blen++] = '0';
        sink_strn(s, body, blen);
        return;
    }
    /* 计算十进制指数 e：v = m * 10^e, 1 <= m < 10 */
    int e = 0;
    double m = v;
    while (m >= 10.0) { m /= 10.0; e++; }
    while (m < 1.0) { m *= 10.0; e--; }
    /* 先按科学计数得到 prec 位有效数字 */
    double rounded = round_half_away(m * pow10i(prec - 1));
    if (rounded >= pow10i(prec)) { rounded /= 10.0; e++; }
    u64 dv = (u64)rounded;
    char digs[24];
    int dn = utoa(dv, 10, 0, digs);
    while (dn < prec) {
        for (int i = dn; i > 0; i--) digs[i] = digs[i - 1];
        digs[0] = '0';
        dn++;
    }
    if (e < -4 || e >= prec) {
        /* 科学计数：d.ddd...e±XX */
        body[blen++] = digs[0];
        int last = dn - 1;
        while (last > 0 && digs[last] == '0') last--;
        if (last > 0) {
            body[blen++] = '.';
            for (int i = 1; i <= last; i++) body[blen++] = digs[i];
        } else if (alt) {
            body[blen++] = '.';
        }
        body[blen++] = 'e';
        int ae = e < 0 ? -e : e;
        body[blen++] = e < 0 ? '-' : '+';
        if (ae < 10) body[blen++] = '0';
        char eb[8];
        int en = utoa((u64)ae, 10, 0, eb);
        for (int i = 0; i < en; i++) body[blen++] = eb[i];
    } else {
        /* 定点：整数部分 + 小数，去掉尾随 0 */
        int intlen = e + 1;
        if (intlen <= 0) {
            body[blen++] = '0';
            body[blen++] = '.';
            for (int i = 0; i < -intlen; i++) body[blen++] = '0';
            int last = dn - 1;
            while (last >= 0 && digs[last] == '0') last--;
            for (int i = 0; i <= last; i++) body[blen++] = digs[i];
            if (last < 0 && !alt) blen -= 0; /* 保留小数点后的必要 0 已在上面写出 */
        } else {
            if (intlen <= dn) {
                for (int i = 0; i < intlen; i++) body[blen++] = digs[i];
                int last = dn - 1;
                while (last >= intlen && digs[last] == '0') last--;
                if (last >= intlen) {
                    body[blen++] = '.';
                    for (int i = intlen; i <= last; i++) body[blen++] = digs[i];
                } else if (alt) {
                    body[blen++] = '.';
                }
            } else {
                for (int i = 0; i < dn; i++) body[blen++] = digs[i];
                for (int i = dn; i < intlen; i++) body[blen++] = '0';
                if (alt) body[blen++] = '.';
            }
        }
    }
    sink_strn(s, body, blen);
}

static int hi_vfmt(Sink *s, const char *fmt, va_list ap) {
    const char *p = fmt;
    while (*p) {
        if (*p != '%') { sink_put(s, *p++); continue; }
        p++;
        if (*p == '%') { sink_put(s, '%'); p++; continue; }
        int left = 0, zero = 0, alt = 0;
        for (;;) {
            if (*p == '-') { left = 1; p++; }
            else if (*p == '0') { zero = 1; p++; }
            else if (*p == '#') { alt = 1; p++; }
            else if (*p == '+' || *p == ' ') { p++; }
            else break;
        }
        int width = 0;
        while (*p >= '0' && *p <= '9') { width = width * 10 + (*p - '0'); p++; }
        int prec = -1;
        if (*p == '.') {
            p++;
            prec = 0;
            while (*p >= '0' && *p <= '9') { prec = prec * 10 + (*p - '0'); p++; }
        }
        int lng = 0;
        while (*p == 'l') { lng++; p++; }
        if (*p == 'z') { lng = 2; p++; }
        char c = *p++;
        char padc = zero && !left ? '0' : ' ';
        if (c == 'd' || c == 'i') {
            i64 v = lng >= 2 ? va_arg(ap, i64) : (i64)va_arg(ap, int);
            char num[32];
            int n = 0;
            int neg = v < 0;
            u64 uv = neg ? (u64)(-v) : (u64)v;
            n = utoa(uv, 10, 0, num);
            int total = n + (neg ? 1 : 0);
            int pad = width - total;
            if (pad > 0 && !left && padc == ' ') sink_pad(s, ' ', pad);
            if (neg) sink_put(s, '-');
            if (pad > 0 && !left && padc == '0') sink_pad(s, '0', pad);
            sink_strn(s, num, n);
            if (pad > 0 && left) sink_pad(s, ' ', pad);
        } else if (c == 'u' || c == 'x' || c == 'X' || c == 'o') {
            u64 v = lng >= 2 ? va_arg(ap, u64) : (u64)(u32)va_arg(ap, u32);
            char num[32];
            int base = (c == 'o') ? 8 : ((c == 'u') ? 10 : 16);
            int n = utoa(v, base, c == 'X', num);
            int total = n + ((alt && c == 'x') ? 2 : 0);
            int pad = width - total;
            if (pad > 0 && !left && padc == ' ') sink_pad(s, ' ', pad);
            if (alt && c == 'x') sink_strn(s, "0x", 2);
            if (pad > 0 && !left && padc == '0') sink_pad(s, '0', pad);
            sink_strn(s, num, n);
            if (pad > 0 && left) sink_pad(s, ' ', pad);
        } else if (c == 'p') {
            u64 v = (u64)(u32)(u32)(unsigned long)(void *)va_arg(ap, void *);
            char num[32];
            int n = utoa(v, 16, 0, num);
            sink_strn(s, "0x", 2);
            sink_strn(s, num, n);
        } else if (c == 's') {
            const char *str = va_arg(ap, const char *);
            if (!str) str = "(null)";
            i64 slen = strlen(str);
            int n = (int)slen;
            if (prec >= 0 && prec < n) n = prec;
            int pad = width - n;
            if (pad > 0 && !left) sink_pad(s, ' ', pad);
            sink_strn(s, str, n);
            if (pad > 0 && left) sink_pad(s, ' ', pad);
        } else if (c == 'c') {
            char ch = (char)va_arg(ap, int);
            int pad = width - 1;
            if (pad > 0 && !left) sink_pad(s, ' ', pad);
            sink_put(s, ch);
            if (pad > 0 && left) sink_pad(s, ' ', pad);
        } else if (c == 'f' || c == 'F') {
            double v = va_arg(ap, double);
            if (prec < 0) prec = 6;
            fmt_fixed(s, v, prec, width, padc, left);
        } else if (c == 'g' || c == 'G') {
            double v = va_arg(ap, double);
            int pr = prec < 0 ? 6 : prec;
            if (pr == 0) pr = 1;
            fmt_g(s, v, pr, alt);
        } else if (c == 'e' || c == 'E') {
            double v = va_arg(ap, double);
            int pr = prec < 0 ? 6 : prec;
            /* 简化：以 %g 形式输出科学计数 → 用 %g 精确到 pr+1 位 */
            fmt_g(s, v, pr + 1, 1);
        } else {
            sink_put(s, '%');
            sink_put(s, c);
        }
    }
    return s->len;
}

int printf(const char *fmt, ...) {
    va_list ap;
    Sink s;
    s.buf = 0; s.cap = 0; s.len = 0;
    va_start(ap, fmt);
    int n = hi_vfmt(&s, fmt, ap);
    va_end(ap);
    return n;
}

int sprintf(char *buf, const char *fmt, ...) {
    va_list ap;
    Sink s;
    s.buf = buf; s.cap = 1 << 30; s.len = 0;
    va_start(ap, fmt);
    int n = hi_vfmt(&s, fmt, ap);
    va_end(ap);
    if (buf) buf[n] = 0;
    return n;
}

int snprintf(char *buf, i64 cap, const char *fmt, ...) {
    va_list ap;
    Sink s;
    s.buf = buf; s.cap = (int)(cap > 0 ? cap : 0); s.len = 0;
    va_start(ap, fmt);
    int n = hi_vfmt(&s, fmt, ap);
    va_end(ap);
    if (buf && cap > 0) {
        int end = n < (int)cap ? n : (int)cap - 1;
        buf[end] = 0;
    }
    return n;
}

int putchar(int c) {
    char ch = (char)c;
    hi_wasm_write(&ch, 1);
    return c & 255;
}

int puts(const char *s) {
    i64 n = strlen(s);
    if (n > 0) hi_wasm_write(s, (int)n);
    char nl = '\n';
    hi_wasm_write(&nl, 1);
    return 0;
}

/* ---------------- 数学函数 ---------------- */
double sqrt(double x) { return __builtin_sqrt(x); }
double fabs(double x) { return x < 0 ? -x : x; }
double floor(double x) {
    double t = (double)(i64)x;
    if (x < 0 && t != x) t -= 1.0;
    return t;
}
double ceil(double x) {
    double t = (double)(i64)x;
    if (x > 0 && t != x) t += 1.0;
    return t;
}
double round(double x) { return round_half_away(x); }
double trunc(double x) { return (double)(i64)x; }

#define HI_PI 3.14159265358979323846

static double hi_sin_core(double x) {
    /* 归约到 [-pi, pi] */
    double two_pi = 2.0 * HI_PI;
    double k = x / two_pi;
    k = k >= 0 ? (double)(i64)(k + 0.5) : -(double)(i64)(-k + 0.5);
    x -= k * two_pi;
    double term = x, sum = x;
    double x2 = x * x;
    for (int i = 1; i <= 12; i++) {
        term = -term * x2 / ((2.0 * i) * (2.0 * i + 1.0));
        sum += term;
    }
    return sum;
}

double sin(double x) { return hi_sin_core(x); }
double cos(double x) { return hi_sin_core(x + HI_PI / 2.0); }
double tan(double x) { return sin(x) / cos(x); }

double exp(double x) {
    if (x > 709.0) return __builtin_inf();
    if (x < -745.0) return 0.0;
    const double ln2 = 0.6931471805599453;
    double k = round_half_away(x / ln2);
    double r = x - k * ln2;
    double term = 1.0, sum = 1.0;
    for (int i = 1; i <= 18; i++) {
        term *= r / (double)i;
        sum += term;
    }
    /* 乘 2^k */
    int ki = (int)k;
    if (ki > 0) {
        while (ki > 0) { sum *= 2.0; ki--; }
    } else {
        while (ki < 0) { sum *= 0.5; ki++; }
    }
    return sum;
}

double log(double x) {
    if (x <= 0.0) return x == 0.0 ? -__builtin_inf() : __builtin_nan("");
    int e = 0;
    while (x >= 2.0) { x *= 0.5; e++; }
    while (x < 1.0) { x *= 2.0; e--; }
    /* log(m), m in [1,2)：t = (m-1)/(m+1) */
    double t = (x - 1.0) / (x + 1.0);
    double t2 = t * t;
    double term = t, sum = 0.0;
    for (int i = 1; i <= 21; i += 2) {
        sum += term / (double)i;
        term *= t2;
    }
    return 2.0 * sum + (double)e * 0.6931471805599453;
}

double log2(double x) { return log(x) / 0.6931471805599453; }
double log10(double x) { return log(x) / 2.302585092994046; }

double pow(double x, double y) {
    if (y == 0.0) return 1.0;
    if (x == 0.0) return y > 0 ? 0.0 : __builtin_inf();
    /* 小整数指数走快速幂（负底数也正确） */
    int iy = (int)y;
    if ((double)iy == y && iy > -1000 && iy < 1000) {
        double r = 1.0;
        double b = x;
        int k = iy < 0 ? -iy : iy;
        while (k > 0) {
            if (k & 1) r *= b;
            b *= b;
            k >>= 1;
        }
        return iy < 0 ? 1.0 / r : r;
    }
    if (x < 0.0) return __builtin_nan("");
    return exp(y * log(x));
}

double asin(double x) { return __builtin_nan(""); }
double acos(double x) { return __builtin_nan(""); }
double atan(double x) { return __builtin_nan(""); }
double atan2(double y, double x) { (void)x; return y; }
double sinh(double x) { return (exp(x) - exp(-x)) / 2.0; }
double cosh(double x) { return (exp(x) + exp(-x)) / 2.0; }
double tanh(double x) { double a = exp(x), b = exp(-x); return (a - b) / (a + b); }

void exit(int code) {
    (void)code;
    __builtin_trap();
}

void abort(void) {
    __builtin_trap();
}
