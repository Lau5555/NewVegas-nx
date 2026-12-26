"""Modelo de las lecturas con memoria solapada en solver::integrate."""
import random
import struct


def paso(m, base, rate, ultimo, cache):
    writes = []

    def leer(p):
        return bytes(m[p:p+16])

    def escribir(p, bits):
        writes.append((p, bits))
        m[p:p+16] = bits

    # Una misma operación con los mismos operandos da los mismos bits.
    # Dejarla opaca permite comparar también NaN con carga y ceros con signo.
    ops = []

    def op(code, a, b):
        ops.append((code, a, b))
        return struct.pack("<4I", len(ops), 0x7f800001, 0x80000000, 0)

    def carga():
        return bytes(m[rate:rate+4]) * 4

    x, y = base+64, base+80
    l, a = leer(base+16), leer(base+32)
    pl, pa = leer(x), leer(y)
    dl, da = op("-", l, pl), op("-", a, pa)
    r = carga()
    v = op("+", pl if cache else leer(x), op("*", r, dl))
    escribir(x, v)
    r = carga()
    w = op("+", op("*", r, da), pa if cache else leer(y))
    escribir(y, w)
    scale = bytes(range(16))
    if ultimo:
        escribir(x, op("*", scale, v if cache else leer(x)))
        escribir(y, op("*", w if cache else leer(y), scale))
    else:
        dl = op("+", op("+", v if cache else leer(x), dl), scale)
        da = op("+", w, da)
    escribir(base+16, dl)
    escribir(base+32, da)
    return ops, writes, m


if __name__ == "__main__":
    rng = random.Random(262)
    for i in range(10000):
        m = bytearray(rng.randbytes(256))
        base = rng.randrange(128)
        struct.pack_into("<4I", m, base+64, 0x7fc00001, 0xff800000, 0x80000000, 0)
        rate = base + i % 100
        for last in (False, True):
            assert paso(m.copy(), base, rate, last, False) == paso(m.copy(), base, rate, last, True)
    print("Integración: 20 000 trazas de operandos y escrituras iguales")
