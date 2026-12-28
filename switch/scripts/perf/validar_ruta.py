"""Validación offline de ruta207. Sólo lee los archivos de medición."""
import csv
import io
import math
import re
import sys
from pathlib import Path


def exigir(cond, motivo):
    if not cond:
        raise ValueError(motivo)


def resumen(filas):
    tiempos = sorted(ms for ms, _ in filas)
    n = len(tiempos)
    exigir(n, "tramo vacío")
    total = math.fsum(tiempos)
    # ruta.rs usa round() de Rust, que redondea los empates positivos hacia arriba.
    def percentil(q):
        return tiempos[int((n - 1) * q + 0.5)]
    return dict(cuadros=n, segundos=total / 1000, fps=n * 1000 / total,
                p50=percentil(.5), p95=percentil(.95), p99=percentil(.99),
                max=tiempos[-1], sobre100=sum(t > 100 for t in tiempos),
                dibujos=sum(d for _, d in filas) / n)


def validar(ruta, datos, log):
    texto = log.decode(errors="replace")
    pasos = re.findall(r"^medir\s+(\w+)\s+([\d.]+)", ruta.decode(), re.M)
    etiquetas = [k for k, _ in pasos]
    exigir(pasos and len(set(etiquetas)) == len(pasos), "ruta sin tramos únicos")
    exigir(texto.count("[ruta207] terminada") == 1 and "[ruta207] cortada" not in texto,
           "ruta cortada o sin fin único")
    lineas = re.findall(r"^\[ruta207\] tramo=([^\n]+)", texto, re.M)
    exigir([s.split()[0] for s in lineas] == etiquetas, "tramos incorrectos en log")
    exigir(texto.rfind("[ruta207] tramo=") < texto.index("[ruta207] terminada"), "fin anticipado")
    lector = csv.reader(io.StringIO(datos.decode()), strict=True)
    exigir(next(lector, []) == ["tramo", "ms", "dibujos"], "encabezado CSV")
    grupos = {}
    for nombre, ms, dibujos in lector:
        t, d = float(ms), int(dibujos)
        exigir(math.isfinite(t) and t > 0 and 0 <= d <= 0xffffffff, "cuadro inválido")
        exigir(nombre not in grupos or nombre == next(reversed(grupos)), "tramo intercalado")
        grupos.setdefault(nombre, []).append((t, d))
    exigir(list(grupos) == etiquetas, "tramos incorrectos en CSV")
    for (nombre, segundos), linea in zip(pasos, lineas):
        filas = grupos[nombre]
        r = resumen(filas)
        esperado = dict(item.split("=", 1) for item in linea.split()[1:] if "=" in item)
        exigir(-.01 <= r["segundos"] - float(segundos) <= r["max"]/1000 + .01, nombre + " duración")
        # El CSV redondea ms a centésimas. Un 100.00 puede estar a ambos lados del corte.
        for campo, valor in r.items():
            if campo == "sobre100":
                bien = valor <= int(esperado[campo]) <= valor + sum(t == 100 for t, _ in filas)
            else:
                tolerancia = {"cuadros": 0, "fps": .011, "segundos": .06}.get(campo, .056)
                bien = abs(valor - float(esperado[campo])) <= tolerancia
            exigir(bien, nombre + " no coincide en " + campo)
    return grupos


def leer(p):
    return validar(*[(p / f).read_bytes() for f in ("ruta.txt", "ruta.csv", "log.txt")])


def abba(pasadas):
    exigir(len(pasadas) == 4, "hacen falta A1 B1 B2 A2")
    exigir(all(list(x) == list(pasadas[0]) for x in pasadas), "rutas diferentes")
    tramos = {}
    for k in pasadas[0]:
        individuales = {nombre: resumen(p[k]) for nombre, p in zip(("A1", "B1", "B2", "A2"), pasadas)}
        # Cada pasada pesa lo mismo en el efecto. Conservar también los resúmenes históricos.
        a, b, c, d = (r["fps"] for r in individuales.values())
        efecto = 100 * ((b + c) / (a + d) - 1)
        ruido = {"A": 100 * (d / a - 1), "B": 100 * (c / b - 1)}
        dibujos = [r["dibujos"] for r in individuales.values()]
        motivos = []
        if max(map(abs, ruido.values())) >= abs(efecto):
            motivos.append("variación entre repeticiones igual o mayor al efecto")
        if max(dibujos) > 1.03 * min(dibujos):
            motivos.append("dibujos por cuadro difieren más de 3 %")
        if k in ("pelea", "refugio"):
            motivos.append("comparar al menos tres tandas ABBA")
        tramos[k] = dict(A=resumen(pasadas[0][k] + pasadas[3][k]),
                         B=resumen(pasadas[1][k] + pasadas[2][k]),
                         pasadas=individuales, variacion_fps_pct=efecto,
                         repeticion_pct=ruido, motivos=motivos,
                         lectura="no concluyente" if motivos else "señal preliminar")
    return tramos



if __name__ == "__main__":
    for nombre in sys.argv[1:]:
        for tramo, filas in leer(Path(nombre)).items():
            print(nombre, tramo, resumen(filas))
