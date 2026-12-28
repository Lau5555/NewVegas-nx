"""Resume ventanas completas de una sola sesión, sin conectarse a la consola."""
import argparse
import json
from pathlib import Path

CAMPOS = "serial serial_rep con_anim luces luces_rep aciertos calculos recalculos huesos".split()


def resumir(lineas, inicio, fin):
    if not 1 <= inicio <= fin:
        raise ValueError("intervalo inválido")
    totales = dict.fromkeys(CAMPOS, 0)
    anterior = None
    ventanas = []
    for linea in lineas:
        if "[personajes] " not in linea:
            continue
        pares = linea.split("[personajes] ", 1)[1].split()
        fila = {k: int(v) for k, v in (par.split("=", 1) for par in pares)}
        if (len(fila) != len(pares) or set(fila) != {"fin", "cuadros", *CAMPOS}
                or min(fila.values()) < 0 or fila["cuadros"] != 60):
            raise ValueError("ventana inválida")
        ultimo = fila["fin"]
        if ultimo < 60 or ultimo % 60 or (anterior is not None and ultimo != anterior + 60):
            raise ValueError("sesiones mezcladas o ventanas faltantes")
        anterior = ultimo
        if ultimo - 59 < inicio or ultimo > fin:
            continue
        ventanas.append(ultimo)
        for clave in CAMPOS:
            totales[clave] += fila[clave]
    if not ventanas:
        raise ValueError("sin ventanas completas en el tramo")
    n = 60 * len(ventanas)
    llamadas = totales["aciertos"] + totales["calculos"]
    return dict(inicio=ventanas[0] - 59, fin=ventanas[-1], cuadros=n,
                por_cuadro={k: v / n for k, v in totales.items()},
                aciertos_pct=100 * totales["aciertos"] / llamadas if llamadas else None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("registro", type=Path)
    parser.add_argument("inicio", type=int)
    parser.add_argument("fin", type=int)
    args = parser.parse_args()
    with args.registro.open(encoding="utf-8", errors="replace") as f:
        print(json.dumps(resumir(f, args.inicio, args.fin), indent=2))
