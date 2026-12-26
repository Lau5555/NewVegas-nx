# Peleas de 8 contra 8 · revisión de física del 26/12

Base `c6b936d7b`. **No se demostró un fallo de desactivación.** En las dos
pasadas de b261, durante los 30 s finales quedaron 68 y 44 cuerpos activos,
21 animados en cada una y 32 y 40 pares cadáver-fijo. Un cuerpo puede formar
varios pares. No se sabe si permanecieron activos los mismos huesos, si se
reactivaron o si explican los cuadros de 62–172 ms de pruebas anteriores.
Pista en los registros (sospecha, sin identificar los cuerpos): al final de la segunda pasada, `cuerpos` menos
`animados` casi iguala a `quietos` (43, 20 y 23). Los cadáveres podrían estar listos y retenidos por otro cuerpo
de su isla, o rechazados por la prueba final. La primera pasada es menos clara.
En la primera pasada hay muestras de 35 cuerpos en la isla mayor y dos islas
con parte de sus cuerpos quietos. Falta identificar sus capas.

## Comparación con el ejecutable local de PC

Rutas relativas a `crates/engine-typed/src/havok/`. Comparación estática de
ramas, máscaras, constantes y llamadas. No se ejecutó la misma pelea en PC.

| Etapa | Código Rust | Original y resultado |
|---|---|---|
| Umbrales | `hkpworld_l.rs:1090` | `00c95a80`, bloque `00c95f8a`. Por clase, distancia de referencia d, límites cuadrados d² y (4d)². Para la orientación se guardan las mitades altas de (2d)² y (8d)². |
| Contadores | `motion.rs:337,406,523,634` | `00d28a30` sin restricciones y `00d29bf0` tras resolverlas. En pasos 4, 8 y 12 se comprueba la referencia corta, en 16 la larga. Si se supera distancia o rotación se renueva la referencia y se reinicia su contador. Si pasa, sube hasta 64. El valor 0xff inhibe las pruebas. Coinciden las ramas en `00d2a2cb` y `00d2a55d`. |
| Isla | `simple_contacts/hkpsimulation_simulation_steps.rs:209`, `world_simulation.rs:1988,2025` | `00cf9150` toma el mínimo de los máximos individuales de 7 bits. Todos deben superar 5, con activación pedida y mundo +0xd5 habilitado. `00cb5420` solicita dormir y `00cb55d0` procesa la cola. Un solo cuerpo puede impedirlo. |
| Veto final | `world_simulation.rs:1919`, `pair_sorting_helpers/support_92_is_true_for_an_empty_array_and_quiet_motions_geometry.rs:15` | `00cb5310` llama a `00d28560`. E = velocidad lineal² + min(radio,1)² × velocidad angular². Si el máximo histórico elegido es menor que 0,25 × E − 0,010000000298023226, se cancela el sueño de la isla. Empate de contadores elige +0x10c. Coinciden el orden z+(y+x), los almacenamientos intermedios y la comparación. |
| Activar | `bodies.rs:159`, `hkpworld_d.rs:125`, `world_simulation.rs:2008,1776` | `00c9c1d0` sale si ya se pidió actividad, es fijo o falta mundo. Si procede borra contadores y llama a `00cb5500` y `00c90ed0`. Puede cancelar un sueño pendiente. `00cb5100` reactiva y reinicia contadores de toda la isla. |
| Contactos y articulaciones | `world_utilities/hkpworldagentutil_scene.rs:5`, `world_utilities/hkpworldconstraintutil_agent.rs:11`, `world_simulation.rs:1523` | `00cc0f8f` y `00d27b47` llaman a `00cb5570` para unir islas distintas si ambos cuerpos son móviles. `00cb4c60` despierta la parte dormida al unirla con una activa. Un par con terreno fijo por sí solo no prueba una fusión. |
| Animación | `ragdoll_motion.rs:3636,3651,3662,3671`, `rigid_body.rs:323`, `blend.rs:866` | `00c7b6a0` puede impedir dormir al cambiar el modo mediante `00ca8630` y reactivarlo al salir. Diferencias de velocidad llaman a activar en `00c7b953` y `00c7b998`. También `00c8249c` al cambiar el tipo de movimiento. Falta probar si se usan en muertos. |
| Guiones | `../scripts/quest_commands.rs:4884`, `keyframe.rs:453,469` | `005d6b60` entrega el empujón al proceso por llamada virtual. Los setters de velocidad llaman a activar en `005616fb` y `0056182b`. No se demostró que el guion llegue a esos setters en esta escena. |
| Sonido y daño | `collision_listener.rs:553` | `00623cb0` llama a mezcla de sonido en `00623ede`, daño en `00623ff1` y avisos a proyectiles. Sin activación directa visible en el oyente. No se descartaron efectos indirectos. |

