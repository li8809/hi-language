/* 负载4b：指针数组，每个 struct 单独 malloc（对齐 Hi 的 [Point] 内存布局）。 */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>

typedef struct { int64_t x, y; } Point;

int main(void) {
    int64_t n = 2000000;
    Point** pts = (Point**)malloc((size_t)n * sizeof(Point*));
    for (int64_t i = 0; i < n; i++) {
        pts[i] = (Point*)malloc(sizeof(Point));
        pts[i]->x = i;
        pts[i]->y = n - i;
    }
    int64_t s = 0;
    for (int64_t i = 0; i < n; i++) s += pts[i]->x + pts[i]->y;
    printf("%lld\n", (long long)s);
    for (int64_t i = 0; i < n; i++) free(pts[i]);
    free(pts);
    return 0;
}
