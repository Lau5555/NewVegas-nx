"""Control de las llamadas directas y modelo de dos altas sin crecimiento de la lista.

Ejecutar con python3 -B. No ejecuta Havok ni comprueba la sincronización de Horizon.
"""
from itertools import combinations
from pathlib import Path
import re
import unittest


FUENTE = Path(__file__).resolve().parents[3] / "crates/engine-typed/src/havok/world_simulation.rs"


def sin_seccion(fuente):
    """Revisión textual del patrón actual. La rama original de 00cb5480 toma +c0 a mano."""
    funcion = ""
    nivel = 0
    seccion = None
    for numero, linea in enumerate(fuente.splitlines(), 1):
        linea = linea.split("//", 1)[0]
        declaracion = re.search(r"\bfn (\w+)\(", linea)
        if declaracion:
            funcion = declaracion[1]
            seccion = None
            nivel = 0
        nivel += linea.count("{") - linea.count("}")
        if re.search(r"with_dirty_list\(e, .*\|e\| \{", linea):
            seccion = nivel
        if seccion is not None and nivel < seccion:
            seccion = None
        if "mark_island_dirty(e," in linea and seccion is None:
            if funcion != "append_dirty_island_once":
                yield funcion, numero


def altas(turnos):
    # Cada hilo tiene una isla distinta, inicialmente sin índice. Los cuatro
    # pasos son los de mark_island_dirty y push_word con capacidad suficiente.
    lista = [None, None]
    cuenta = 0
    paso = [0, 0]
    indice = [None, None]
    posicion = [None, None]
    for hilo in turnos:
        if paso[hilo] == 0:
            indice[hilo] = cuenta
        elif paso[hilo] == 1:
            posicion[hilo] = cuenta
        elif paso[hilo] == 2:
            lista[posicion[hilo]] = hilo
        else:
            cuenta = posicion[hilo] + 1
        paso[hilo] += 1
    return lista[:cuenta], indice


class Islas(unittest.TestCase):
    def test_inserciones(self):
        fuente = FUENTE.read_text()
        self.assertEqual(fuente.count("mark_island_dirty(e,"), 6)
        self.assertEqual(list(sin_seccion(fuente)), [])
        inicio = fuente.index("pub fn append_dirty_island_once(")
        original = fuente[inicio:fuente.index("pub fn queue_dirty_island(", inicio)]
        self.assertLess(original.index("e.call(ENTER_CRITICAL_SECTION"), original.index("mark_island_dirty(e,"))
        self.assertLess(original.index("mark_island_dirty(e,"), original.index("e.call(LEAVE_CRITICAL_SECTION"))
        # El control debe detectar la omisión de 00cb5dd0.
        inicio = fuente.index("pub fn move_fixed_actions(")
        rota = fuente[:inicio] + fuente[inicio:].replace("with_dirty_list(", "sin_candado(", 1)
        self.assertEqual([f for f, _ in sin_seccion(rota)], ["move_fixed_actions"])

    def test_borrado_ajeno(self):
        # El hilo 1 deja su índice antes de que el hilo 0 termine su alta.
        lista, indice = altas([0, 1, 0, 0, 0, 1, 1, 1])
        self.assertEqual(lista, [0, 1])
        self.assertEqual(indice, [0, 0])
        lista[indice[1]] = None
        self.assertEqual(lista, [None, 1])

    def test_intercalados_con_dos_islas_visibles(self):
        # Sólo cuenta los casos que conservan las dos entradas con un índice común.
        repetidos = 0
        for lugares in combinations(range(8), 4):
            lista, indice = altas([int(i in lugares) for i in range(8)])
            if len(lista) == 2 and indice[0] == indice[1]:
                self.assertEqual(set(lista), {0, 1})
                repetidos += 1
        self.assertEqual(repetidos, 8)

    def test_ambos_ordenes_con_seccion(self):
        for primero in (0, 1):
            lista, indice = altas([primero] * 4 + [1 - primero] * 4)
            for isla in (0, 1):
                self.assertEqual(lista[indice[isla]], isla)


if __name__ == "__main__":
    unittest.main()
