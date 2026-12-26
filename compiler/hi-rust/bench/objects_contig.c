/* 负载4a：连续 struct 数组（cache 友好的理想基线）。等价求 x+y 之和。 */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>

typedef struct { int64_t x, y; } Point;

int main(void) {
    int64_t n = 2000000;
    Point* pts = (Point*)malloc((size_t)n * sizeof(Point));
    for (int64_t i = 0; i < n; i++) {
        pts[i].x = i;
        pts[i].y = n - i;
    }
    int64_t s = 0;
    for (int64_t i = 0; i < n; i++) s += pts[i].x + pts[i].y;
    printf("%lld\n", (long long)s);
    free(pts);
    return 0;
}
