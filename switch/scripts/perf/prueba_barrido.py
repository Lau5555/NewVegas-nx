"""Modelos de PC. No prueban accesos reales del motor ni instrucciones de Switch."""
import math
import random
import struct


def ordenar(datos, compacta):
    # Modelo de visit_quick_sort_recursive para un arreglo totalmente legible
    # y sin escritor concurrente. Comparar también la secuencia de escrituras.
    claves = datos.copy()
    traza = []
    lecturas = 0

    def clave(x):
        return ((x & 65535) << 16) | (x >> 16)

    def antes(i, pivote, inversa):
        nonlocal lecturas
        lecturas += 1
        x = claves[i]
        if compacta:
            return (clave(x) > clave(pivote) if inversa else clave(x) < clave(pivote)), x
        a, b = (pivote, x) if inversa else (x, pivote)
        if (a & 65535) == (b & 65535):
            lecturas += 1
            return (a >> 16) < (b >> 16), None
        return (a & 65535) < (b & 65535), None

    def rango(lo, hi):
        nonlocal lecturas
        while True:
            lecturas += 1
            pivote = claves[(lo + hi) >> 1]
            i, j = lo, hi
            while True:
                while True:
                    seguir, a = antes(i, pivote, False)
                    if not seguir:
                        break
                    i += 1
                while True:
                    seguir, b = antes(j, pivote, True)
                    if not seguir:
                        break
                    j -= 1
                if i > j:
                    break
                if i != j:
                    if not compacta:
                        lecturas += 2
                        a, b = claves[i], claves[j]
                    traza.extend(((j, a), (i, b)))
                    claves[j], claves[i] = a, b
                i += 1
                j -= 1
                if i > j:
                    break
            if lo < j:
                rango(lo, j)
            if i >= hi:
                return
            lo = i

    if claves:
        rango(0, len(claves) - 1)
    assert claves == sorted(datos, key=clave)
    return traza, lecturas


def referencia(x):
    # fistp en x87.rs, redondeo simétrico con ajuste de empates.
    if not math.isfinite(x):
        return -(1 << 31)
    r = math.trunc(x)
    d = abs(x - r)
    if d > 0.5 or (d == 0.5 and r % 2):
        r += 1 if x > 0 else -1
    return r if -(1 << 31) <= r < (1 << 31) else -(1 << 31)


def candidato(x):
    # Semántica deseada antes de evaluar FCVTNS. NaN y desborde positivo
    # necesitan corrección explícita respecto de una conversión saturada.
    if not -(1 << 31) <= x < (1 << 31):
        return -(1 << 31)
    return round(x)


def main():
    rng = random.Random(268)
    for tipo in ('azar', 'empates', 'ordenado', 'iguales'):
        vieja = nueva = 0
        for n in range(256):
            datos = [rng.getrandbits(32) for _ in range(n)]
            if tipo == 'empates':
                datos = [x & 0xffff0007 for x in datos]
            elif tipo == 'ordenado':
                datos = list(range(n))
            elif tipo == 'iguales':
                datos = [0xffffffff] * n
            a, l = ordenar(datos, False)
            b, m = ordenar(datos, True)
            assert a == b and m <= l
            vieja += l
            nueva += m
        print(tipo, vieja, nueva)
    bordes = [0, 0x80000000, 1, 0x80000001, 0x7f800000, 0xff800000,
              0x7fc00001, 0x7f800001, 0x4effffff, 0x4f000000, 0xcf000000, 0xcf000001]
    for bits in bordes + [rng.getrandbits(32) for _ in range(100000)]:
        x, = struct.unpack('<f', struct.pack('<I', bits))
        assert referencia(x) == candidato(x)
    for i in range(-32768, 32768):
        assert referencia(i + 0.5) == candidato(i + 0.5)
    print('1024 arreglos y 165548 conversiones OK')


if __name__ == '__main__':
    main()
