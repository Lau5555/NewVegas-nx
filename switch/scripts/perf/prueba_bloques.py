"""Prueba de PC de la función C real con candado POSIX y memoria simulada."""
from pathlib import Path
import subprocess
import tempfile

bridge = Path(__file__).resolve().parents[3] / 'crates/wgpu-dk/native/bridge.c'
source = bridge.read_text()
start = source.index('static void return_command_chunks(')
func = source[start:source.index('\n}', start)+2]
before = r"""
#include <assert.h>
#include <stdint.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <stdio.h>

typedef struct CommandChunk { struct CommandChunk *previous; unsigned memory; } CommandChunk;
typedef struct { pthread_mutex_t alloc_lock; CommandChunk *free_chunks; uint32_t free_count; } Context;
typedef struct { Context *ctx; CommandChunk *chunk; } Command;
static Context pool = {PTHREAD_MUTEX_INITIALIZER, NULL, 0};
static unsigned chunk_pool_limit;
static _Thread_local unsigned locked, locks;
static atomic_uint seen[8192];
enum { gpu_flags = 1 };
static void mutexLock(pthread_mutex_t *m) {
    assert(!locked && !pthread_mutex_lock(m));
    locked = 1;
    ++locks;
}
static void mutexUnlock(pthread_mutex_t *m) {
    assert(locked && pool.free_count <= chunk_pool_limit);
    locked = 0;
    assert(!pthread_mutex_unlock(m));
}
static void destroy_memory(unsigned id, int flags) {
    assert(!locked && flags == gpu_flags && id < 8192);
    assert(atomic_fetch_add(&seen[id], 1) == 0);
}
"""
after = r"""
static Command make(unsigned first, unsigned n) {
    Command c = {&pool, NULL};
    for (unsigned i = n; i; --i) {
        CommandChunk *p = malloc(sizeof(*p));
        assert(p);
        *p = (CommandChunk){c.chunk, first+i-1};
        c.chunk = p;
    }
    return c;
}
static CommandChunk *take(void) {
    mutexLock(&pool.alloc_lock);
    CommandChunk *p = pool.free_chunks;
    if (p) {
        pool.free_chunks = p->previous;
        assert(pool.free_count);
        --pool.free_count;
    }
    mutexUnlock(&pool.alloc_lock);
    return p;
}
static void finish(unsigned n, int ordered) {
    unsigned left = pool.free_count;
    CommandChunk *p;
    while ((p = take())) {
        assert(left);
        --left;
        if (ordered) assert(p->memory == left);
        destroy_memory(p->memory, gpu_flags);
        free(p);
    }
    assert(!left && !pool.free_count);
    for (unsigned i = 0; i < n; ++i) assert(atomic_exchange(&seen[i], 0) == 1);
}
static void *give(void *arg) {
    Command *c = arg;
    return_command_chunks(c);
    assert(!c->chunk && !locked);
    return NULL;
}
static void *reuse(void *arg) {
    (void)arg;
    for (unsigned i = 0; i < 4096; ++i) {
        CommandChunk *p = take();
        if (p) {
            p->previous = NULL;
            Command c = {&pool, p};
            give(&c);
        }
    }
    return NULL;
}
int main(void) {
    unsigned cases = 0;
    for (unsigned lim = 0; lim <= 65; ++lim) {
        chunk_pool_limit = lim;
        for (unsigned n = 0; n <= 130; ++n) {
            Command c = make(0,n);
            locks = 0;
            give(&c);
            unsigned kept = n < lim ? n : lim;
            assert(pool.free_count == kept && locks == (kept+15)/16+n-kept);
            finish(n, 1);
            ++cases;
        }
    }
    for (unsigned t = 0; t < 32; ++t) {
        chunk_pool_limit = t%2 ? 512 : 17;
        pthread_t threads[5];
        Command cmds[4];
        for (unsigned i=0; i<4; ++i) {
            cmds[i] = make(i*2048, 2048);
            assert(!pthread_create(&threads[i], NULL, give, &cmds[i]));
        }
        assert(!pthread_create(&threads[4], NULL, reuse, NULL));
        for (unsigned i=0; i<5; ++i) assert(!pthread_join(threads[i], NULL));
        finish(8192, 0);
    }
    printf("%u sequential cases, 32 concurrent runs OK\n", cases);
}
"""

if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp:
        exe = Path(tmp) / 'bloques'
        subprocess.run(['cc', '-std=c11', '-Wall', '-Wextra', '-Werror', '-pthread',
                        '-x', 'c', '-', '-o', exe], input=before+func+after,
                       text=True, check=True)
        subprocess.run([exe], check=True, timeout=30)
