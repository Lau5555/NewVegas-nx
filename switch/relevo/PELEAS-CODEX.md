# Peleas grandes · análisis de Codex · 26/12/2026

Revisión de la rama de integración hasta `1cbb5dc31`, ELF de b253 y b262 y
registros locales. Sólo lectura del motor. No hay mediciones de combate de b262
en esta revisión. Falta una referencia actual con la configuración que se usa
para jugar. El original también puede sufrir con muchos actores, pero aquí no
hay una corrida comparable del ejecutable de PC.

## Qué pasa durante la pelea

Mediana de los tiempos medios por pasada, en ms por cuadro. Entre paréntesis
va la mediana de los p95 de cada pasada. El p95 es el tiempo que no supera el
95 % de los cuadros. Cada pasada pesa lo mismo.

| Serie | Tiros 0–6 s | Tiros 6–14 s | Tiros 14–20 s | Granada 3 | Giro | Después |
|---|---:|---:|---:|---:|---:|---:|
| b257, 11 | 112 (165) | 123 (165) | 117 (147) | 103 (112) | 82 (107) | 53 (60) |
| b259, 4 | 102 (149) | 117 (150) | 108 (123) | 94 (107) | 65 (89) | 54 (59) |
| b261, 5 | 89 (122) | 100 (127) | 77 (95) | 71 (85) | 62 (76) | 51 (55) |

- El medio tardó más que el final en 9 de 11, 2 de 4 y 5 de 5. En b261
  la proporción mediana de cuadros mayores a 100 ms bajó de 45 % a 2,4 %
  entre esos tramos, con dibujos medios de 889 a 907. Interesa capturar
  el pico sin diluirlo con el giro.
- En b261 las muestras de física centrales y finales dan unos 438 y 582
  pares, 370 y 236 cuerpos animados. Son instantáneas aproximadas. La
  granada 3 llega a unos 843 pares. El total de pares no predice por sí solo
  el costo. No todos llegan a probar triángulos ni a crear contactos.
  «Animado» es un tipo de movimiento, no una cuenta de enemigos vivos.
- En b257 y b259 la pelea chica dio 74 y 67 ms durante los tiros y 36 y 35
  después. La grande dio 119 y 111 ms durante los tiros y 53 y 54 después.
  Cambian también la escena y la cámara. No se puede atribuir la diferencia
  sólo a los cuerpos. El sueño interesa sobre todo al final.
- Las series contienen variantes de memoria, reparto de trabajo o caja de
  terreno. En b261 además se ignoraban las claves del INI de nv-rs y la ruta
  comenzaba directamente en la pelea grande. **No comparar versiones para
  atribuir ganancias.** Los cortes de tiempo son exploratorios.

Para repetir el cálculo, leer los `ruta.csv` de la misma versión que su
carpeta en las series b257 `partes-pelea-0612`, `pelea-0419`, `solo-memoria-1052`,
b259 `hilos-pelea-2210`, `hilos-resto-2231`, b261 `caja-1218` y
`fisica-cuenta-0731`. Exigir al menos 19,8 s de tiros y los tres tramos
posteriores de la tabla. Asignar cada cuadro por la suma acumulada de ms al
final del cuadro, incluidos 6 y 14 s en el intervalo que termina ahí.
P95 por índice entero inferior de 0,95 × N desde cero. Para los contadores
usar las últimas diez líneas previas al resumen de tiros como en `lee_fisica.py`
y separar 3/4/3. No tienen marcas por cuadro y pueden incluir el arranque.

## Qué conviene acelerar

El perfil de b253 `perfil-combate-2105` abarca cuatro oleadas de ocho actores
añadidos cada 25 s, hasta 32 creados. No es una sola pelea de 16. En el hilo
32, corte B menos A (180 menos 80 s), hay 31.090 muestras. Se cruzaron los
retornos con el ELF, `hijos.py` y las líneas de la versión correspondiente.
Los porcentajes siguientes incluyen el trabajo llamado y se superponen.

| Sitio en b253 | % del hilo 32 | Interpretación |
|---|---:|---|
| `One::type4`, retorno ELF `7773a38` | 7,16 | Procesar el agente en la tabla +16dc, incluido lo que calcula |
| Mismo tipo, `7773998` | 1,15 | Obtener la forma hija antes de esa llamada |
| Mismo tipo, `7773654` | 0,41 | Consulta previa en +16d8 |
| `agents::pred_gsk_process`, todas las entradas | 8,80 | Incluye búsqueda de punto cercano, mantenimiento de contactos e impacto |
| Dentro de esa última, retornos `7b9a090`, `7b9a240`, `7b99fc8` | 3,81 / 2,34 / 1,88 | Procesar contacto sin TIM, vértices e impacto, respectivamente |

El 7,16 % no es el costo de despachar la llamada. El perfil tampoco
identifica por sí solo la función destino de cada entrada. La b257 cambió
los accesos a memoria y la b258 ya recortó copias y limpieza de pila.

En el perfil histórico, Havok ocupó 55,5 % del cuadro y el principal esperó
38,4 % mientras el otro hilo trabajaba. No se suman. Si el reparto siguiera
igual, acortar un 25 % el paso ahorraría 13,9 puntos del cuadro. Un 50 %
ahorraría 27,8. Por encima de unos 38 puntos ahorrados en ese hilo pasaría
a mandar el trabajo simultáneo del principal. Es un modelo a pasos constantes.
Al recuperar velocidad también puede cambiar el número de pasos por cuadro.
Desde 100 ms hay que quitar 66,7 ms para alcanzar 30 FPS.

## Opciones de implementación en orden de prioridad

