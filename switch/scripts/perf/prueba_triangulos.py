"""Modelo independiente de la reutilización en 00da4aa0. Sólo Python."""
import random
import struct


def f(x):
    return struct.unpack("<f", struct.pack("<f", x))[0] if abs(x) <= 3.4028234663852886e38 or x != x else (float("-inf") if x < 0 else float("inf"))


def producto(m, dst, a, b):
    def vec(p):
        return struct.unpack_from("<4f", m, p)

    def filas():
        x, y, z = (vec(a + d) for d in (0, 16, 32))
        return [(x[i], y[i], z[i], z[j]) for i, j in enumerate((1, 3, 3))]

    def rot(p, v, t):
        def lane(i):
            return f(f(f(v[1]*t[1][i]) + f(v[0]*t[0][i])) + f(v[2]*t[2][i]))
        struct.pack_into("<4f", m, p, *(lane(i) for i in range(4)))

    t = filas()
    for d in (0, 16, 32):
        rot(dst+d, vec(b+d), t)
    delta = [f(x-y) for x, y in zip(vec(b+48), vec(a+48))]
    rot(dst+48, delta, filas())


def paso(m, dst, a, b, cache):
    if min(abs(dst-a), abs(dst-b)) < 64:
        producto(m, dst, a, b)
        return cache, False
    key = bytes(m[a:a+64] + m[b:b+64])
    if cache and key == cache[0]:
        m[dst:dst+64] = cache[1]
        return cache, True
    producto(m, dst, a, b)
    return (key, bytes(m[dst:dst+64])), False


if __name__ == "__main__":
    r = random.Random(262)
    hits = 0
    for i in range(3000):
        ref = bytearray(r.randbytes(512))
        a, b, dst = 128, r.choice([128, 131, 224, 224]), 352
        struct.pack_into("<4I", ref, a, 0, 0x80000000, 0x7fc12345, 0x7f800001)
        test = ref.copy()
        cache = None
        # Misma dirección con contenido nuevo, salida pisada por otro agente,
        # entradas parcialmente superpuestas y los dos sentidos de solape.
        for j, out in enumerate([dst, dst, dst, a+i%129-64, b+i%129-64, dst]):
            if j == 1:
                ref[dst] ^= 1
                test[dst] ^= 1
            if j == 2:
                p = r.choice([a, b]) + r.randrange(64)
                ref[p] ^= 128
                test[p] ^= 128
            producto(ref, out, a, b)
            cache, hit = paso(test, out, a, b, cache)
            if j in (1, 2):
                assert hit == (j == 1)
            assert ref == test, (i, j)
            hits += hit
    print("18 000 productos iguales en memoria, reutilizados", hits)