No se cambió el sueño. Si predominan cuerpos casi quietos que no pasan la
prueba, una opción futura sería `NVSW_REPOSO_CADAVER=1` (sin implementar,
apagada). Sólo para islas exclusivamente de cadáveres, sin actividad externa
sostenida y tras medir el movimiento residual. Relajar la tolerancia podría
detener antes un brazo que resbala o perder un impacto tardío. No aplicarla
si se observa una reactivación real o un cuerpo con sueño deshabilitado.

## Cómo decidir en consola

1. En una build futura, misma pelea sin mods con `NVSW_FISICA_CUENTA=1` y
   `NVSW_SUENO=1`. Leer `[sueno]` cada dos segundos hasta 30 s después del
   último muerto. No usar esa pasada para comparar FPS.
   - Foto de cuerpos de capa 0x1d en islas activas. `mundo=0` impide el sueño.
     `huesos` cuenta cuerpos, `sin_sueno` los de reloj 0xff, `pendientes` los
     que aún no pasan de 5. `retenidos` ya pasan pero algún vecino no.
     `por_otros` es el subconjunto donde sólo fallan otras capas.
     `por_animados`: retenidos en islas donde lo único que no está listo es un cuerpo animado.
     `listos`: la isla entera pasa los contadores y sólo queda la prueba final. `muertos_animados`:
     cadáveres que son ellos mismos cuerpos animados.
   - Eventos acumulados en islas con esa capa. `veto` cuenta rechazos de
     velocidad, `duerme` aceptaciones, `cancelada` peticiones anuladas,
     `despierta` activaciones por cola y `fusion` activaciones al unir.
     Son totales por intervalo de todos los mundos, sin identidad persistente.
     Si hay muchas activaciones por cola faltará identificar al llamador.
2. Sin contadores, comparar cada opción por separado contra apagada en ABBA.
   Mantener idéntica la configuración de terreno. Anotar ms de física, FPS,
   peor cuadro, tiroteo, granadas y tramo final. Repetir ante diferencias chicas.
   Mirar caídas, articulaciones, deslizamiento, rebotes, suelos, nuevos impactos
   y objetos destruibles. Escuchar impactos y verificar que las explosiones
   vuelvan a mover los cuerpos.
3. Confirmar en el registro que se leen los ajustes normales. La b261 corrió
   como prueba. No mezclar sus FPS con otra configuración.

## Trabajo repetido y límites

- `NVSW_MOPP_BLOQUES=1`, `mopp_compilation/hkpmoppobbvirtualmachine_tree_queries.rs:27,53`
  (`00dd1400`). Reemplaza 28 escrituras de cero por una limpieza de 112 bytes
  y usa la copia existente en grupos de 16 con respaldo escalar para solapes.
  Mismos bytes en memoria válida. Cambia la granularidad de las trazas de
  escritura. Estimación inferior a un punto del cuadro, con 3,2 puntos para
  el recorrido completo en el perfil anterior.
- `NVSW_VELOCIDADES_PAR=1`, `solver.rs:135,898,961,1012` (`00d8d030`).
  Ahorra cuatro lecturas de vector y una resta vectorial por par de filas
  antes del impulso. Conserva el orden y los redondeos x87. Estimación inferior
  a un punto del cuadro, con 6,3 puntos para todas las iteraciones. El compilador
  podría ya ahorrar lecturas y el interruptor cuesta una consulta por par.
- `packfile_agents/hkpagent1nmachineprocess_agent_tracks.rs:111` (`00da4aa0`).
  La copia de 64 bytes restaura la transformación tras las escrituras de
  `One::transformed` y `One::create` (811 y 911). No se probó que las demás
  rutas con llamadas indirectas la preserven. Sin cambios.
- `simple_contacts/hkpsimplecontactconstraintinfo_link.rs:211` (`00d72190`).
  Se repiten lecturas de masas en 287 y 370, con escrituras intermedias.
  Falta demostrar que no se superponen las regiones. Sin cambios.

Pruebas locales con Python 3 y opción `-B` en `switch/scripts/perf/`:
`prueba_mopp.py` compara procedencia de bytes y límites del borrado.
`prueba_velocidades.py` compara árboles simbólicos de las dos expresiones.
Son modelos independientes. No compilan ni ejecutan el Rust del motor.
Falta comparar resultados binarios del motor integrado, incluidas velocidades
e impulsos, y medir. Las ganancias estimadas podrían ser nulas o negativas.

