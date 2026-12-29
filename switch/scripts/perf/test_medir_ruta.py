"""Pruebas sin red. No importar swkit ni ejecutar un lanzamiento real."""
import hashlib
import json
import sys
from types import SimpleNamespace
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import medir_ruta as m
from validar_ruta import abba, resumen, validar

BASE = b"NVSW_CANALES_VISTA=0\nNV_SAVE_OUT=original\n"
RUTA = b"medir sitio 1\n"
CSV = b"tramo,ms,dibujos\n" + b"sitio,50.00,200\n" * 20
LOG = (b"[ruta207] tramo=sitio cuadros=20 segundos=1.0 fps=20.00 p50=50.0 p95=50.0 "
       b"p99=50.0 max=50.0 sobre100=0 dibujos=200.0 fin=0,0,0,0\n[ruta207] terminada\n")


class Consola:
    SD = "switch/prueba/"
    B = "b.nro"
    ocupada = False

    def __init__(self):
        self.archivos = {"entorno.txt": BASE, self.B: b"NRO", "perf.txt": b"viejo",
                         "Fallout-switch.ini": b"bTaskletActorSceneGraphUpdates=0", "FalloutPrefs-switch.ini": b"prefs",
                         "log.txt": b"x" * 524288}
        self.sha = hashlib.sha256(self.archivos[self.B]).hexdigest()

    def free(self):
        if self.ocupada:
            raise RuntimeError("ocupada")

    def home(self, carpeta):
        self.free()

    def listing(self):
        return {s.split("/")[0] for s in self.archivos}

    def write(self, f, b):
        self.free()
        self.archivos[f] = b

    def read(self, f):
        return self.archivos[f]

    def kit(self, op, *args):
        if op == "info":
            return dict(alert=False, lease=None, title_id=None)
        if op == "sysinfo":
            return dict(battery=90)
        if op == "crashes":
            return dict(reports=[])
        nombre = args[0].removeprefix(self.SD)
        if op == "get":
            data = self.read(nombre)
            Path(args[1]).write_bytes(data)
            return dict(sha256=hashlib.sha256(data).hexdigest())
        if op == "ls":
            if nombre == m.SAVES.rstrip("/"):
                return dict(entries=[dict(name="Save1_Exterior.fos", size=100)])
            return dict(entries=[dict(name="prueba.txt")])
        if op == "rm":
            self.free()
            del self.archivos[nombre]
            return {}
        raise AssertionError(op)

    def juego(self):
        self.ocupada = True
        env = self.read("entorno.txt")
        self.archivos["log.txt"] += (b"[nvhost] nv-rs-switch 0.269: arrancando (bloque 269)\n"
            + b"".join(b"[nvhost] bloque 113: entorno " + x + b"\n" for x in env.splitlines()) + LOG)
        self.archivos.update({"ruta.csv": CSV, "prueba/tirones.txt": b"nuevo",
                              "deko3d-stderr.txt": b"nuevo", "perf.txt": b"viejohoy"})

    def close_game(self, carpeta):
        self.ocupada = False

    def detach(self):
        pass


