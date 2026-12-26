"""Modelo de los intervalos y escrituras de 00d72190, sin cargar el motor."""
from random import Random

LIMIT = 1 << 32


def seguro(bodies, row, prop, stride, n):
    if n < 2 or row < 48:
        return False
    hi = row + 64*n
    end = prop + 8 + stride*(n-1)
    if max(hi, end) > LIMIT:
        return False
    return all(b+128 <= LIMIT
               and (b+128 <= row-48 or b+48 >= hi)
               and (b+128 <= prop+4 or b+48 >= end)
               for b in bodies)


def simular(m, bodies, row, prop, stride, pairs, cache):
    def leer():
        return tuple(bytes(m[b+48:b+128]) for b in bodies)

    reads = []
    saved = leer() if cache else None
    for i, paired in enumerate(pairs):
        data = saved or leer()
        reads.append(data)
        # El contenido es arbitrario. Cada lectura conserva los 160 bytes
        # exactos que recibe el cálculo SSE. Incluye señalizadores y relleno.
        m[row:row+48] = data[0][:48]
        m[prop+4:prop+8] = data[1][:4]
        if paired:
            reads.append(saved or leer())
            m[row-48:row-44] = i.to_bytes(4, "little")
            m[row-4:row] = data[0][48:52]
            m[row+44:row+52] = data[1][48:56]
        row += 64 if paired else 48
        prop += stride
    return reads, m


if __name__ == "__main__":
    r = Random(72190)
    fast = 0
    for i in range(20000):
        n = r.randrange(1, 10)
        bodies = (r.randrange(1700), r.randrange(1700))
        row, prop, stride = r.randrange(48, 1400), r.randrange(1000), r.randrange(120)
        pairs = [r.randrange(2) for _ in range(n)]
        data = bytearray(r.randbytes(2048))
        for b in bodies:
            data[b+48:b+64] = bytes.fromhex("00000000 00000080 0100807f 6745c1ff")
        ok = seguro(bodies, row, prop, stride, n)
        args = bodies, row, prop, stride, pairs
        if ok:
            fast += 1
            # Independiente del valor escrito y del contenido de la memoria.
            p = row
            for j, pair in enumerate(pairs):
                w = prop + j*stride + 4
                writes = [(p, p+48), (w, w+4)]
                if pair:
                    writes += [(p-48, p-44), (p-4, p), (p+48, p+52)]
                for start, end in writes:
                    assert all(end <= b+48 or start >= b+128 for b in bodies)
                p += 64 if pair else 48
        assert simular(data.copy(), *args, ok) == simular(data.copy(), *args, False)
    assert not seguro((0, 0), LIMIT-100, 500, 16, 2)
    assert not seguro((0, 0), 400, LIMIT-12, 16, 2)
    assert not seguro((0, LIMIT-100), 400, 500, 16, 2)
    assert not seguro((0, 0), 47, 500, 16, 2)
    print("Filas: 20 000 casos iguales, con reutilización", fast, "y 4 límites rechazados")
