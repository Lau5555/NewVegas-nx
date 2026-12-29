"""Modelo de selección de ejes de Havok. No ejecuta el motor ni los callbacks."""
from pathlib import Path
import random
import re
import struct

SOURCE = Path(__file__).resolve().parents[3] / "crates/engine-typed/src/havok/hkp3axissweep.rs"
FIELDS = ((8, 10), (0, 4), (2, 6))


def trace(data, moving, other, axes):
    out = []

    def load(address, size):
        value = int.from_bytes(data[address:address + size], "little")
        out.append((address, size, value))
        return value

    for mode, index in axes:
        axis = index if mode == 3 else mode
        out.append((index, FIELDS[axis]))
        if axis == 0:
            a = (load(other + 4, 4) - load(moving, 4)) & 0xffffffff
            b = (load(moving + 4, 4) - load(other, 4)) & 0xffffffff
            hit = not (a | b) & 0x80008000
        else:
            bits = 0
            for low, high in (FIELDS[(axis+1) % 3], FIELDS[(axis+2) % 3]):
                bits |= (load(other + high, 2) - load(moving + low, 2)) & 65535
                bits |= (load(moving + high, 2) - load(other + low, 2)) & 65535
            hit = not bits & 0x8000
        out.append((hit, axis == 0))
        # Cambios visibles entre ejes, incluso si los dos nodos se pisan.
        if hit:
            data[other + 1] ^= 255
    return out, data


def main():
    src = SOURCE.read_text()
    assert "const DYNAMIC_AXIS: usize = 3;" in src
    assert "run_axis!(DYNAMIC_AXIS, index);" in src
    fixed = [(int(a), int(b)) for a, b in re.findall(r"run_axis!\((\d+), (\d+)\);", src)]
    assert fixed == [(0, 0), (1, 1), (2, 2)]
    variable = [(3, i) for i in range(3)]
    rng = random.Random(271)
    for n in range(20000):
        values = [rng.getrandbits(16) for _ in range(16)]
        if n % 7 == 0:
            values = [rng.choice((0, 1, 32767, 32768, 65535))] * 16
        data = bytearray(struct.pack("<16H", *values))
        other = (0, 2, 4, 8, 16)[n % 5]
        assert trace(data.copy(), 0, other, variable) == trace(data, 0, other, fixed)
    print("20000 secuencias de ejes OK")


if __name__ == "__main__":
    main()
