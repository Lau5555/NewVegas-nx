"""Ejecuta begin del puente con registro de barreras, sin usar la GPU."""
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[3]
src = (root / 'crates/wgpu-dk/native/bridge.c').read_text()
start = src.index('static uint64_t recorded_barriers[6]')
fn = src.index('static bool begin(Command *cmd, uint32_t words) {')
begin = src[start:src.index('\n}', fn)+2]
before = r"""
#include <deko3d.h>
#include <assert.h>
#include <stdio.h>
typedef struct { bool single_start_invalidate, count_barriers; DkMemBlock descriptors; } Context;
typedef struct {
    Context *ctx;
    unsigned entries, barrier_invalidate;
    bool started, barrier_pending, copied; unsigned closing_barrier;
} Command;
static bool barrier_always_full;
enum { segment_entries = 100 };
#define require(cmd, ok) ((cmd) && (ok))
#define end_segment(cmd) false
#define reserve(cmd, n) ((n) > 0)
#define stat_hit(x) ((void)0)
#define dkMemBlockGetGpuAddr(x) 0
#define dkCmdBufBindImageDescriptorSet(c,h,n) ((void)(h))
#define dkCmdBufBindSamplerDescriptorSet(c,h,n) ((void)0)
#define dkCmdBufBarrier(c,m,f) record(m,f)
static unsigned count, flags[2], modes[2];
static void record(unsigned m, unsigned f) {
    assert(count < 2);
    modes[count] = m;
    flags[count++] = f;
}
"""
after = r"""
int main(void) {
    for (unsigned i=0; i<8192; ++i) {
        unsigned mask = i & 63;
        bool on = i & 64, started = i & 128, pending = i & 256, copy = i & 512;
        barrier_always_full = i & 1024;
        Context ctx = {.single_start_invalidate=on, .count_barriers=i & 2048};
        Command cmd = {&ctx, 0, mask, started, pending, copy, (i & 4096) && copy ? 1u + started : 0u};
        uint64_t before[6], after[6];
        dkp_barrier_stats(before);
        count=0;
        assert(begin(&cmd, 8));
        assert(count == (unsigned)(!started + pending));
        bool full = barrier_always_full || copy || (mask & DkInvalidateFlags_L2Cache);
        if (!started) {
            assert(modes[0] == DkBarrier_None);
            unsigned expected = DkInvalidateFlags_Descriptors | DkInvalidateFlags_Shader;
            if (on && pending && (mask & DkInvalidateFlags_L2Cache) && (mask & DkInvalidateFlags_Shader))
                expected = DkInvalidateFlags_Descriptors;
            assert(flags[0] == expected);
        }
        if (pending) {
            assert(flags[count-1] == mask);
            assert(modes[count-1] == (full ? DkBarrier_Full : DkBarrier_Primitives));
            assert(cmd.barrier_invalidate == 0);
        }
        dkp_barrier_stats(after);
        unsigned k = !full ? 5 : cmd.closing_barrier ? 2+cmd.closing_barrier :
                     !started ? 0 : copy ? 1 : 2;
        for (unsigned j=0;j<6;++j)
            assert(after[j]-before[j] == (pending && ctx.count_barriers && j==k));
        assert(cmd.entries == (pending && full ? 2u : 0u));
        assert(!cmd.barrier_pending && cmd.started && cmd.copied == (copy && !pending));
        count=0;
        assert(begin(&cmd,8) && !count);
    }
    puts("8192 barrier sequences OK");
}
"""
if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp:
        exe = Path(tmp) / 'inicio'
        subprocess.run(['cc', '-std=c11', '-Wall', '-Werror', '-Wextra',
                        '-I', root / 'switch/deko3d/include', '-x', 'c', '-', '-o', exe],
                       input=before+begin+after, text=True, check=True)
        subprocess.run([exe], check=True)