class TestRuta(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp.name)
        self.a = Consola()

    def pasada(self, opcion="c0"):
        with patch.object(m, "ejecutar", lambda a: a.juego()), patch.object(m, "RUTA", Path("plan")):
            Path("plan").write_bytes(RUTA)
            return m.pasada(self.a, "b269", self.a.sha, BASE, opcion, 1, "prueba")

    def test_tanda_completa_sin_consola(self):
        root = Path.cwd()
        (root / "medidas").mkdir()
        for f in ("cerrar-b.jpg", "suspendido-b.jpg", "kit", "referencia"):
            (root / f).touch()
        (root / "base").write_bytes(BASE)
        (root / "plan").write_bytes(RUTA)
        a = self.a
        a.ROOT = a.REF = root
        a.KIT = root / "kit"
        a.corrida = SimpleNamespace(TITULO="05FC7BA04DE58000", REFERENCIA=root / "referencia")
        a.local = lambda version: (None, a.sha)
        def simular(c):
            c.juego()
            c.archivos[Path.cwd().parent.name+"-"+Path.cwd().name+"/tirones.txt"] = b"sesion"
        with (patch.dict(sys.modules, {"abba_swkit": a}),
              patch.dict(os.environ, {"SWITCH_HOST": "mock"}, clear=True),
              patch.object(sys, "argv", ["medir_ruta.py", "b269", "c0", "--base", "base", "--consola-libre"]),
              patch.object(m, "RUTA", root / "plan"), patch.object(m, "ejecutar", simular)):
            m.main()
        tanda = Path.cwd().parent
        salida = json.loads((tanda / "abba.json").read_text())
        self.assertEqual(salida["tramos"]["sitio"]["A"]["cuadros"], 40)
        self.assertEqual(salida["tramos"]["sitio"]["variacion_fps_pct"], 0)
        self.assertEqual(len(list(tanda.glob("*/instalado.sha256"))), 6)
        self.assertEqual(a.read("entorno.txt"), BASE)

    def test_recortes_conjuntos(self):
        self.assertEqual(m.ruta_para("recortes"), m.ruta_para("mascara"))
        base = BASE + b"NV_D3D9_MUL=d3d9\nNVSW_ALFA_MASCARA=1\nNVSW_TEXKILL_VECTOR=0\n"
        for valor in (0, 1):
            env, cambios = m.perfil(base, "recortes", valor, "salida")
            for modo in ("mascara", "texkill"):
                clave = m.OPCIONES[modo]
                self.assertEqual(cambios[clave], str(valor))
                self.assertEqual(env.count((clave + "=").encode()), 1)
            self.assertEqual(cambios["NV_D3D9_MUL"], "rapida")
            self.assertEqual(cambios["NVSW_CANALES_VISTA"], "1")
            self.assertEqual(cambios["NVSW_ALFA_GPU"], "0")
            self.assertEqual(cambios["NVSW_OPACOS"], "0")
            self.assertNotIn(b"recortes=", env)

    def test_texkill_aislado(self):
        self.assertEqual(m.ruta_para("texkill"), m.ruta_para("mascara"))
        for modo, otro in [("texkill", "mascara"), ("mascara", "texkill")]:
            _, cambios = m.perfil(BASE, modo, 1, "salida")
            self.assertEqual(cambios[m.OPCIONES[modo]], "1")
            self.assertEqual(cambios[m.OPCIONES[otro]], "0")

    def test_c0armados_solo_cambia_el_lector(self):
        self.assertEqual(m.ruta_para("c0armados"), m.ruta_para("mascara"))
        self.assertEqual(m.ruta_para("c0"), m.RUTA.read_bytes())
        base = BASE + b"NVSW_SELECCION_C0=1\nNV_D3D9_MUL=d3d9\n"
        a, b = [m.perfil(base, "c0armados", v, "salida") for v in (0, 1)]
        self.assertEqual({k for k in a[1] if a[1][k] != b[1][k]}, {"NVSW_SELECCION_C0"})
        for v, (env, cambios) in enumerate((a, b)):
            self.assertEqual(env.count(b"NVSW_SELECCION_C0="), 1)
            self.assertEqual(cambios["NVSW_SELECCION_C0"], str(v))
            self.assertEqual(cambios["NV_D3D9_MUL"], "rapida")
            self.assertEqual(cambios["NVSW_ALFA_MASCARA"], "0")
            self.assertEqual(cambios["NVSW_TEXKILL_VECTOR"], "0")

    def test_mascara_armados(self):
        ruta = m.ruta_para("mascara")
        self.assertEqual(ruta.count(b"placeatme"), 2)
        self.assertEqual(ruta.count(b"placeatme 001689b2 4 "), 2)
        self.assertEqual(m.ruta_para("mips"), m.RUTA.read_bytes())
        for valor in (0, 1):
            _, cambios = m.perfil(BASE, "mascara", valor, "salida")
            self.assertEqual(cambios["NVSW_ALFA_MASCARA"], str(valor))
            self.assertEqual(cambios["NVSW_ALFA_GPU"], "0")
            self.assertEqual(cambios["NVSW_OPACOS"], "0")

    def test_mips_sin_marca_no_se_admiten(self):
        with self.assertRaisesRegex(ValueError, "uso de mips"):
            self.pasada("mips")
        self.assertIn("ruta.csv", self.a.listing())

    def test_mips_con_marca_validan_la_pasada(self):
        with patch(__name__ + ".LOG", b"[mips] niveles 1, relleno diferido 248 B, transferidos sin duplicar 8 B\n" + LOG):
            self.assertEqual(len(self.pasada("mips")["sitio"]), 20)

    def test_constantes_por_etapa(self):
        linea = "[constantes] fin=60 comparados=[7, 10] iguales=[2, 3] bytes_omitidos=[512, 1536]"
        r = m.resumen_constantes([linea, linea.replace("fin=60", "fin=120")], 1)
        self.assertEqual(r["vertices"]["bytes_omitidos"], 1024)
        self.assertEqual(r["pixeles"]["iguales"], 6)
        with patch(__name__ + ".LOG", linea.encode() + b"\n" + LOG):
            self.pasada("constantes")
            self.assertEqual(json.loads(Path("constantes.json").read_text())["ventanas"], 1)

    def test_constantes_incoherentes(self):
        linea = "[constantes] fin=60 comparados=[1, 0] iguales=[1, 0] bytes_omitidos=[256, 0]"
        for filas, modo in [([], 1), ([linea], 0), ([linea[:-1]], 1),
                            ([linea.replace("256", "255")], 1),
                            ([linea.replace("iguales=[1", "iguales=[2")], 1)]:
            with self.assertRaises(ValueError):
                m.resumen_constantes(filas, modo)
        self.assertEqual(m.resumen_constantes([], 0)["ventanas"], 0)

    def test_fisica_aislada(self):
        modos = {"filas": "NVSW_CUERPOS_FILA", "velocidades": "NVSW_VELOCIDADES_PAR",
                 "mopp": "NVSW_MOPP_BLOQUES", "triangulos": "NVSW_PRODUCTO_TRI"}
        claves = (*modos.values(), "NVSW_RAYOS_PRFM", "NVSW_CAJA_TERRENO")
        base = BASE + "".join(f"{k}=1\n" for k in claves).encode()
        for modo, clave in modos.items():
            with self.subTest(modo=modo):
                _, a = m.perfil(base, modo, 0, "salida")
                texto, b = m.perfil(base, modo, 1, "salida")
                self.assertEqual([k for k in a if a[k] != b[k]], [clave])
                self.assertEqual(b[clave], "1")
                for k in claves:
                    self.assertEqual(a[k], "0")
                    self.assertEqual(texto.count((k + "=").encode()), 1)
                self.assertEqual(b["NVSW_FISICA_PASOS"], "3")
                self.assertEqual(m.ruta_para(modo), m.RUTA.read_bytes())
                Path(modo).mkdir()
                os.chdir(modo)
                self.a = Consola()
                self.assertEqual(len(self.pasada(modo)["sitio"]), 20)
                os.chdir("..")
        _, otros = m.perfil(base, "c0", 0, "salida")
        for clave in modos.values():
            self.assertNotIn(clave, otros)

    def test_rayos_aislado(self):
        base = BASE + b"NVSW_EJES_FIJOS=1\nNVSW_RAYOS_PRFM=1\n"
        _, a = m.perfil(base, "rayos", 0, "salida")
        _, b = m.perfil(base, "rayos", 1, "salida")
        self.assertEqual([k for k in a if a[k] != b[k]], ["NVSW_RAYOS_PRFM"])
        self.assertEqual(b["NVSW_EJES_FIJOS"], "0")
        self.assertEqual(b["NVSW_AABB_NEON"], "0")
        self.assertEqual(b["NVSW_FISICA_PASOS"], "3")
        with self.assertRaisesRegex(ValueError, "precarga de rayos"):
            self.pasada("rayos")

    def test_rayos_con_uso(self):
        with patch(__name__ + ".LOG", b"[rayos] PRFM emitido\n" + LOG):
            self.assertEqual(len(self.pasada("rayos")["sitio"]), 20)

    def test_ejes_aislado(self):
        base = BASE + b"NVSW_AABB_NEON=1\nNVSW_VELOCIDADES_PAR=1\n"
        _, a = m.perfil(base, "ejes", 0, "salida")
        _, b = m.perfil(base, "ejes", 1, "salida")
        self.assertEqual([k for k in a if a[k] != b[k]], ["NVSW_EJES_FIJOS"])
        self.assertEqual(b["NVSW_VELOCIDADES_PAR"], "0")
        self.assertEqual(b["NVSW_AABB_NEON"], "0")
        self.assertEqual(b["NVSW_FISICA_PASOS"], "3")
        with self.assertRaisesRegex(ValueError, "uso de ejes fijos"):
            self.pasada("ejes")

    def test_ejes_con_uso(self):
        with patch(__name__ + ".LOG", b"[ejes] tres ejes completados\n" + LOG):
            self.assertEqual(len(self.pasada("ejes")["sitio"]), 20)

    def test_aabb_aislado(self):
        base = BASE + b"NVSW_BARRIDO_32=1\nNVSW_AABB_NEON=1\n"
        _, a = m.perfil(base, "aabb", 0, "salida")
        _, b = m.perfil(base, "aabb", 1, "salida")
        self.assertEqual([k for k in a if a[k] != b[k]], ["NVSW_AABB_NEON"])
        self.assertEqual(b["NVSW_BARRIDO_32"], "0")
        self.assertEqual(b["NVSW_FISICA_CUENTA"], "0")
        self.assertEqual(b["NVSW_FISICA_PASOS"], "3")

    def test_aabb_sin_uso(self):
        with self.assertRaisesRegex(ValueError, "NEON en Havok"):
            self.pasada("aabb")

    def test_aabb_con_uso(self):
        with patch(__name__ + ".LOG", b"[aabb] NEON lote completado\n" + LOG):
            self.assertEqual(len(self.pasada("aabb")["sitio"]), 20)

    def test_combinadas_sin_uso(self):
        with self.assertRaisesRegex(ValueError, "reutilización de combinadas"):
            self.pasada("combinadas")

    def test_combinadas_aislado(self):
        _, cambios = m.perfil(BASE, "combinadas", 1, "salida")
        for otra in ("directo", "riesgos", "lectura", "constantes", "grupos"):
            self.assertEqual(cambios[m.OPCIONES[otra]], "0")
        with patch(__name__ + ".LOG", "[combinadas] resolución reutilizada\n".encode() + LOG):
            self.assertEqual(len(self.pasada("combinadas")["sitio"]), 20)

    def test_directo_aislado(self):
        _, cambios = m.perfil(BASE, "directo", 1, "salida")
        self.assertEqual(cambios["NVSW_GRUPO_LECTURA"], "0")
        self.assertEqual(cambios["NVSW_RIESGOS_LOCAL"], "0")
        with patch(__name__ + ".LOG", b"[binding] serie consecutiva preparada\n" + LOG):
            self.assertEqual(len(self.pasada("directo")["sitio"]), 20)

    def test_directo_sin_marca(self):
        with self.assertRaisesRegex(ValueError, "binding directo"):
            self.pasada("directo")

    def test_lectura_aislada(self):
        _, cambios = m.perfil(BASE, "lectura", 1, "salida")
        self.assertEqual(cambios["NVSW_RIESGOS_LOCAL"], "0")
        with patch(__name__ + ".LOG", b"[riesgos] grupo de lectura\n" + LOG):
            self.assertEqual(len(self.pasada("lectura")["sitio"]), 20)

    def test_lectura_sin_marca(self):
        with self.assertRaisesRegex(ValueError, "grupo de lectura"):
            self.pasada("lectura")

    def test_riesgos_necesita_evidencia(self):
        with self.assertRaisesRegex(ValueError, "reutilización de tablas"):
            self.pasada("riesgos")

    def test_riesgos_con_marca(self):
        with patch(__name__ + ".LOG", b"[riesgos] tablas reutilizadas\n" + LOG):
            self.assertEqual(len(self.pasada("riesgos")["sitio"]), 20)

    def test_offsets_necesita_evidencia(self):
        with self.assertRaisesRegex(ValueError, "desplazamientos locales"):
            self.pasada("offsets")

    def test_offsets_con_marca(self):
        with patch(__name__ + ".LOG", b"[offsets] cuatro desplazamientos locales\n" + LOG):
            self.assertEqual(len(self.pasada("offsets")["sitio"]), 20)

    def test_lote_necesita_evidencia_de_uso(self):
        with self.assertRaisesRegex(ValueError, "lote compartido"):
            self.pasada("lote")
        self.assertIn("ruta.csv", self.a.listing())
        self.assertEqual(self.a.read("entorno.txt"), BASE)

    def test_sesion_completa(self):
        self.assertEqual(len(self.pasada()["sitio"]), 20)
        self.assertEqual(self.a.read("entorno.txt"), BASE)
        self.assertEqual(Path("perf.txt").read_bytes(), b"hoy")
        self.assertEqual(self.a.read("prueba/log-anterior.txt"), b"x"*524288)
        self.assertFalse(m.ORDENES & self.a.listing())

    def test_nro_distinto_aunque_haya_copia(self):
        Path("readback.nro").write_bytes(b"NRO")
        self.a.archivos[self.a.B] = b"otro"
        with self.assertRaisesRegex(ValueError, "NRO"):
            self.pasada()
        self.assertNotIn("prueba", self.a.listing())

    def test_corte_no_retira_csv(self):
        with patch(__name__ + ".LOG", LOG.replace(b"terminada", b"cortada")):
            with self.assertRaisesRegex(ValueError, "cortada"):
                self.pasada()
        self.assertIn("ruta.csv", self.a.listing())
        self.assertEqual(self.a.read("entorno.txt"), BASE)

    def test_orden_ajena(self):
        self.a.write("comandos.txt", b"otro")
        with self.assertRaises(ValueError):
            self.pasada()
        self.assertEqual(self.a.read("comandos.txt"), b"otro")
        self.assertNotIn("prueba", self.a.listing())

    def test_control_aislado(self):
        for opcion, clave in m.OPCIONES.items():
            perfiles = [m.perfil(BASE, opcion, i, "aislada") for i in (0, 1)]
            self.assertEqual([k for k in perfiles[0][1] if perfiles[0][1][k] != perfiles[1][1][k]], [clave])
            for env, c in perfiles:
                self.assertEqual(c["NV_SAVE_OUT"], "aislada")
                self.assertEqual(c["NVSW_PERSONAJES"], "0")
                self.assertEqual(c["NVSW_SUBIDAS_CUENTA"], "0")
                self.assertEqual(env.count(b"NV_SAVE_OUT="), 1)
                self.assertNotIn(b"original", env)

    def test_falla_cierre_ocupada(self):
        with patch.object(self.a, "close_game", side_effect=RuntimeError("cierre")):
            with self.assertRaises(RuntimeError):
                self.pasada()
        self.assertNotEqual(self.a.read("entorno.txt"), BASE)
        self.assertFalse(Path("entorno-restaurado").exists())
        self.assertIn("ruta.csv", self.a.listing())

    def test_falla_cierre_pero_home_libre(self):
        def fallo(_):
            self.a.ocupada = False
            raise RuntimeError("cierre")
        with patch.object(self.a, "close_game", fallo):
            with self.assertRaisesRegex(RuntimeError, "cierre"):
                self.pasada()
        self.assertEqual(self.a.read("entorno.txt"), BASE)
        self.assertIn("ruta.csv", self.a.listing())

    def test_no_pisar_cambios(self):
        self.a.write("entorno.txt", b"otro")
        with self.assertRaises(ValueError):
            m.restaurar(self.a, BASE, b"prueba")
        self.assertEqual(self.a.read("entorno.txt"), b"otro")
        self.a.write("ruta.txt", RUTA)
        self.a.write("ruta.csv", b"otro")
        with self.assertRaises(ValueError):
            m.retirar(self.a, RUTA, CSV)
        self.assertTrue({"ruta.txt", "ruta.csv"} <= self.a.listing())

    def test_rechazos(self):
        for csv, log in [(CSV[:-10], LOG), (CSV, LOG + LOG), (CSV, LOG + b"[ruta207] cortada"),
                         (CSV.replace(b"50.00", b"NaN"), LOG), (CSV, LOG.replace(b"fps=20", b"fps=25"))]:
            with self.assertRaises(ValueError):
                validar(RUTA, csv, log)
        with self.assertRaises(ValueError):
            m.sesion(b"antes", b"renovado")

    def test_ruido_y_peso_por_pasada(self):
        def tramo(ms, dibujos, n):
            return {k: [(ms, dibujos)] * n for k in ("exterior", "pelea", "refugio")}
        a, b = tramo(20, 100, 1), tramo(10, 103, 2)
        limpio = abba([a, b, b, a])
        self.assertEqual(limpio["exterior"]["lectura"], "señal preliminar")
        for k in ("pelea", "refugio"):
            self.assertEqual(limpio[k]["lectura"], "no concluyente")
        r = abba([a, b, b, tramo(10, 104, 10)])["exterior"]
        self.assertAlmostEqual(r["variacion_fps_pct"], 100 / 3)
        self.assertEqual(len(r["motivos"]), 2)
        self.assertEqual(r["pasadas"]["A2"]["cuadros"], 10)

    def test_percentil_y_agrupacion(self):
        self.assertEqual(resumen([(i, 1) for i in range(1, 634)])["p95"], 601)
        a = {"s": [(10, 1), (10, 1)]}
        b = {"s": [(40, 1)]}
        self.assertEqual(abba([a, b, b, b])["s"]["A"]["fps"], 50)