## Segunda revisión · base b262, eb1a01e73 · 26/12/2026

**Medido antes.** En b253 Havok ocupaba 55,5 puntos del cuadro de pelea grande
y el principal esperaba 38,4. Probar triángulos ocupaba unos 13 puntos,
iterar el solver 6,3 y armar filas 2,8. En b261 la caja ahorró el 86 % de
las búsquedas sin mejora clara en FPS. Cero pares inertes en dos pasadas.
No se midieron los tres experimentos siguientes. Son posteriores a b262.

**Leído en el código.** Rutas desde `crates/engine-typed/src/havok/`.
Los tres interruptores están apagados. Cada valor se lee del entorno una
sola vez y se consulta antes del bucle correspondiente. Se conservan las
llamadas de contacto, las operaciones x87 y la frecuencia de simulación.

### 1. Transformación relativa · 246518841 · NVSW_PRODUCTO_TRI=1

En `packfile_agents/hkpagent1nmachineprocess_agent_tracks.rs`,
`hk_agent1n_machine_process` (00da4aa0) crea un `One` por recorrido.
`One::create` y `One::transformed` calculan el producto inverso de dos
transformaciones (00cb22f0). No se calcula en cada entrada ordinaria.
`One::product` (línea 566) conserva sólo el último producto dentro de ese
recorrido. Tras las llamadas al proveedor vuelve a leer los 128 bytes de
entrada. Sólo reutiliza los 64 bytes de resultado con coincidencia exacta
de las dos matrices, incluido el relleno, los NaN y el signo de cero.
Los punteros por sí solos no sirven. Si la salida pisa alguna entrada, una
región cruza el límite de 32 bits o la llamada está reemplazada, usa la
ruta original. Mantiene el registro y el paso de las llamadas directas.

No se quitó la restauración de 64 bytes del contexto. Las llamadas indirectas
pueden modificarla. Tampoco se comparte `swept_offset` porque el tiempo
depende de la ficha. La caché ocupa 192 bytes de datos más su estado en la
pila local. Comparar y guardar puede costar más que recalcular si cambian
las matrices o predominan las entradas ordinarias.

### 2. Integración · fb81b7cef · NVSW_INTEGRA_LOCAL=1

`solver.rs::iterations` (00d8d030) selecciona la variante de `integrate`
(línea 1103) antes de recorrer los elementos. Conserva en variables locales
las pseudovelocidades que acaba de leer o escribir. Evita tres lecturas de
16 bytes por elemento en vueltas intermedias y cuatro en la última.
Dentro de cada elemento, [0x40,0x50) y [0x50,0x60) son disjuntos. Se repite
la lectura de info+0x30 después de escribir el primer vector porque sí puede
solaparse. No se mueve ni elimina ninguna escritura. Se conserva el orden de
los operandos, incluso al multiplicar por la escala en la última vuelta.
El compilador podría estar eliminando parte del trabajo.

### 3. Filas · 7bd85e2c9 · NVSW_CUERPOS_FILA=1

`simple_contacts/hkpsimplecontactconstraintinfo_link.rs::stable_bodies`
(línea 206) y `hk_simple_contact_constraint_data_build_jacobian`
(00d72190). Con dos o más puntos, después de la cabecera, se guardan los cinco
vectores de cada cuerpo (masas, centro y tres columnas). Evita diez lecturas
de vector por punto adicional y dos por fila acoplada. Se usan las mismas
funciones de cálculo. No se extiende a la fricción posterior.

Prueba de separación con extremos exclusivos en u64 para N puntos.

- Lecturas conservadas de cada cuerpo B en [B+48,B+128).
- Filas desde S en [S−48,S+64N). Una fila acoplada toca la anterior y
  escribe hasta +51 inclusive. El avance máximo es 64.
- Propiedad inicial P en [P+4,P+8+(N−1)×paso). Sólo se escribe un float
  por punto. La propiedad ya incluye el desplazamiento de 12 bytes.
- Si un intervalo puede envolver, se pisa alguna lectura o N es menor
  que dos, se relee como antes. Los cuerpos pueden coincidir entre sí.
  El costo extra posible es conservar 160 bytes y comprobar los rangos.

### Costos de traducción y estimación

`One::fetch_body` usa la ranura virtual 0x14. `type2` y `type4` despachan
por tabla. No se demostró un destino único. `copy_units` ya transfiere
16 bytes por vez. Se conserva el marco temporal y las comprobaciones de
memoria. `pair_errors` aún consulta el interruptor de b262 por par. No se
modificó esa prueba pendiente.

