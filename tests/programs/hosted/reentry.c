// Linux RV32 glibc uses signal number 10 for SIGUSR1.
// Rivet's reduced headers do not include signal.h.
#define SIGUSR1 10
typedef void (*Handler)(int);
extern Handler signal(int, Handler);
extern int raise(int);

int observed;

int probe(int n) {
    int local = n + 2;
    if (n == 40 && raise(SIGUSR1) != 0)
        return 1;
    return local;
}

void handle(int sig) {
    observed = probe(sig);
}

int main(void) {
    signal(SIGUSR1, handle);
    int result = probe(40);
    if (observed != SIGUSR1 + 2)
        return 2;
    return result;
}
