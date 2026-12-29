"""Modelo de la parte descendente de cast_ray. No necesita la consola."""
from random import Random


def recorrer(data, tabla, limite, mascara, anticipar):
    cursor = len(tabla) - 2
    cambios = []
    lineas = set()
    marcas = bytearray(256)

    def visitar(i):
        nodo = tabla[i][1]
        marcas[nodo] ^= mascara
        cambios.append((i, nodo, marcas[nodo]))

    while cursor >= 4:
        if anticipar:
            probe = data + 4 * cursor - 12
            valor = tabla[(probe - data) // 4][0]
        else:
            valor = tabla[cursor - 3][0]
        if valor <= limite:
            break
        if anticipar and probe & 48 == 48 and probe % 4096 >= 128 and probe - 128 > data:
            destino = probe - 128
            assert destino == data + (cursor - 3 - 32) * 4
            assert data < destino < probe and destino // 4096 == probe // 4096
            assert destino // 64 not in lineas
            lineas.add(destino // 64)
        for i in range(cursor, cursor - 4, -1):
            visitar(i)
        cursor -= 4
    while tabla[cursor][0] > limite:
        visitar(cursor)
        cursor -= 1
    return (cursor + 1, cambios, marcas), len(lineas)


def main():
    rng = Random(271)
    pistas = 0
    for n in range(4096):
        data = rng.randrange(1, 8192) * 4
        tabla = [(0, 0)] + sorted((rng.randrange(64), rng.randrange(256))
                                   for _ in range(n % 320)) + [(65535, 0)]
        args = data, tabla, rng.randrange(64), (17, 34, 68)[n % 3]
        original, _ = recorrer(*args, False)
        nueva, cantidad = recorrer(*args, True)
        assert original == nueva
        pistas += cantidad
    assert pistas
    print(f"4096 trazas iguales, {pistas} pistas")


if __name__ == "__main__":
    main()
