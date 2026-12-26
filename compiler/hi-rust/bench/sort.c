/* 负载3：原地堆排序。与 sort.hi 完全相同的算法与数据，int64 元素。 */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>

static void sift(int64_t* a, int64_t root, int64_t sz) {
    while (1) {
        int64_t child = 2 * root + 1;
        if (child >= sz) break;
        int64_t sw = root;
        if (a[sw] < a[child]) sw = child;
        if (child + 1 < sz && a[sw] < a[child + 1]) sw = child + 1;
        if (sw == root) break;
        int64_t t = a[root]; a[root] = a[sw]; a[sw] = t;
        root = sw;
    }
}

int main(void) {
    int64_t n = 200000;
    int64_t* a = (int64_t*)malloc((size_t)n * sizeof(int64_t));
    int64_t seed = 12345;
    for (int64_t i = 0; i < n; i++) {
        seed = (seed * 1103515245 + 12345) & 2147483647;
        a[i] = seed;
    }
    for (int64_t k = n / 2 - 1; k >= 0; k--) sift(a, k, n);
    for (int64_t end = n - 1; end > 0; end--) {
        int64_t t = a[0]; a[0] = a[end]; a[end] = t;
        sift(a, 0, end);
    }
    int64_t s = 0;
    for (int64_t i = 0; i < n; i++) {
        if (i % 2 == 0) s += a[i]; else s -= a[i];
    }
    printf("%lld\n", (long long)s);
    free(a);
    return 0;
}
