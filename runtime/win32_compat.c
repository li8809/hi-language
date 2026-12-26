/* Hi 语言 Windows 原生运行时兼容层（MSVC ABI，clang / clang-cl 可编译）
 *
 * hi 与 hic 在 Windows 上编译链接用户程序时自动附带本文件（内嵌于编译器，
 * 无需用户手动提供）。提供 Linux/POSIX 侧由 libc / libpthread 提供的符号：
 *
 *   - pthread_create / pthread_join      基于 Win32 线程（spawn 并发）
 *   - usleep                             Sleep 毫秒换算
 *   - access / close                     UCRT _access / sockets 自适应关闭
 *   - arc4random_buf                     rand_s 熵源（secure 模块）
 *   - 构造函数：WSAStartup(2.2)、stdin/stdout/stderr 二进制模式（避免 \n -> \r\n）、
 *               控制台输入输出切 UTF-8（避免中文日志乱码）
 *
 * 说明：
 *   - Hi 的 pthread_t 句柄是 i64（存 Win32 HANDLE），pthread_create 第一参数为槽指针。
 *   - close() 先尝试 closesocket；非 socket 时回退 _close —— 这样 Hi 生成的
 *     `call i32 @close(i32)` 在两端保持一致，无需改 IR 符号。
 */
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#define _CRT_SECURE_NO_WARNINGS
#define _CRT_RAND_S

#include <winsock2.h>
#include <windows.h>
#include <io.h>
#include <fcntl.h>
#include <process.h>
#include <share.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <wchar.h>

/* accept 超时路径里的并发保护（见 hi_win32_accept） */
static CRITICAL_SECTION hi_accept_cs;

/* UTF-8 → UTF-16（malloc）：Hi 字符串统一 UTF-8，Windows 宽字符 API 才能正确处理中文路径。
 * 兼容系统命令行：UCRT 的 main(argc, argv) 给的是当前 ANSI 代码页（中文系统 CP936/GBK），
 * 不是 UTF-8。因此先按严格 UTF-8 转换，失败（非法 UTF-8 字节序列）再退回 CP_ACP。 */
