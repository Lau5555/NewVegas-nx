// PC, from the repo root: cc -std=c11 -Iswitch/deko3d/include crates/wgpu-dk/native/test_reserva.c -o /tmp/test_reserva
#include "reserva.h"
#include <assert.h>
#include <stdio.h>

int main(void) {
    unsigned cases = 0;
    for (unsigned mask = 0; mask < 128; ++mask) {
        for (unsigned n = 0; n <= DK_NUM_TEXTURE_BINDINGS; ++n) {
            unsigned old = 6 * (16 + n);
            assert(binding_words(false, mask, n) == old);
            unsigned words = binding_words(true, mask, n);
            if (mask == (1u << DkStage_Vertex) || mask == (1u << DkStage_Fragment)) {
                assert(words == 16 + n);
                assert(words >= 6 && words >= 3 + n);
            } else {
                assert(words == old);
            }
            ++cases;
        }
    }
    printf("%u cases OK\n", cases);
}