1. **Choque por triángulo, empezando por el tipo 4.** En
   `havok/packfile_agents/hkpagent1nmachineprocess_agent_tracks.rs`,
   `One::type4` y `fetch_body`, contar por paso cuántas entradas se descartan
   por distancia, qué funciones resuelve +16dc, qué proveedor entrega la forma
   y cuántos contactos quedan. Separar actores, equipo, cadáveres y escenario.
   Si domina una pareja de funciones, especializarla en Rust con el destino
   verificado en cada llamada. Mantener la ruta genérica, el retorno que fija
   el tamaño del registro y los efectos del agente. `agents::run_agent`
   sirve de referencia, pero descarta el retorno. No reutilizarlo tal cual.
   Con una reducción hipotética del 20 % de la rama de 7,16 serían 1,43
   puntos del hilo histórico. Sólo quitar el despacho rendiría bastante menos.

2. **Datos pequeños locales en la geometría.** `havok/gsk.rs:57,188,212,269`
   construye vectores de tres o cuatro filas. El ELF b262 conserva una llamada
   a `__rust_alloc` en `18cd80` y liberación en `18ce14` en el camino que
   coloca el punto. Probar arreglos fijos de 3 y 4 filas por separado.
   Hay escrituras y una salida temprana entre las dos lecturas, por lo que
   no se deben fusionar. En `gsk_contacts/hkpgskagentutil_contact_queries.rs:191,200`
   contrastar las llamadas de vértices con `agents::shape_vertices`, que ya
   resuelve tres destinos conocidos. Ganancia esperada chica, riesgo bajo
   para arreglos fijos. Comprobar redondeo, NaN y memoria compartida.

3. **Solver por bloques cortos.** `havok/solver.rs:330,385` vuelve a
   interpretar la misma secuencia de filas en cada subpaso. Medir cuántas
   filas consecutivas usan los mismos cuerpos y qué tipos predominan.
   Si hay rachas largas, preparar una sola vez los desplazamientos y tipos
   de tramos inmutables dentro de una resolución. Leer los valores vivos
   y escribir impulsos en el orden original. Volver al camino normal ante
   saltos, cadenas, solapamiento o escrituras sobre el esquema. Medir
   también el costo de preparar los tramos. Un 15 % de 6,3 puntos sería
   0,95 puntos del cuadro antiguo. Es distinto de guardar velocidades.

4. **Repartir sólo cálculo independiente.** El paso existente en dos hilos
   dio 8,9 → 9,2 FPS en tiros, dentro del ruido. En
   `simple_contacts/hkpsimulation_simulation_steps.rs:180–218` cada isla
   puede dormir y emitir avisos inmediatamente después de integrarse.
   Primero medir duración por isla, trabajo del ayudante y esperas de
   `shared_step.rs`. Si hay margen, ensayar preparación de geometría de
   sólo lectura con entradas copiadas y resultados por índice. Validar al
   consumir y rehacer en serie si cambió la entrada. Contactos, callbacks,
   impulsos y referencias se aplican en el hilo dueño en el orden actual.
   No ejecutar islas enteras simultáneamente sin demostrar independencia.
   Riesgo alto por sincronización, copias y cambios de mundo. Si se lograra
   dividir a la mitad un tramo de 13 puntos, el techo sería 6,5 antes de gastos.

5. **Personajes vivos y proyectiles.** Separar en el perfil el costo de
   transformaciones, cambios de cuerpo, detección de impactos y efectos.
   En el hilo principal de b253 `process/bones.rs:416` pesó 7,28 puntos
   y `process/after_draw.rs:84` 3,47, de los cuales 3,38 estaban en
   `projectile_process_impacts`. Priorizar el cálculo de transformaciones
   sin efectos y el interior del impacto frente a recorrer la lista más rápido.
   Una reducción de un cuarto en ambos tramos serían 2,7 puntos históricos.
   Mantener el orden de daño, sonido y escrituras de Havok. No repetir
   `NV_PAR_BONES` ni diferir guiones a ciegas.

6. **Tras la pelea.** Medir `NVSW_SUENO=1` junto con `NVSW_FISICA_CUENTA=1`
   y registrar el tiempo real de Havok a los 5, 15 y 30 s. Si cae el tiempo
   de física y no el de cuadro, pasar a GPU, escena y esperas. Si sigue alto,
   separar veto, reactivación y retención por animados según
   [FISICA-CADAVERES.md](FISICA-CADAVERES.md). No forzar el sueño.

## Decisión para la prueba siguiente

- Con permiso, b262, misma escena de 8 contra 8, mismo modo de prueba, mods,
  configuración y relojes. Primero una referencia limpia. Luego un perfil
  separado con muestras de los hilos principal, física y dibujo, y otra
  pasada con los contadores de sueño. Evitar comparar FPS de instrumentación
  contra el juego normal. La prueba de 30 s tras el combate necesita su
  propia ruta. No mezclar el fallo HDR del refugio ni cambios de INI.
- Medir por separado `NVSW_MOPP_BLOQUES` y `NVSW_VELOCIDADES_PAR`. Los
  cambios posteriores a b262 requieren otra build. Alternar A/B/B/A, repetir
  con el orden invertido y exigir mejora consistente en media y p95 de tiros
  frente a la variación entre pasadas. Conservar los casos de granadas y giro.
- En PC, comparar entradas grabadas de un paso con ambos caminos, por bits,
  incluyendo contactos ordenados, memoria escrita, impulsos, referencias,
  sonidos y daño. Repetir con memoria superpuesta y ceros con signo. Antes
  de usar varios hilos, medir el costo de copiar y comprobar cada resultado.
  Mantener pasos, calidad, contactos y `NV_SCRIPTS_AFTER_AI_TASKS`.