static wchar_t *hi_win32_u16_cp(UINT cp, DWORD flags, const char *s) {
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

static wchar_t *hi_win32_u16(const char *s) {
    if (!s) {
        return NULL;
    }
    wchar_t *w = hi_win32_u16_cp(CP_UTF8, MB_ERR_INVALID_CHARS, s);
    if (w) {
        return w;
    }
    return hi_win32_u16_cp(CP_ACP, 0, s);
}

/* ---------- /tmp 路径映射（项目约定：POSIX /tmp 映射到 Windows C:\tmp） ----------
 * 返回映射后的路径（写入 buf）；非 /tmp 路径原样返回。
 * 目标根可用 HI_WIN_TMP 覆盖；目录不存在时逐级创建。 */
static const char *hi_win32_map_path(const char *path, char *buf, size_t cap) {
    const char *rest = NULL;
    if (!path) {
        return path;
    }
    if ((path[0] == '/' || path[0] == '\\') && path[1] == 't' && path[2] == 'm' && path[3] == 'p' &&
        (path[4] == '/' || path[4] == '\\')) {
        rest = path + 5;
    } else if ((path[0] == '/' || path[0] == '\\') && path[1] == 't' && path[2] == 'm' && path[3] == 'p' &&
               path[4] == 0) {
        rest = "";
    } else {
        return path;
    }
    const char *base = getenv("HI_WIN_TMP");
    if (!base || !*base) {
        base = "C:\\tmp";
    }
    size_t bl = strlen(base);
    if (bl + 1 + strlen(rest) + 1 > cap) {
        return path;
    }
    memcpy(buf, base, bl);
    size_t n = bl;
    buf[n++] = '\\';
    for (const char *p = rest; *p && n + 1 < cap; p++) {
        buf[n++] = (*p == '/') ? '\\' : *p;
    }
    buf[n] = 0;
    /* 逐级创建父目录（忽略失败） */
    for (size_t i = bl; i < n; i++) {
        if (buf[i] == '\\' && i > 2) {
            char saved = buf[i];
            buf[i] = 0;
            wchar_t *wd = hi_win32_u16(buf);
            if (wd) {
                CreateDirectoryW(wd, NULL);
                free(wd);
            }
            buf[i] = saved;
        }
    }
    {
        wchar_t *wb = hi_win32_u16(base);
        if (wb) {
            CreateDirectoryW(wb, NULL);
            free(wb);
        }
    }
    return buf;
}

static const char *hi_win32_path(const char *path, char *buf, size_t cap) {
    const char *mapped = hi_win32_map_path(path, buf, cap);
    return mapped;
}

/* ---------- 进程启动初始化 ---------- */
__attribute__((constructor))
static void hi_win32_init(void) {
    InitializeCriticalSection(&hi_accept_cs);
    WSADATA wsa;
    WSAStartup(MAKEWORD(2, 2), &wsa);
    /* 二进制模式：Hi 程序按字节读写，输出 LF 而不是 CRLF，与 Linux 逐字节一致 */
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
    _setmode(_fileno(stderr), _O_BINARY);
    /* 控制台使用 UTF-8 代码页，保证中文 print 正常显示 */
    SetConsoleOutputCP(CP_UTF8);
    SetConsoleCP(CP_UTF8);
}

/* ---------- pthread 最小实现（spawn 只需 create / join） ---------- */
typedef struct {
    void *(*fn)(void *);
    void *arg;
} hi_win32_thread_tramp_t;

static unsigned __stdcall hi_win32_thread_entry(void *p) {
    hi_win32_thread_tramp_t t = *(hi_win32_thread_tramp_t *)p;
    free(p);
    t.fn(t.arg);
    return 0;
}

int pthread_create(uint64_t *tid, const void *attr, void *(*start_routine)(void *), void *arg) {
    (void)attr;
    if (!tid || !start_routine) {
        return 1;
    }
    hi_win32_thread_tramp_t *t = (hi_win32_thread_tramp_t *)malloc(sizeof(hi_win32_thread_tramp_t));
    if (!t) {
        return 1;
    }
    t->fn = start_routine;
    t->arg = arg;
    uintptr_t h = _beginthreadex(NULL, 0, hi_win32_thread_entry, t, 0, NULL);
    if (h == 0) {
        free(t);
        return 1;
    }
    *tid = (uint64_t)h;
    return 0;
}

int pthread_join(uint64_t tid, void **retval) {
    if (retval) {
        *retval = NULL;
    }
    if (tid == 0) {
        return 1;
    }
    HANDLE h = (HANDLE)(uintptr_t)tid;
    WaitForSingleObject(h, INFINITE);
    CloseHandle(h);
    return 0;
}

/* ---------- POSIX 小函数 ---------- */
int usleep(unsigned int usec) {
    Sleep((DWORD)((usec + 999u) / 1000u));
    return 0;
}

/* 文件接口：/tmp 路径映射后再走 UCRT。
 * 不能与 UCRT 的 fopen/open/access 同名（ucrt 静态库会报 LNK2005），
 * 故用 hi_win32_ 前缀：编译器在 Windows 上生成 IR 时把 @fopen/@open/@access
 * 重命名到这些包装（见 driver.rs 与 hic-launcher/src/main.rs）。 */
FILE *hi_win32_fopen(const char *path, const char *mode) {
    char buf[2048];
    const char *p = hi_win32_path(path, buf, sizeof(buf));
    wchar_t *wp = hi_win32_u16(p);
    wchar_t *wm = hi_win32_u16(mode);
    FILE *f = (wp && wm) ? _wfsopen(wp, wm, _SH_DENYNO) : NULL;
    free(wp);
    free(wm);
    return f;
}

int hi_win32_open(const char *path, int flags, ...) {
    char buf[2048];
    const char *p = hi_win32_path(path, buf, sizeof(buf));
    int mode = 0;
    va_list ap;
    va_start(ap, flags);
    mode = va_arg(ap, int);
    va_end(ap);
    /* POSIX 常量（O_CREAT=0x40 / O_EXCL=0x80 / O_APPEND=0x400）在 MSVC 的
     * _open 中位含义不同（0x40=_O_TEMPORARY、0x80=_O_NOINHERIT、0x400=_O_EXCL）。
     * Hi 示例与 stdlib 按 POSIX 习惯传标志；检测到 POSIX 特征位时做翻译，
     * 其余（纯 Win32 标志）原样透传并补 _O_BINARY。 */
    int posix_bits = flags & (0x40 | 0x80 | 0x400);
    int wflags;
    if (posix_bits) {
        wflags = flags & 0x3;
        if (flags & 0x40) {
            wflags |= _O_CREAT;
        }
        if (flags & 0x80) {
            wflags |= _O_EXCL;
        }
        if (flags & 0x200) {
            wflags |= _O_TRUNC;
        }
        if (flags & 0x400) {
            wflags |= _O_APPEND;
        }
        wflags |= _O_BINARY;
    } else {
        wflags = flags | _O_BINARY;
    }
    wchar_t *wp = hi_win32_u16(p);
    int fd = wp ? _wopen(wp, wflags, mode) : -1;
    free(wp);
    return fd;
}

int hi_win32_access(const char *path, int mode) {
    char buf[2048];
    const char *p = hi_win32_path(path, buf, sizeof(buf));
    wchar_t *wp = hi_win32_u16(p);
    int r = wp ? _waccess(wp, mode) : -1;
    free(wp);
    return r;
}

/* ---------- setsockopt：Linux 常量/布局 → Win32 ----------
 * Hi 的 stdlib/http.hi 按 Linux 习惯调用 setsockopt(fd, SOL_SOCKET=1, ...)：
 *   - optname 2 (SO_REUSEADDR) 传 int(4)
 *   - optname 20/21 (SO_RCVTIMEO/SO_SNDTIMEO) 传 struct timeval(16 字节：i64 秒 + i64 微秒)
 * Win32 的选项号/取值布局不同（SOL_SOCKET=0xffff，超时为 DWORD 毫秒、长度 4）。
 * 编译器在 Windows 上把 @setsockopt 重命名到本包装，这里做翻译。 */
int hi_win32_setsockopt(SOCKET s, int level, int optname, const void *optval, int optlen) {
    if (level == 1) {
        if ((optname == 20 || optname == 21) && optval && optlen >= 16) {
            unsigned long long sec = 0, usec = 0;
            memcpy(&sec, (const unsigned char *)optval, 8);
            memcpy(&usec, (const unsigned char *)optval + 8, 8);
            unsigned long long ms64 = sec * 1000ULL + usec / 1000ULL;
            if (ms64 == 0 && (sec != 0 || usec != 0)) {
                ms64 = 1;
            }
            if (ms64 > 0xffffffffULL) {
                ms64 = 0xffffffffULL;
            }
            DWORD ms = (DWORD)ms64;
            return setsockopt(s, SOL_SOCKET, optname == 20 ? SO_RCVTIMEO : SO_SNDTIMEO,
                              (const char *)&ms, (int)sizeof(ms));
        }
        if (optname == 2) {
            return setsockopt(s, SOL_SOCKET, SO_REUSEADDR, (const char *)optval, optlen);
        }
        if (optname == 9) {
            return setsockopt(s, SOL_SOCKET, SO_KEEPALIVE, (const char *)optval, optlen);
        }
        if (optname == 6) {
            return setsockopt(s, SOL_SOCKET, SO_BROADCAST, (const char *)optval, optlen);
        }
        return setsockopt(s, SOL_SOCKET, optname, (const char *)optval, optlen);
    }
    return setsockopt(s, level, optname, (const char *)optval, optlen);
}

/* ---------- signal：把 Windows 控制台事件桥接到 Hi 的 SIGINT/SIGTERM 处理 ----------
 * Hi 的 sig_stop_install() 生成 @signal(15/2, handler)。Windows 的 TerminateProcess
 * 不会投递 SIGTERM，但控制台 CTRL_C_EVENT / CTRL_BREAK_EVENT 可以。这里接管
 * signal() 注册的处理器，并安装 SetConsoleCtrlHandler 把事件转成对处理器的调用，
 * 使 http_server_stop 的优雅退出路径在 Windows 上同样可用
 * （测试端需以 CREATE_NEW_PROCESS_GROUP 启动并发送 CTRL_BREAK_EVENT）。 */
typedef void (*hi_sig_handler_t)(int);
static hi_sig_handler_t hi_sig_handlers[32];
static volatile LONG hi_sig_ctrl_installed = 0;

static BOOL WINAPI hi_win32_ctrl_handler(DWORD type) {
    if (type == CTRL_C_EVENT) {
        hi_sig_handler_t h = hi_sig_handlers[2];
        if (h) {
            h(2);
            return TRUE;
        }
        return FALSE;
    }
    if (type == CTRL_BREAK_EVENT || type == CTRL_CLOSE_EVENT) {
        hi_sig_handler_t h = hi_sig_handlers[15];
        if (h) {
            h(15);
            return TRUE;
        }
        return FALSE;
    }
    return FALSE;
}

void *hi_win32_signal(int sig, void *handler) {
    if (sig < 0 || sig >= 32) {
        return NULL;
    }
    hi_sig_handler_t prev = hi_sig_handlers[sig];
    hi_sig_handlers[sig] = (hi_sig_handler_t)handler;
    if (sig == 2 || sig == 15) {
        if (InterlockedCompareExchange(&hi_sig_ctrl_installed, 1, 0) == 0) {
            SetConsoleCtrlHandler(hi_win32_ctrl_handler, TRUE);
        }
    }
    return (void *)prev;
}

/* ---------- accept：监听 socket 的 SO_RCVTIMEO 超时 ----------
 * Windows 的 accept 不受 SO_RCVTIMEO 约束（会永久阻塞），而 Hi 的 http worker
 * 依赖 accept 超时返回 -1 来检查优雅退出标志。若监听 socket 设了接收超时，
 * 用 select + 非阻塞 accept 轮询：避免多个 worker 同时 select 被唤醒后，
 * 只有其中一个 accept 成功、其余卡死在阻塞 accept 里的竞态。 */
int hi_win32_accept(int fd, void *addr, int *addrlen) {
    SOCKET s = (SOCKET)(uintptr_t)(unsigned int)fd;
    DWORD tv = 0;
    int tvlen = (int)sizeof(tv);
    if (!(getsockopt(s, SOL_SOCKET, SO_RCVTIMEO, (char *)&tv, &tvlen) == 0 && tv > 0)) {
        SOCKET c = accept(s, (struct sockaddr *)addr, addrlen);
        return (int)c;
    }
    ULONGLONG deadline = GetTickCount64() + (ULONGLONG)tv;
    for (;;) {
        ULONGLONG now = GetTickCount64();
        if (now >= deadline) {
            WSASetLastError(WSAETIMEDOUT);
            return -1;
        }
        DWORD remain = (DWORD)(deadline - now);
        fd_set rfds;
        FD_ZERO(&rfds);
        FD_SET(s, &rfds);
        struct timeval t;
        t.tv_sec = (long)(remain / 1000u);
        t.tv_usec = (long)((remain % 1000u) * 1000u);
        int n = select(0, &rfds, NULL, NULL, &t);
        if (n == 0) {
            WSASetLastError(WSAETIMEDOUT);
            return -1;
        }
        if (n < 0) {
            return -1;
        }
        EnterCriticalSection(&hi_accept_cs);
        u_long nb = 1;
        ioctlsocket(s, FIONBIO, &nb);
        SOCKET c = accept(s, (struct sockaddr *)addr, addrlen);
        int err = (c == INVALID_SOCKET) ? WSAGetLastError() : 0;
        nb = 0;
        ioctlsocket(s, FIONBIO, &nb);
        LeaveCriticalSection(&hi_accept_cs);
        if (c != INVALID_SOCKET) {
            /* Windows 新连接会继承监听 socket 的非阻塞属性，恢复为阻塞 */
            u_long zero = 0;
            ioctlsocket(c, FIONBIO, &zero);
            return (int)c;
        }
        if (err != WSAEWOULDBLOCK) {
            WSASetLastError(err);
            return -1;
        }
        /* 连接已被其它 worker 抢走：继续等待剩余超时 */
    }
}

/* ---------- recv / send：Windows 返回 int，Hi IR 按 POSIX ssize_t(i64) 声明 ----------
 * Win32 的 recv/send 返回 int（eax），调用方 IR 按 i64 读取会让 eax 零扩展而不是
 * 符号扩展：出错时 -1 变成 4294967295，net_recv 会把它当作巨大正长度写坏内存。
 * 用包装函数显式符号扩展，并在 IR 里把 @recv/@send 改名到本包装。 */
long long hi_win32_recv(int fd, void *buf, long long len, int flags) {
    int n = recv((SOCKET)(uintptr_t)(unsigned int)fd, (char *)buf, (int)len, flags);
    return (long long)n;
}

long long hi_win32_send(int fd, const void *buf, long long len, int flags) {
    int n = send((SOCKET)(uintptr_t)(unsigned int)fd, (const char *)buf, (int)len, flags);
    return (long long)n;
}

void arc4random_buf(void *buf, size_t n) {
    unsigned char *p = (unsigned char *)buf;
    while (n > 0) {
        unsigned int r = 0;
        if (rand_s(&r) != 0) {
            r = (unsigned int)rand();
        }
        *p++ = (unsigned char)(r & 0xffu);
        n--;
    }
}

/* Hi 的 net_close 在两端都发 @close(i32)：socket 用 closesocket，其余回退 _close */
int close(int fd) {
    if (fd < 0) {
        return -1;
    }
    if (closesocket((SOCKET)(uintptr_t)(unsigned int)fd) == 0) {
        return 0;
    }
    if (WSAGetLastError() == WSAENOTSOCK) {
        return _close(fd);
    }
    return -1;
}
