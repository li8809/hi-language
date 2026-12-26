/* Hi 语言 Windows 原生网络兼容层：libcurl easy API 子集（WinHTTP 实现）
 *
 * hi / hic 的 net_get / net_post 内建发的是 curl_easy_* 调用。Windows 上
 * 不再依赖外部 libcurl：这里用系统自带的 WinHTTP 实现同一组符号，
 * 由链接器在 Windows 上自动附带（见 runtime/win32_compat.c 同级的用法）。
 *
 * 支持 codegen 实际用到的全部选项：
 *   CURLOPT_URL(10002) / WRITEFUNCTION(20011) / WRITEDATA(10001) /
 *   FOLLOWLOCATION(52) / TIMEOUT(13) / NOSIGNAL(99) / USERAGENT(10018) /
 *   POSTFIELDS(10015) / POSTFIELDSIZE(60)
 * 以及 CURLINFO_RESPONSE_CODE(2097154)（写回 64 位状态码）。
 */
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#define _CRT_SECURE_NO_WARNINGS

#include <windows.h>
#include <winhttp.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>

typedef size_t (*hi_curl_write_fn)(void *ptr, size_t size, size_t nmemb, void *userdata);

typedef struct {
    char *url;
    char *post;
    long long postlen;
    int has_post;
    long long timeout;
    long long follow;
    char *ua;
    hi_curl_write_fn wfunc;
    void *wdata;
    long long status;
} HiCurl;

static wchar_t *hi_curl_widen(const char *s) {
    if (!s) {
        return NULL;
    }
    int n = MultiByteToWideChar(CP_UTF8, 0, s, -1, NULL, 0);
    if (n <= 0) {
        n = (int)strlen(s) + 1;
        wchar_t *w = (wchar_t *)malloc((size_t)n * sizeof(wchar_t));
        if (!w) {
            return NULL;
        }
        for (int i = 0; i < n; i++) {
            w[i] = (wchar_t)(unsigned char)s[i];
        }
        return w;
    }
    wchar_t *w = (wchar_t *)malloc((size_t)n * sizeof(wchar_t));
    if (!w) {
        return NULL;
    }
    MultiByteToWideChar(CP_UTF8, 0, s, -1, w, n);
    return w;
}

void *curl_easy_init(void) {
    HiCurl *c = (HiCurl *)calloc(1, sizeof(HiCurl));
    return c;
}

void curl_easy_cleanup(void *h) {
    free(h);
}

int curl_easy_setopt(void *h, int opt, ...) {
    HiCurl *c = (HiCurl *)h;
    if (!c) {
        return 1;
    }
    va_list ap;
    va_start(ap, opt);
    switch (opt) {
    case 10002: /* CURLOPT_URL */
        c->url = (char *)va_arg(ap, void *);
        break;
    case 10001: /* CURLOPT_WRITEDATA */
        c->wdata = va_arg(ap, void *);
        break;
    case 20011: /* CURLOPT_WRITEFUNCTION */
        c->wfunc = (hi_curl_write_fn)va_arg(ap, void *);
        break;
    case 10018: /* CURLOPT_USERAGENT */
        c->ua = (char *)va_arg(ap, void *);
        break;
    case 10015: /* CURLOPT_POSTFIELDS */
        c->post = (char *)va_arg(ap, void *);
        c->has_post = 1;
        break;
    case 60: /* CURLOPT_POSTFIELDSIZE */
        c->postlen = (long long)va_arg(ap, long long);
        break;
    case 52: /* CURLOPT_FOLLOWLOCATION */
        c->follow = (long long)va_arg(ap, long long);
        break;
    case 13: /* CURLOPT_TIMEOUT */
        c->timeout = (long long)va_arg(ap, long long);
        break;
    case 99: /* CURLOPT_NOSIGNAL */
        (void)va_arg(ap, long long);
        break;
    default:
        /* 未用到的选项：忽略（返回 0 保持 codegen 路径稳定） */
        break;
    }
    va_end(ap);
    return 0;
}

