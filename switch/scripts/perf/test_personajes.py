import unittest
from personajes import resumir


def fila(fin, aciertos=0, calculos=0):
    return (f"[personajes] fin={fin} cuadros=60 serial=40 serial_rep=2 con_anim=38 "
            f"luces=20 luces_rep=2 aciertos={aciertos} calculos={calculos} recalculos=0 huesos=0")


class TestPersonajes(unittest.TestCase):
    def test_ventanas_y_proporcion_ponderada(self):
        r = resumir([fila(60, 90), fila(120, 3), fila(180, 0, 1), fila(240, 90)], 2, 239)
        self.assertEqual((r["inicio"], r["fin"], r["cuadros"]), (61, 180, 120))
        self.assertEqual(r["aciertos_pct"], 75)
        self.assertAlmostEqual(r["por_cuadro"]["serial"], 2 / 3)

    def test_sin_llamadas(self):
        self.assertIsNone(resumir([fila(60)], 1, 60)["aciertos_pct"])

    def test_rechaza_mezclas_huecos_y_truncados(self):
        for lineas in ([fila(60), fila(60)], [fila(60), fila(180)], [fila(60)[:-1]], []):
            with self.assertRaises(ValueError):
                resumir(lineas, 1, 180)
