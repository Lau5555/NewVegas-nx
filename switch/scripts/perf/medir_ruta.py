"""ABBA de ruta207 sobre la tarjeta B ya instalada. Ver MEDIR-RUTA.md."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import tempfile
import time

from validar_ruta import abba, exigir, resumen, validar

RUTA = Path(__file__).with_name("ruta-abba.txt")
SAVES = "own/game/Documents/My Games/FalloutNV/Saves/"
OPCIONES = {
    "rayos": "NVSW_RAYOS_PRFM",
    "aabb": "NVSW_AABB_NEON", "ejes": "NVSW_EJES_FIJOS",
    "combinadas": "NVSW_COMBINADAS",
    "constantes": "NVSW_CONSTANTES", "directo": "NVSW_BINDING_DIRECTO",
    "riesgos": "NVSW_RIESGOS_LOCAL", "lectura": "NVSW_GRUPO_LECTURA",
    "canales": "NVSW_CANALES_VISTA", "alfa": "NVSW_ALFA_GPU",
    "grupos": "NVSW_GRUPO_TEXTURAS", "c0": "NVSW_SELECCION_C0",
    "heap": "NVSW_HEAP_CADA", "ram": "NVSW_ETAPAS_RAM",
    "precarga": "NVSW_PRECARGA_PAQUETE", "lote": "NVSW_LOTE_COMPARTIDO",
    "texkill": "NVSW_TEXKILL_VECTOR", "offsets": "NVSW_OFFSETS_LOCAL",
    "mips": "NVSW_MIPS_COMPACTOS", "mascara": "NVSW_ALFA_MASCARA",
}
ARMADOS = ("mascara", "texkill", "recortes", "c0armados")
FISICA = {
    "filas": "NVSW_CUERPOS_FILA", "velocidades": "NVSW_VELOCIDADES_PAR",
    "mopp": "NVSW_MOPP_BLOQUES", "triangulos": "NVSW_PRODUCTO_TRI",
}
ETIQUETAS = {**OPCIONES, **FISICA, "c0armados": OPCIONES["c0"], "recortes": OPCIONES["mascara"] + "+" + OPCIONES["texkill"]}
ORDENES = {"comandos.txt", "ruta.txt", "ruta.csv"}


def ruta_para(opcion):
    ruta = RUTA.read_bytes()
    if opcion not in ARMADOS:
        return ruta
    inicio = ruta.index(b"orden player.placeatme ")
    fin = ruta.index(b"mundo 6", inicio)
    return (ruta[:inicio] + b"orden player.placeatme 001689b2 4 1200 0\n"
            b"orden player.placeatme 001689b2 4 1400 0\n" + ruta[fin:])


def perfil(base, opcion, valor, carpeta):
    cambios = dict.fromkeys(OPCIONES.values(), "0")
    cambios.update(NVSW_HEAP_CADA="1", NVSW_CANALES_VISTA="1", NVSW_RUTA="1",
                   NVSW_SHADER_PREVIA="0", NV_B_GPU_TIEMPOS="0", NVSW_MEZCLA="0",
                   NVSW_SUBIDAS_CUENTA="0", NVSW_PERSONAJES="0", NVSW_FISICA_CUENTA="0", NVSW_SUENO="0", NVSW_FALTANTES_ALFA="0",
                   NV_SAVE_OUT=carpeta, NVSW_TIRONES=carpeta + "/tirones.txt")
    if opcion in FISICA or opcion in ("aabb", "ejes", "rayos"):
        cambios["NVSW_FISICA_PASOS"] = "3"
        cambios.update(dict.fromkeys(FISICA.values(), "0"))
        for nombre in ("BARRIDO_32", "INTEGRA_LOCAL", "CAJA_TERRENO", "FISICA_HILOS",
                       "BARRERAS_CUENTA", "MALLAS", "SUBIDAS_2M", "DEVOLVER_BLOQUES",
                       "RESERVA_ETAPA", "INVALIDACION_INICIAL"):
            cambios["NVSW_" + nombre] = "0"
    if opcion in ARMADOS:
        cambios["NVSW_OPACOS"] = "0"
    if opcion in ("recortes", "c0armados"):
        cambios["NV_D3D9_MUL"] = "rapida"
    if opcion == "recortes":
        cambios[OPCIONES["mascara"]] = cambios[OPCIONES["texkill"]] = str(valor)
    else:
        cambios[ETIQUETAS[opcion]] = str(valor)
    # Nunca agregar la misma clave dos veces. Conservar lo ajeno como está.
    lineas = [s for s in base.decode().splitlines() if s.partition("=")[0].strip() not in cambios]
    lineas.extend(f"{k}={v}" for k, v in cambios.items())
    return ("\n".join(lineas) + "\n").encode(), cambios


def sesion(anterior, final):
    exigir(final.startswith(anterior), "registro truncado o reemplazado")
    return final[len(anterior):]


def verificar_nro(a, esperado):
    # La copia local jamás sustituye la lectura de B. swkit calcula el hash al descargar.
    with tempfile.TemporaryDirectory(dir=".") as tmp:
        destino = Path(tmp) / "instalado.nro"
        recibido = a.kit("get", a.SD + a.B, destino)
        with destino.open("rb") as archivo:
            real = hashlib.file_digest(archivo, "sha256").hexdigest()
        exigir(real == esperado == recibido["sha256"], "NRO instalado distinto del esperado")
    return real


def libre(a):
    info = a.kit("info", "--expect-kit", "0.9.0")
    exigir(not info["alert"] and not info["lease"] and not info["title_id"], "alerta o consola ocupada")
    a.free()


def estado(a, nombre):
    p = Path(nombre)
    p.mkdir()
    for f in ("entorno.txt", "Fallout-switch.ini", "FalloutPrefs-switch.ini"):
        datos = a.read(f)
        exigir(datos, f)
        (p / f).write_bytes(datos)
    entradas = a.kit("ls", a.SD + SAVES.rstrip("/"))["entries"]
    lista = sorted((e["name"], e["size"]) for e in entradas)
    (p / "partidas").write_text(json.dumps(lista))
    exigir(any(n.lower() == "save1_exterior.fos" for n, _ in lista), "falta Save1_Exterior")
    for f in ("autosave.fos", "autosave.nvse"):
        if any(n == f for n, _ in lista):
            a.kit("get", a.SD + SAVES + f, p / f)
    (p / "cierres").write_text(json.dumps(a.kit("crashes")["reports"], sort_keys=True))
    return {f.name: f.read_bytes() for f in p.iterdir()}


def restaurar(a, base, env):
    libre(a)
    actual = a.read("entorno.txt")
    exigir(actual in (base, env), "entorno ajeno, no se sobrescribe")
    if actual != base:
        a.write("entorno.txt", base)
    exigir(a.read("entorno.txt") == base, "restauración pendiente")
    Path("entorno-restaurado").touch()


def ejecutar(a):
    a.kit("press", "A")
    time.sleep(.24)
    a.detach()
    time.sleep(12)
    fin = time.monotonic() + 640
    while time.monotonic() < fin:
        a.active()
        if "ruta.csv" in a.listing():
            time.sleep(4)
            a.active()
            return
        time.sleep(4)
    raise RuntimeError("tiempo excedido")


def lanzar(a, ruta, env, base):
    abierto = False
    try:
        a.write("ruta.txt", ruta)
        a.write("entorno.txt", env)
        libre(a)
        exigir(a.read("entorno.txt") == env and a.read("ruta.txt") == ruta, "cambio antes del inicio")
        exigir(not {"ruta.csv", "comandos.txt"} & a.listing(), "órdenes nuevas")
        a.home(Path("."))
        abierto = True
        ejecutar(a)
    finally:
        # Un error al cerrar nunca autoriza escribir mientras la aplicación siga abierta.
        try:
            if abierto:
                a.close_game(Path("."))
        finally:
            try:
                if abierto:
                    a.detach()
            finally:
                restaurar(a, base, env)


def retirar(a, ruta, csv):
    libre(a)
    exigir(a.read("ruta.txt") == ruta and a.read("ruta.csv") == csv, "archivos cambiados")
    for f, contenido in (("ruta.txt", ruta), ("ruta.csv", csv)):
        libre(a)
        exigir(a.read(f) == contenido, f + " ajeno")
        a.kit("rm", a.SD + f)
    exigir(not ORDENES & a.listing(), "limpieza incompleta")


def resumen_constantes(lineas, activo):
    patron = re.compile(
        r"\[constantes\] fin=(\d+) comparados=\[(\d+), (\d+)\] "
        r"iguales=\[(\d+), (\d+)\] bytes_omitidos=\[(\d+), (\d+)\]$")
    totales = {k: dict(comparados=0, iguales=0, bytes_omitidos=0) for k in ("vertices", "pixeles")}
    ventanas = 0
    for linea in lineas:
        if "[constantes]" not in linea:
            continue
        m = patron.search(linea)
        exigir(m is not None, "registro de constantes incompleto")
        fin, cv, cp, iv, ip, bv, bp = map(int, m.groups())
        exigir(fin % 60 == 0 and cv + cp > 0, "ventana de constantes inválida")
        for etapa, c, i, b in (("vertices", cv, iv, bv), ("pixeles", cp, ip, bp)):
            exigir(i <= c and b % 256 == 0 and 256 * i <= b <= 4096 * i,
                   "cuentas de constantes incompatibles")
            totales[etapa]["comparados"] += c
            totales[etapa]["iguales"] += i
            totales[etapa]["bytes_omitidos"] += b
        ventanas += 1
    exigir(bool(ventanas) == bool(activo), "uso de constantes no coincide con el modo")
    return dict(ventanas=ventanas, **totales)


def pasada(a, version, esperado, base, opcion, valor, carpeta):
    libre(a)
    exigir(a.kit("sysinfo")["battery"] >= 24, "batería insuficiente")
    exigir(not (ORDENES | {carpeta}) & a.listing(), "órdenes o carpeta preexistentes")
    a.home(Path("."))
    sha = verificar_nro(a, esperado)
    Path("instalado.sha256").write_text(sha + "\n")
    antes = estado(a, "antes")
    exigir(antes["entorno.txt"] == base, "entorno no coincide con la referencia")
    exigir(re.findall(rb"(?im)^\s*bTaskletActorSceneGraphUpdates\s*=\s*(\d+)", antes["Fallout-switch.ini"]) == [b"0"],
           "revisar Animaciones en tareas, no se cambia el INI")
    ruta = ruta_para(opcion)
    env, cambios = perfil(base, opcion, valor, "sdmc:/" + a.SD + carpeta)
    Path("ruta.txt").write_bytes(ruta)
    Path("medicion.txt").write_bytes(env)
    libre(a)
    archivos = a.listing()
    exigir(not (ORDENES | {carpeta}) & archivos, "consola cambió")
    perf = a.read("perf.txt") if "perf.txt" in archivos else b""
    Path("perf-antes.txt").write_bytes(perf)
    log = a.read("log.txt") if "log.txt" in archivos else b""
    Path("log-antes.txt").write_bytes(log)
    if "deko3d-stderr.txt" in archivos:
        Path("deko3d-antes.txt").write_bytes(a.read("deko3d-stderr.txt"))
    # put crea los directorios intermedios. Verificar que la salida única está vacía.
    a.write(carpeta + "/prueba.txt", b"NVRS-NX\n")
    exigir([e["name"] for e in a.kit("ls", a.SD + carpeta)["entries"]] == ["prueba.txt"],
           "salida no aislada")
    # log.txt deja de registrar al llegar a 1 MiB. Respaldar antes de rotar.
    if len(log) >= 512 * 1024:
        copia = carpeta + "/log-anterior.txt"
        a.write(copia, log)
        exigir(a.read(copia) == Path("log-antes.txt").read_bytes() == a.read("log.txt"), "respaldo")
        a.write("log.txt", b"\n")
        log = b"\n"
    exigir(a.read("entorno.txt") == base and not ORDENES & a.listing(), "estado cambió")
    lanzar(a, ruta, env, base)
    libre(a)
    final = a.read("log.txt")
    Path("log-final.txt").write_bytes(final)
    datos = a.read("ruta.csv")
    Path("ruta.csv").write_bytes(datos)
    exigir(estado(a, "despues") == antes, "cambiaron archivos o cierres")
    actual = sesion(log, final)
    Path("log.txt").write_bytes(actual)
    completo = a.read("perf.txt")
    Path("perf-final.txt").write_bytes(completo)
    Path("perf.txt").write_bytes(sesion(perf, completo))
    Path("tirones.txt").write_bytes(a.read(carpeta + "/tirones.txt"))
    # bridge.c abre stderr en modo w al crear el dispositivo.
    Path("deko3d-stderr.txt").write_bytes(a.read("deko3d-stderr.txt"))
    filas = validar(ruta, datos, actual)
    lineas = actual.decode(errors="replace").splitlines()
    exigir([l for l in lineas if "arrancando (bloque " in l] ==
           [f"[nvhost] nv-rs-switch 0.{version[1:]}: arrancando (bloque {version[1:]})"], "versión o sesión")
    for k, v in cambios.items():
        prefijo = "[nvhost] bloque 113: entorno " + k + "="
        exigir([l for l in lineas if l.startswith(prefijo)] == [prefijo + v], "entorno " + k)
    if opcion == "lote":
        usado = b"[lote] escrituras compartidas " in actual
        exigir(usado == bool(valor), "uso de lote compartido no coincide con el modo")
    if opcion == "rayos":
        exigir((b"[rayos] PRFM emitido" in actual) == bool(valor),
               "uso de precarga de rayos no coincide con el modo")
    if opcion == "ejes":
        exigir((b"[ejes] tres ejes completados" in actual) == bool(valor),
               "uso de ejes fijos no coincide con el modo")
    if opcion == "aabb":
        exigir((b"[aabb] NEON lote completado" in actual) == bool(valor),
               "uso de NEON en Havok no coincide con el modo")
    if opcion == "combinadas":
        exigir(("[combinadas] resolución reutilizada".encode() in actual) == bool(valor),
               "reutilización de combinadas no coincide con el modo")
    if opcion == "constantes":
        conteo = resumen_constantes(lineas, valor)
        Path("constantes.json").write_text(json.dumps(conteo, indent=2))
    if opcion == "directo":
        exigir((b"[binding] serie consecutiva preparada" in actual) == bool(valor),
               "preparación de binding directo no coincide con el modo")
    if opcion == "lectura":
        exigir((b"[riesgos] grupo de lectura" in actual) == bool(valor),
               "grupo de lectura no coincide con el modo")
    if opcion == "riesgos":
        exigir((b"[riesgos] tablas reutilizadas" in actual) == bool(valor),
               "reutilización de tablas no coincide con el modo")
    if opcion == "offsets":
        exigir((b"[offsets] cuatro desplazamientos locales" in actual) == bool(valor),
               "uso de desplazamientos locales no coincide con el modo")
    if opcion == "mips":
        exigir((b"[mips] niveles " in actual) == bool(valor), "uso de mips no coincide con el modo")
    compilaciones = re.findall(r"programas (?:\d+) de la caché y (\d+) compilados", "\n".join(lineas))
    Path("compilaciones.json").write_text(json.dumps(int(compilaciones[-1]) if compilaciones else None))
    Path("resumen.json").write_text(json.dumps({k: resumen(v) for k, v in filas.items()}, indent=2))
    retirar(a, ruta, datos)
    libre(a)
    return filas


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="b269 o posterior, ya instalada en B")
    parser.add_argument("opcion", choices=ETIQUETAS)
    parser.add_argument("--base", type=Path, required=True, help="entorno original esperado")
    parser.add_argument("--consola-libre", action="store_true", required=True)
    parser.add_argument("--solo-control", action="store_true", help="sólo una pasada A")
    args = parser.parse_args()
    exigir(re.fullmatch(r"b[1-9]\d{2,3}", args.version), "versión inválida")
    numero = int(args.version[1:])
    exigir(args.opcion not in ("riesgos", "lectura", "directo", "constantes", "combinadas") or numero >= 271, "opción requiere b271")
    exigir(numero >= (270 if args.opcion in ("heap", "ram", "precarga", "lote", "mips", "offsets", *ARMADOS) else 269), "opción no disponible")
    base = args.base.read_bytes()
    exigir(base.strip(), "referencia vacía")
    host = os.environ["SWITCH_HOST"]
    exigir(host and os.getenv("SYSAGENT_HOST", host) == host, "hosts distintos")
    exigir(not os.getenv("SWITCH_CONSOLE") and os.getenv("SWITCH_PORT", "6000") == "6000",
           "selección de consola ambigua")
    os.environ["SYSAGENT_HOST"] = host
    import abba_swkit as a
    exigir(a.corrida.TITULO == "05FC7BA04DE58000", "se requiere la tarjeta B")
    for f in (a.KIT, a.corrida.REFERENCIA, a.REF / "cerrar-b.jpg", a.REF / "suspendido-b.jpg"):
        exigir(f.is_file(), f)
    root = a.ROOT / "medidas"
    with (root / ".freebuff.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        _, sha = a.local(args.version)
        tanda = Path(tempfile.mkdtemp(prefix=f"ruta-{args.version}-{args.opcion}-", dir=root))
        print(tanda, flush=True)
        # Dos calentamientos fuera del análisis. En heap, A conserva el conteo normal.
        a0 = int(args.opcion == "heap")
        orden = [("A1", a0)] if args.solo_control else [
            ("WA", a0), ("WB", 1-a0), ("A1", a0), ("B1", 1-a0), ("B2", 1-a0), ("A2", a0)]
        resultados = []
        compilaciones = {}
        ruta_original = ruta_para(args.opcion)
        for etiqueta, valor in orden:
            exigir(ruta_para(args.opcion) == ruta_original, "ruta modificada durante la tanda")
            p = tanda / etiqueta
            p.mkdir()
            os.chdir(p)
            print(etiqueta, ETIQUETAS[args.opcion], valor, flush=True)
            try:
                filas = pasada(a, args.version, sha, base, args.opcion, valor, tanda.name + "-" + etiqueta)
            except BaseException as error:
                msg = "entorno verificado" if Path("entorno-restaurado").exists() else "verificar HOME y entorno"
                print("Tanda detenida", p, msg, error, flush=True)
                raise
            if not etiqueta.startswith("W"):
                resultados.append(filas)
                compilaciones[etiqueta] = json.loads(Path("compilaciones.json").read_text())
        if not args.solo_control:
            salida = abba(resultados)
            for tramo, r in salida.items():
                if any(n != 0 for n in compilaciones.values()):
                    r["motivos"].append("compilaciones o recuento desconocido")
                    r["lectura"] = "no concluyente"
                print(tramo, f'{r["variacion_fps_pct"]:+.2f}%', r["lectura"], *r["motivos"])
            informe = {"tramos": salida, "compilaciones_ultimo_informe": compilaciones,
                       "variable": ETIQUETAS[args.opcion], "A": a0, "B": 1-a0}
            if any(n != 0 for n in compilaciones.values()):
                informe["aviso"] = "Compilaciones o recuento desconocido. No atribuir el cambio sólo a la opción."
                print(informe["aviso"])
            (tanda / "abba.json").write_text(json.dumps(informe, indent=2))
        print("HOME y entorno verificados", flush=True)


if __name__ == "__main__":
    main()
