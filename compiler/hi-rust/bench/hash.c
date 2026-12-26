/* 负载2：哈希表。与 hash.hi 完全相同的开放寻址 + 线性探测，key 用 i64。 */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>

int main(void) {
    int64_t n = 2000000;
    int64_t cap = 4194304;
    int64_t mask = cap - 1;
    int64_t* keys = (int64_t*)calloc((size_t)cap, sizeof(int64_t));
    int64_t* vals = (int64_t*)calloc((size_t)cap, sizeof(int64_t));
    for (int64_t i = 0; i < n; i++) {
        int64_t k = i * 7 + 1;
        int64_t h = (k * 2654435761LL) & mask;
        while (keys[h] != 0) h = (h + 1) & mask;
        keys[h] = k;
        vals[h] = k * 3;
    }
    int64_t s = 0;
    for (int64_t i = 0; i < n; i++) {
        int64_t k = i * 7 + 1;
        int64_t h = (k * 2654435761LL) & mask;
        while (keys[h] != k) h = (h + 1) & mask;
        s += vals[h];
    }
    printf("%lld\n", (long long)s);
    free(keys);
    free(vals);
    return 0;
}
