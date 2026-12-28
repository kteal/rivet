#include <stdlib.h>

int main(void) {
    unsigned char *p = malloc(2);
    if (!p)
        return 1;
    p[0] = 10;
    p[1] = 12;
    unsigned char *grown = realloc(p, 64);
    if (!grown) {
        free(p);
        return 2;
    }
    grown[63] = 20;
    int result = grown[0] + grown[1] + grown[63];
    free(grown);
    return result;
}
