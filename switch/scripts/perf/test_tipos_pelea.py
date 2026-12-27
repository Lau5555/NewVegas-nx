import random
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from tipos_pelea import alinear, leer_tipos, ventanas


def linea(fin, n):
    return (f"[tipos] fin={fin} cuadros=60 total={n} sin=[{n}, 0, 0, 0, 0, 0, 0, 0] "
            f"indices=[0, 0, 0, 0, 0, 0, 0, 0] top=[({n:x}, (aa, f0))]")


class Pruebas(unittest.TestCase):
    def test_archivo_de_rust(self):
        with TemporaryDirectory() as tmp:
            carpeta = Path(tmp)
            (carpeta / "deko3d-stderr.txt").write_text(linea(60, 12))
            self.assertEqual(leer_tipos(carpeta)[60][0], 12)
            (carpeta / "log.txt").write_text(linea(60, 30))
            self.assertEqual(leer_tipos(carpeta)[60][0], 30)

    def test_hexadecimal(self):
        self.assertEqual(ventanas(linea(60, 26))[60][2], {("aa", "f0"): 26})

    def test_incompleta_o_repetida(self):
        s = linea(60, 42)
        for texto in (s[:-2], s + "\n" + s, s.replace("total=42", "total=43")):
            with self.assertRaises(ValueError):
                ventanas(texto)

    def test_ambigua(self):
        datos = ventanas("\n".join(linea(f, 60) for f in range(60, 421, 60)))
        with self.assertRaises(ValueError):
            alinear([1] * 300, datos)

    def test_redondeo_perfil(self):
        dibujos = [10] * 120 + [30] * 120 + [50] * 120
        datos = {124: (1206,), 244: (3594,), 364: (6000,)}
        self.assertEqual(alinear(dibujos, datos, 120, 6), ([124, 244, 364], 0))
        datos[124] = (1207,)
        with self.assertRaises(ValueError):
            alinear(dibujos, datos, 120, 6)

    def test_desfases(self):
        rng = random.Random(266)
        comprobar(self, [rng.randrange(1000) for _ in range(499)])


def comprobar(test, dibujos):
    for offset in range(60):
        serie = [1234] * offset + dibujos + [5678] * 60
        datos = ventanas("\n".join(linea(f, sum(serie[f-60:f]))
                                   for f in range(60, len(serie)+1, 60)))
        test.assertEqual(alinear(dibujos, datos)[0],
                         list(range(120 if offset else 60, offset + len(dibujos) + 1, 60)))


if __name__ == "__main__":
    unittest.main()