**Supuesto para ordenar las pruebas**, en puntos del cuadro completo.
Como escenarios, ahorrar 3 % de los 6,3 puntos del solver daría 0,19,
5 % de los 2,8 del armado daría 0,14 y 1 % de los 13 de triángulos daría
0,13. Esas fracciones no están medidas. No sumar las cifras ni tomarlas
como pronóstico. Cualquiera puede dar cero o empeorar.

### Modelos y prueba pendiente en hardware

Desde `switch/scripts/perf`, usar Python 3 con `-B`. Semillas fijas.

- `prueba_triangulos.py` comparó memoria en 18.000 productos. Hubo 3.103
  reutilizaciones sintéticas. Otra prueba local dio 20.000 coincidencias
  con entradas finitas y cambios de dirección.
- `prueba_integracion.py` comparó 20.000 trazas de operandos y escrituras
  con resultados opacos, incluyendo la tasa superpuesta.
- `prueba_filas.py` comparó 20.000 casos, 6.719 por la ruta rápida,
  y rechazó cuatro límites. Comprueba cada intervalo escrito.
- Incluyen patrones NaN y ceros con signo. Son modelos, no ejecutan Rust
  ni prueban el redondeo de la compilación ARM64. Pasaron rustfmt y
  git diff --check. Havok pertenece a engine-typed, sin compilar en PC.

Primero comparar en una compilación futura la misma entrada con ambas
rutas y cotejar los bits de matrices, filas, impulsos y velocidades.
Después medir por separado integración, filas y producto en ese orden.
Usar la misma build, sin otros experimentos ni contadores, A apagado,
B encendido, ABBA repetido en 8 contra 8. Medir ms del paso y del cuadro,
FPS y peor cuadro en tiros, granadas, giro y final. Perfilar por separado
integración, armado y producto. Comprobar apoyos y rebotes, articulaciones,
empuje de las granadas, sonidos y daño a objetos. Si el cambio queda
dentro de la variación o aparece una diferencia, mantenerlo apagado.

### Escrituras desde fuera del integrador · sólo lectura

Rutas desde `crates/engine-typed/src/`. Son puntos de entrada encontrados
por lectura. Falta trazar el hilo y el instante real de cada invocación.
Un callback puede ejecutarse dentro del paso. La lista no prueba concurrencia.

| Origen y dirección | Escritura y dependencia |
|---|---|
| `scripts/streams.rs::script_set_pos_base` 005c0740 | Posición del controlador 005620e0 y reinicio 00c6bd00 antes de actualizar el nodo. El vector temporal se libera al volver. |
| `scripts/commands/c.rs::script_move_to_function_base` 005ccb20 | Reinicia la simulación 00c6bd00 y actualiza escena. |
| `scripts/quest_commands.rs::script_toggle_char_controller_shape_function` 005b9260 y `scripts/reference_commands.rs::script_set_size` 005bddb0 | Forma 00c70830 y tamaño 00c708a0. Una consulta posterior puede necesitar la forma nueva. |
| `env/collision.rs::explosion` 0062b660 | `apply_explosion` lee velocidad 00560dc0, suma el impulso y escribe 005616d0. Dos explosiones deben componerse en orden. |
| `env/balance.rs::lodge` 0062a7e0 y `dislodge` 0062ab60 | `adjust` cambia centro de masa 00ca85f0 y puede activar 00c9c1d0. `move_body` suma velocidad 00561690. |
| `ai/projectile.rs::fn_009be0a0` 009be0a0 | `add_physical_projectile` ajusta giro 00561800 al incorporar el cuerpo. |
| `scene/tree_contacts.rs::update` 0066c160 y `env/water_listener.rs::buoyancy_of` 00630170 | `throw_body` y `buoyancy_apply` escriben velocidad y giro 005616d0 y 00561800. Revisar la fase de los callbacks. |
| `havok/keyframe.rs::apply_hard_keyframe` 00c8e160 | Velocidades 00561690 y 005617c0 o reposicionamiento según velocidad y paso. |
| `havok/ragdoll_motion.rs::set_ragdoll_feedback_active` 00c7b6a0 | Tipo de movimiento 00ca8420, reposo 00ca8630 y activación 00c9c1d0. |

Antes de diferir, identificar qué lector observa cada escritura antes del
paso, conservar orden y vida de cuerpos y copiar valores temporales.
No se implementó ninguna cola ni se quitó `NV_SCRIPTS_AFTER_AI_TASKS`.