int curl_easy_perform(void *h) {
    HiCurl *c = (HiCurl *)h;
    if (!c || !c->url) {
        return 3; /* CURLE_URL_MALFORMAT */
    }
    wchar_t *wurl = hi_curl_widen(c->url);
    if (!wurl) {
        return 3;
    }
    URL_COMPONENTS uc;
    memset(&uc, 0, sizeof(uc));
    uc.dwStructSize = sizeof(uc);
    wchar_t host[256];
    wchar_t upath[4096];
    wchar_t extra[4096];
    host[0] = 0;
    upath[0] = 0;
    extra[0] = 0;
    uc.lpszHostName = host;
    uc.dwHostNameLength = (DWORD)(sizeof(host) / sizeof(wchar_t));
    uc.lpszUrlPath = upath;
    uc.dwUrlPathLength = (DWORD)(sizeof(upath) / sizeof(wchar_t));
    uc.lpszExtraInfo = extra;
    uc.dwExtraInfoLength = (DWORD)(sizeof(extra) / sizeof(wchar_t));
    BOOL ok = WinHttpCrackUrl(wurl, 0, 0, &uc);
    free(wurl);
    if (!ok) {
        return 3;
    }
    int secure = (uc.nScheme == INTERNET_SCHEME_HTTPS);

    HINTERNET ses = WinHttpOpen(L"HiLang/1.9", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                                WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);
    if (!ses) {
        return 2; /* CURLE_FAILED_INIT */
    }
    int tmo_ms = (c->timeout > 0) ? (int)(c->timeout * 1000) : 30000;
    WinHttpSetTimeouts(ses, tmo_ms, tmo_ms, tmo_ms, tmo_ms);

    HINTERNET con = WinHttpConnect(ses, host, uc.nPort, 0);
    if (!con) {
        WinHttpCloseHandle(ses);
        return 7; /* CURLE_COULDNT_CONNECT */
    }

    wchar_t fullpath[8192];
    _snwprintf(fullpath, 8191, L"%ls%ls", upath, extra);
    fullpath[8191] = 0;

    DWORD flags = secure ? WINHTTP_FLAG_SECURE : 0;
    const wchar_t *method = c->has_post ? L"POST" : L"GET";
    HINTERNET req = WinHttpOpenRequest(con, method, fullpath, NULL, WINHTTP_NO_REFERER,
                                       WINHTTP_DEFAULT_ACCEPT_TYPES, flags);
    int rc = 0;
    if (!req) {
        WinHttpCloseHandle(con);
        WinHttpCloseHandle(ses);
        return 2;
    }
    if (c->follow) {
        DWORD pol = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        WinHttpSetOption(req, WINHTTP_OPTION_REDIRECT_POLICY, &pol, sizeof(pol));
    }

    /* 头部：User-Agent / POST Content-Type */
    wchar_t hdrs[1024];
    hdrs[0] = 0;
    if (c->ua) {
        wchar_t *wua = hi_curl_widen(c->ua);
        if (wua) {
            _snwprintf(hdrs, 1023, L"User-Agent: %ls\r\n", wua);
            free(wua);
        }
    }
    if (c->has_post) {
        wcscat(hdrs, L"Content-Type: application/x-www-form-urlencoded\r\n");
    }

    DWORD plen = 0;
    if (c->has_post) {
        if (c->postlen > 0) {
            plen = (DWORD)c->postlen;
        } else if (c->post) {
            plen = (DWORD)strlen(c->post);
        }
    }
    ok = WinHttpSendRequest(req,
                            hdrs[0] != 0 ? hdrs : WINHTTP_NO_ADDITIONAL_HEADERS,
                            hdrs[0] != 0 ? (DWORD)-1L : 0,
                            c->has_post ? (LPVOID)c->post : WINHTTP_NO_REQUEST_DATA,
                            plen,
                            plen,
                            0);
    if (!ok) {
        rc = 7;
    }
    if (rc == 0) {
        ok = WinHttpReceiveResponse(req, NULL);
        if (!ok) {
            rc = 7;
        }
    }
    if (rc == 0) {
        DWORD status = 0;
        DWORD slen = sizeof(status);
        WinHttpQueryHeaders(req, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                            WINHTTP_HEADER_NAME_BY_INDEX, &status, &slen,
                            WINHTTP_NO_HEADER_INDEX);
        c->status = (long long)status;
        /* 读响应体，按 curl 写回调约定交给 fwrite / 用户函数 */
        char buf[16384];
        for (;;) {
            DWORD avail = 0;
            if (!WinHttpQueryDataAvailable(req, &avail) || avail == 0) {
                break;
            }
            while (avail > 0) {
                DWORD want = avail > (DWORD)sizeof(buf) ? (DWORD)sizeof(buf) : avail;
                DWORD got = 0;
                if (!WinHttpReadData(req, buf, want, &got) || got == 0) {
                    avail = 0;
                    break;
                }
                if (c->wfunc) {
                    c->wfunc(buf, 1, (size_t)got, c->wdata);
                } else {
                    fwrite(buf, 1, (size_t)got, stdout);
                }
                avail -= got;
            }
        }
    }

    WinHttpCloseHandle(req);
    WinHttpCloseHandle(con);
    WinHttpCloseHandle(ses);
    return rc;
}

int curl_easy_getinfo(void *h, int info, void *ptr) {
    HiCurl *c = (HiCurl *)h;
    if (!c || !ptr) {
        return 1;
    }
    if (info == 2097154) { /* CURLINFO_RESPONSE_CODE */
        *(long long *)ptr = c->status;
    }
    return 0;
}

const char *curl_easy_strerror(int code) {
    switch (code) {
    case 0: return "No error";
    case 2: return "Failed initialization";
    case 3: return "URL using bad/illegal format";
    case 6: return "Couldn't resolve host name";
    case 7: return "Couldn't connect to server";
    case 28: return "Operation timed out";
    default: return "Unknown error";
    }
}
