"""Cruzar ruta.csv de una pelea con perf.txt y, si existe, NVSW_TIPOS_DIBUJO=1, sin acceder a la consola."""
import argparse
import csv
import re
from collections import Counter
from itertools import accumulate
from pathlib import Path

LINEA = re.compile(r"\[tipos\] fin=(\d+) cuadros=60 total=(\d+) sin=\[([\d, ]+)\] indices=\[([\d, ]+)\] top=\[(.*)\]")
PAR = re.compile(r"\(([0-9a-f]+), \(([0-9a-f]+), ([0-9a-f]+)\)\)")


def ventanas(texto):
    salida = {}
    for linea in texto.splitlines():
        if "[tipos]" not in linea:
            continue
        m = LINEA.search(linea)
        if not m:
            raise ValueError("registro [tipos] incompleto")
        fin, total = map(int, m.group(1, 2))
        grupos = [list(map(int, g.split(","))) for g in m.group(3, 4)]
        pares = PAR.findall(m[5])
        top = {(v, p): int(n, 16) for n, v, p in pares}
        if (fin <= 0 or fin % 60 or fin in salida
                or any(len(g) != 8 or g[4:6] != [0, 0] for g in grupos)
                or sum(map(sum, grupos)) != total or sum(top.values()) > total
                or len(top) != len(pares) or len(top) > 6
                or bool(total) != bool(top) or PAR.sub("", m[5]).strip(", ")):
            raise ValueError(f"ventana inválida en {fin}")
        salida[fin] = total, grupos[0] + grupos[1], top
    return salida


def alinear(dibujos, datos, paso=60, margen=0):
    # Se ignora hasta una ventana parcial de cada extremo. Exigir coincidencia
    # de TODAS las sumas interiores, incluso si la misma escena aparece dos veces.
    prefijo = list(accumulate(dibujos, initial=0))
    candidatos = []
    for inicio in range(paso):
        totales = [prefijo[i + paso] - prefijo[i]
                   for i in range(inicio, len(dibujos) - paso + 1, paso)]
        if len(totales) < 3:
            continue
        for fin in datos:
            fines = [fin + paso * i for i in range(len(totales))]
            if all(f in datos and abs(datos[f][0] - n) <= margen for f, n in zip(fines, totales)):
                candidatos.append((fines, inicio))
    if len(candidatos) != 1:
        raise ValueError(f"{len(candidatos)} alineaciones, se requiere una sola")
    return candidatos[0]


def leer_tipos(carpeta):
    # En b266 eprintln! de Rust termina en log.txt. No mezclar dos fuentes.
    for nombre in ("log.txt", "deko3d-stderr.txt"):
        archivo = carpeta / nombre
        if archivo.exists():
            datos = ventanas(archivo.read_text(errors="replace"))
            if datos:
                return datos
    return {}


def informe(carpeta):
    with (carpeta / "ruta.csv").open() as archivo:
        filas = list(csv.DictReader(archivo))
    posiciones = [i for i, fila in enumerate(filas) if fila["tramo"].endswith("-pelea")]
    if not posiciones or posiciones != list(range(posiciones[0], posiciones[-1] + 1)):
        raise ValueError("se necesita una pelea continua")
    etiqueta, = {filas[i]["tramo"] for i in posiciones}
    dibujos = [int(filas[i]["dibujos"]) for i in posiciones]
    datos = leer_tipos(carpeta)
    perfil = {}
    for m in re.finditer(
        r"^frame (\d+): .*?medios, ([.\d]+) ms por frame.*?, ([.\d]+) draws por frame\n"
        r" .*?present: sync ([.\d]+).*?cola: ocupado .*?envio ([.\d]+).*?main espera: present ([.\d]+)",
        (carpeta / "perf.txt").read_text(errors="replace"), re.M
    ):
        fin = int(m[1])
        if fin in perfil:
            raise ValueError("varias sesiones en perf.txt")
        # Media a una decimal en 120 cuadros, hasta seis dibujos de redondeo.
        perfil[fin] = round(float(m[3]) * 120), *m.group(2, 4, 5, 6)
    if datos:
        fines, inicio = alinear(dibujos, datos)
        previo = fines[0] - 60 - inicio
        bloques = sorted(f for f in perfil if previo + 120 <= f <= previo + len(dibujos))
        for fin in bloques:
            i = fin - previo
            if abs(sum(dibujos[i-120:i]) - perfil[fin][0]) > 6:
                raise ValueError("perf y tipos sitúan la pelea en cuadros distintos")
        if not bloques:
            raise ValueError("sin bloques de perf completos")
    else:
        bloques, _ = alinear(dibujos, perfil, 120, 6)
    print(etiqueta, "fin, cuadro, sync, envío, espera del principal (ms)")
    for fin in bloques:
        print(fin, *perfil[fin][1:])
    if not datos:
        print("Sin [tipos], no se pueden atribuir los dibujos.")
        return
    cuadros = len(fines) * 60
    print(f"{etiqueta}  {fines[0]-59}–{fines[-1]}  {cuadros}/{len(posiciones)} cuadros")
    categorias = [sum(col) / cuadros for col in zip(*(datos[f][1] for f in fines))]
    print("Dibujos/cuadro, total, sin mezcla ni prueba, prueba alfa, mezcla, mezcla+prueba, ONE, ONE+prueba")
    for nombre, base in (("sin índices", 0), ("BLENDINDICES", 8)):
        grupo = categorias[base:base + 8]
        print(nombre, *(f"{v:.2f}" for v in [sum(grupo), *grupo[:4], *grupo[6:]]))
    top = Counter()
    for f in fines:
        top.update(datos[f][2])
    print("Mínimos VS/PS por cuadro (sólo los seis primeros de cada ventana)")
    for (vs, ps), n in top.most_common(10):
        print(vs, ps, f"{n / cuadros:.2f}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("carpetas", nargs="+", type=Path)
    for carpeta in parser.parse_args().carpetas:
        informe(carpeta)
