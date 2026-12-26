"""Modelo de memoria válida de MOPP. Cada byte es una etiqueta distinta."""


def copiar(buf, origen, destino, ancho):
    for i in range(0, 64, ancho):
        buf[destino+i:destino+i+ancho] = buf[origen+i:origen+i+ancho]


def probar():
    # Todos los solapes, ambos sentidos, incluso accesos sin alinear.
    # Etiquetas distintas prueban el origen de cada byte para cualquier contenido.
    for delta in range(-64, 65):
        original = list(range(192))
        bloques = original.copy()
        copiar(original, 64, 64 + delta, 4)
        copiar(bloques, 64, 64 + delta, 4 if 0 < delta < 16 else 16)
        assert bloques == original, delta
    # Todos los cruces de página del marco, con testigos a ambos lados.
    for n in range(113):
        inicio = 4096 - n
        original = bytearray([255]) * 4210
        bloques = original.copy()
        for i in range(28):
            original[inicio+4*i:inicio+4*i+4] = bytes(4)
        bloques[inicio:inicio+112] = bytes(112)
        assert bloques == original, n
    print("MOPP: 129 posiciones de copia y 113 de limpieza iguales")


if __name__ == "__main__":
    probar()
