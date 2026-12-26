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
