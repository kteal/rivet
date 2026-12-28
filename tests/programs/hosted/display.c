#include <stdio.h>

int main(void) {
    char *text = "A\a\b\f\n\r\t\vB";
    for (int i = 0; text[i]; i++) {
        if (putchar(text[i]) == EOF)
            return 1;
    }
    return 0;
}
