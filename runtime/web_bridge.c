/*
 * Hi Web 运行时桥（wasm32，0.1.10 / #14 Web 绑定层）
 *
 * 作用：
 *   - 给 JS 提供向 wasm 线性内存分配/释放 UTF-8 字符串的入口
 *     （hi_web_alloc / hi_web_free，参数用 int 以匹配 wasm32 的 i32，JS 传普通 number）
 *   - 给 JS 提供调用 Hi 闭包的统一出口：
 *       hi_web_dispatch_i64(clo, arg) -> i64   事件 / fetch 等回调（fn(int) -> void）
 *       hi_web_dispatch_str(clo, arg) -> ptr   渲染函数（fn(int) -> str），返回字符串指针
 *   - 双端闭包表示不同，用编译期宏区分：
 *       Rust hi  : 闭包 = { 函数指针, env } 结构体指针，直接间接调用，返回 i64（str 打包成 i64）
 *       Hi  hic  : 闭包 = { id, env } 句柄（i64 指针），由脚本生成的 __hi_call1 分派
 */
typedef long long i64;

extern void *malloc(i64);
extern void free(void *);

/* 向 wasm 内存分配 n 字节（不做清零）；n 用 int 以便 JS 侧直接传 number */
void *hi_web_alloc(int n) {
    if (n < 0) return 0;
    return malloc((i64)n);
}

void hi_web_free(void *p) {
    if (p) free(p);
}

#ifdef HI_COMPILER_HIC
/* hic 的闭包调用器 __hi_call1 由闭包 pass 在含 fn 类型的程序中生成；使用弱引用，
 * 不使用闭包的程序里它解析为 0，不产生额外导入。 */
extern i64 __hi_call1(i64 clo, i64 arg) __attribute__((weak));

static i64 hi_web_dispatch_raw(void *clo, int arg) {
    if (!clo) return 0;
    if (!__hi_call1) return 0;
    return __hi_call1((i64)(unsigned int)(unsigned long)clo, (i64)arg);
}
#else
typedef i64 (*hi_web_clo1_t)(void *, i64);

static i64 hi_web_dispatch_raw(void *clo, int arg) {
    if (!clo) return 0;
    void **p = (void **)clo;
    hi_web_clo1_t f = (hi_web_clo1_t)p[0];
    return f(p[1], (i64)arg);
}
#endif

i64 hi_web_dispatch_i64(void *clo, int arg) {
    return hi_web_dispatch_raw(clo, arg);
}

/* 字符串闭包返回值在 i64 里打包（hi 的 ptrtoint / hic 的 __hi_pb），低 32 位即 wasm32 指针 */
int hi_web_dispatch_str(void *clo, int arg) {
    i64 r = hi_web_dispatch_raw(clo, arg);
    return (int)(unsigned int)(unsigned long long)r;
}
