"""Ejercita el C del puente con memoria simulada y retiros equivalentes a vallas."""
from pathlib import Path
import subprocess
import tempfile

src = (Path(__file__).resolve().parents[3] / 'crates/wgpu-dk/native/bridge.c').read_text()


def function(signature):
    i = src.index(signature)
    return src[i:src.index('\n}', i)+2]


pre = r"""
#include <assert.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
#include <stdio.h>
#include <pthread.h>
#include <stdatomic.h>
typedef uint64_t *DkMemBlock;
typedef struct Slot { struct Slot *next; } Slot;
typedef struct { pthread_mutex_t alloc_lock; Slot *free_slots[2][16]; } Context;
static Context ctx;
static pthread_mutex_t pool_lock = PTHREAD_MUTEX_INITIALIZER;
#define mutexLock(x) assert(!pthread_mutex_lock(x))
#define mutexUnlock(x) assert(!pthread_mutex_unlock(x))
static bool pool_closed;
static uint64_t live_blocks, live_bytes;
enum { block_pool_limit = 24, mappable_flags = 1, gpu_flags = 2 };
typedef struct { DkMemBlock memory; uint32_t size,flags; } ParkedBlock;
static ParkedBlock block_pool[block_pool_limit];
static uint32_t pool_count, pool_bytes;
"""
pre += src[src.rindex('typedef struct {', 0, src.index('} Buffer;')):src.index('static uint32_t idle_count, upload_reserved;')+len('static uint32_t idle_count, upload_reserved;')]
pre += r"""
static _Thread_local unsigned failures;
static void *buffer_from(void *c, uint64_t n, bool map, bool *reused) {
    assert(map && c == &ctx);
    *reused = false;
    if (failures) { --failures; return NULL; }
    Buffer *b = calloc(1,sizeof(*b));
    assert(b);
    b->ctx = c; b->pool = 1; b->size = n;
    b->memory = malloc(sizeof(n));
    assert(b->memory);
    *b->memory = n;
    __atomic_fetch_add(&live_blocks,1,__ATOMIC_RELAXED);
    __atomic_fetch_add(&live_bytes,n,__ATOMIC_RELAXED);
    return b;
}
static void dkMemBlockDestroy(DkMemBlock m) { free(m); }
static bool destroy_memory(DkMemBlock m, uint32_t flags) {
    assert(flags == mappable_flags);
    __atomic_fetch_sub(&live_blocks,1,__ATOMIC_RELAXED);
    __atomic_fetch_sub(&live_bytes,*m,__ATOMIC_RELAXED);
    free(m);
    return true;
}
"""
functions = ['static uint32_t detach_uploads(', 'static void discard_uploads(',
             'static void shed_pool(void) {', 'static void flush_pool(void) {',
             'static Buffer *upload_block(', 'void *dkp_upload_buffer(',
             'static bool release_buffer(', 'void dkp_buffer_free(', 'bool dkp_upload_free(']
post = r"""
static Buffer *request(unsigned n, bool enabled, unsigned expected) {
    uint32_t origin;
    Buffer *b = dkp_upload_buffer(&ctx,n,enabled,&origin);
    assert(origin == expected);
    if (b) assert(b->size == n && *b->memory >= n);
    return b;
}
static void empty(void) {
    assert(!live_blocks && !live_bytes && !upload_reserved && !idle_count);
}
static void *worker(void *arg) {
    (void)arg;
    for (unsigned i=0;i<4000;++i) {
        uint32_t src;
        Buffer *b = dkp_upload_buffer(&ctx,1500000+i,true,&src);
        assert(b && (src == 2 || src == 3));
        if (i%23 == 0) shed_pool();
        assert(*b->memory >= b->size && b->size == 1500000+i);
        dkp_buffer_free(b);
    }
    return NULL;
}
int main(void) {
    unsigned sizes[] = {0,255,256,1048576,1048577,2097151,2097152,2097153};
    for(unsigned on=0;on<2;++on) for(unsigned i=0;i<8;++i) {
        Buffer *b = request(sizes[i],on,3);
        assert(b->upload_2m == (on && i>=4 && i<=6));
        dkp_buffer_free(b); shed_pool(); empty();
    }
    failures=1;
    Buffer *a=request(1500000,true,3);
    assert(!a->upload_2m && *a->memory==1500000);
    dkp_buffer_free(a); empty();
    failures=2;
    assert(!request(1500000,true,0)); empty();
    a=request(1500000,true,3);
    Buffer *b=request(1600000,true,3);
    Buffer *c=request(1700000,true,3);
    assert(a!=b && b!=c && a!=c && !c->upload_2m);
    dkp_buffer_free(c);
    uint64_t bytes;
    assert(!dkp_upload_free(b,&bytes) && bytes==1600000);
    assert(request(2097152,true,2)==b);
    dkp_buffer_free(a); shed_pool();
    assert(live_blocks==1 && upload_reserved==1 && b->size==2097152);
    dkp_buffer_free(b); shed_pool(); empty();
    pthread_t threads[4];
    for(unsigned i=0;i<4;++i) assert(!pthread_create(&threads[i],NULL,worker,NULL));
    for(unsigned i=0;i<4;++i) assert(!pthread_join(threads[i],NULL));
    shed_pool(); empty();
    a=request(1500000,true,3); b=request(1500000,true,3);
    dkp_buffer_free(b); flush_pool();
    assert(live_blocks==1 && upload_reserved==1);
    dkp_buffer_free(a); empty();
    puts("OK: boundaries, failures, simulated retirement, 16000 concurrent requests, pressure and shutdown");
}
"""
if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp:
        exe = Path(tmp) / 'subidas'
        subprocess.run(['cc', '-std=c11', '-Wall', '-Wextra', '-Werror', '-pthread',
                        '-fsanitize=undefined', '-fno-sanitize-recover=all',
                        '-x', 'c', '-', '-o', exe], check=True, text=True,
                       input=pre+'\n'.join(map(function, functions))+post)
        subprocess.run([exe], check=True, timeout=30)
