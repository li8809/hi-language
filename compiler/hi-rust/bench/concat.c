/* 负载1：字符串拼接。与 concat.hi 完全相同的朴素算法：每次 malloc 新缓冲 + 旧串 memcpy + 追加 + 释放旧串。 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static char* hconcat(const char* a, const char* b) {
    size_t la = strlen(a), lb = strlen(b);
    char* buf = (char*)malloc(la + lb + 1);
    memcpy(buf, a, la);
    memcpy(buf + la, b, lb);
    buf[la + lb] = '\0';
    return buf;
}

int main(void) {
    int n = 40000;
    char* s = hconcat("", "a");
    for (int i = 0; i < n; i++) {
        char* t = hconcat(s, "abcdefghij");
        free(s);
        s = t;
    }
    printf("%zu\n", strlen(s));
    free(s);
    return 0;
}
