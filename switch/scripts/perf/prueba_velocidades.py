"""Compara los árboles de operaciones sin redondear en la PC.

Las hojas son direcciones de palabras de 32 bits, no floats de Python.
Árboles iguales entregan los mismos operandos bit a bit y en el mismo orden
a cada operación, también con ceros con signo, infinitos y NaN.
"""


def vector(base):
    return tuple(base + offset for offset in range(0, 16, 4))


def op(signo, a, b):
    return tuple((signo, x, y) for x, y in zip(a, b))


def original(a, b, fila):
    dv = op("-", vector(a+16), vector(b+16))
    ang = op("+", op("*", vector(b+32), vector(fila+32)),
             op("*", vector(a+32), vector(fila+16)))
    x, y, z, _ = op("+", ang, op("*", dv, vector(fila)))
    return ("-", fila+12, ("+", z, ("+", y, x)))


def compartidas(a, b, fila):
    dv = op("-", vector(a+16), vector(b+16))
    wb, wa = vector(b+32), vector(a+32)

    def error(base):
        ang = op("+", op("*", wb, vector(base+32)),
                 op("*", wa, vector(base+16)))
        x, y, z, _ = op("+", ang, op("*", dv, vector(base)))
        return ("-", base+12, ("+", z, ("+", y, x)))

    return error(fila), error(fila+48)


if __name__ == "__main__":
    for a, b, fila in [(0, 128, 256), (0, 0, 128), (128, 0, 0)]:
        assert compartidas(a, b, fila) == (original(a, b, fila), original(a, b, fila+48))
    print("Contactos: mismos bits de entrada y orden de operaciones en ambas filas")
