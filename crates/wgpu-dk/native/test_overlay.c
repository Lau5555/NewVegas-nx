// gcc -std=gnu11 -Wall -Wno-unused -o /tmp/t test_overlay.c && /tmp/t : SaltySD's session, with the kernel faked.
#include <assert.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
typedef uint8_t u8; typedef uint16_t u16; typedef uint32_t u32; typedef uint64_t u64;
typedef int8_t s8; typedef int64_t s64; typedef u32 Result, Handle;
typedef struct { Handle session; } Service;
typedef struct { void *map; } SharedMemory;
#define R_FAILED(r) ((r) != 0)
#define R_SUCCEEDED(r) ((r) == 0)
enum { INVALID_HANDLE = 0, Perm_Rw = 3, SfOutHandleAttr_HipcCopy = 1, InfoType_ResourceLimit = 9,
       LimitableResource_Sessions = 4, AppletOperationMode_Console = 1 };
static _Alignas(8) u8 page[4096];
static s64 used, cap;
static int raises, sm_drops, next_slot;
static bool hinted, refuse, busy;
static unsigned denied;
static bool envIsSyscallHinted(unsigned n) { return hinted && n != denied && (n == 0x30 || n == 0x31 || n == 0x7E); }
static Result svcGetInfo(u64 *o, u32 a, Handle h, u64 s) { *o = 77; return 0; }
static Result svcGetResourceLimitCurrentValue(s64 *o, Handle h, u32 w) { *o = used; return 0; }
static Result svcGetResourceLimitLimitValue(s64 *o, Handle h, u32 w) { *o = cap; return 0; }
static Result svcSetResourceLimitLimitValue(Handle h, u32 w, u64 v) {
    assert(hinted && (s64)v >= used);
    ++raises;
    if (refuse) return 0xF001;
    cap = v;
    return 0;
}
static Result svcConnectToNamedPort(Handle *h, const char *n) {
    if (busy || used >= cap) return 0x10801;
    ++used; *h = 5;
    return 0;
}
static Result svcCloseHandle(Handle h) { if (h == 5) --used; return 0; }
struct extra { bool in_send_pid; int out_handle_attrs[1]; Handle *out_handles; };
static Result reserve(u64 *offset) { *offset = next_slot; next_slot += 512; return 0; }
#define serviceDispatch(s, id, ...) ({ struct extra e_ = {__VA_ARGS__}; *e_.out_handles = 9; (Result)0; })
#define serviceDispatchInOut(s, id, in, out, ...) reserve(&(out))
#define serviceDispatchIn(s, id, in, ...) ((void)(in))
static void shmemLoadRemote(SharedMemory *m, Handle h, size_t n, int p) { m->map = page; }
static Result shmemMap(SharedMemory *m) { return 0; }
static void *shmemGetAddr(SharedMemory *m) { return m->map; }
static void shmemClose(SharedMemory *m) {}
static int appletGetOperationMode(void) { return 0; }
static u64 armGetSystemTick(void) { static u64 t; return t += 1000; }
static u64 armGetSystemTickFreq(void) { return 19200000; }
static void smExit(void) { ++sm_drops; }
#include "overlay.h"

static u32 boot(bool h, bool r, bool b, s64 u, s64 c, u32 *status) {
    memset(page, 0, sizeof(page));
    overlay_page = NULL; overlay_fps = NULL; overlay_mode = NULL;
    overlay_room = 0; overlay_fps_ours = false; raises = next_slot = 0;
    hinted = h; refuse = r; busy = b; used = u; cap = c;
    return dkp_overlay_poll(status);
}
int main(void) {
    u32 st;
    // Any of the three SVCs missing: none is called.
    for (unsigned i = 0; i < 3; ++i) {
        denied = (unsigned[]){0x30, 0x31, 0x7E}[i];
        boot(true, false, false, 1, 1, &st);
        assert(raises == 0 && cap == 1 && overlay_room == RoomForbidden);
    }
    denied = 0;
    // Our case: 1 of 1. The cap goes to 2, both blocks connect and the session is given back.
    assert(boot(true, false, false, 1, 1, &st) == 0 && (st & 3) == 3 && (st & 16) && cap == 2 && used == 1);
    dkp_overlay_frame(1280 << 16 | 720, 1280 << 16 | 720);
    assert(overlay_fps->alive == 1 && overlay_fps->frames >= 1);
    // With room already there, nothing is raised.
    assert(boot(true, false, false, 1, 2, &st) == 0 && (st & 3) == 3 && !(st & 0x70) && raises == 0);
    // Not allowed or refused: no monitor, a single try, and the game goes on as before.
    assert(boot(false, false, false, 1, 1, &st) == 0x10801 && st == 64);
    assert(dkp_overlay_poll(&st) == 0x10801 && raises == 0);
    assert(boot(true, true, false, 1, 1, &st) == 0x10801 && st == 32);
    for (int i = 0; i < 5; ++i) dkp_overlay_poll(&st);
    assert(raises == 1 && cap == 1);
    // SaltySD busy, with room of ours: nothing raised, and it connects once free.
    assert(boot(true, false, true, 1, 2, &st) == 0x10801 && st == 0 && raises == 0);
    busy = false;
    assert(dkp_overlay_poll(&st) == 0 && (st & 3) == 3);
    // Busy while full: raised once only, never climbing.
    assert(boot(true, false, true, 1, 1, &st) == 0x10801 && st == 16);
    for (int i = 0; i < 5; ++i) dkp_overlay_poll(&st);
    assert(raises == 1 && cap == 2 && sm_drops == 0);
    puts("overlay: OK");
}
