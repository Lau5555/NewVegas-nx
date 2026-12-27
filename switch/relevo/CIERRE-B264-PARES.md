# Cierre de la b264: par con un objeto nulo (26/12)

**Al día (26/12, 23:36):** van 3 cierres. El tercero fue con `NVSW_COLA_HAVOK=0` y al agregar un par: ver el final. Lo que sigue es el pedido original, con los dos primeros. Codex no halló la causa (`codex.md`).

Pedido para Codex. Código de la b264: `807eff6e8`. Después sólo hay documentos.

## Qué pasa

El juego se cierra al leer una dirección nula (Data Abort, dirección del juego 0 + 4). Pasó dos veces, con la misma instrucción (`nvhost+0x212940`) y la misma pila:

1. `hkpworld_e::step_delta_time` (`hkpworld_e.rs:257`)
2. `hkp_simulation_step_delta_time` → `hkp_simulation_collide` → `collide_internal`
3. `collide_entities_broad_phase_continuous` (`world_simulation.rs:3537`, llamada en `:3600`)
4. `hkp_typed_broad_phase_dispatcher_remove_pairs` (`inertia_vectors.rs:3094`)
5. `component_sub_dispatcher` (`inertia_vectors.rs:212`, falla en `:217`): lee el tipo de un objeto del par en `+4`

`:217` lee el primero del par y `:218` el segundo. Los símbolos señalan la 217, pero el compilador pudo reordenar: no dar por seguro cuál es el nulo.

La lista la llena la búsqueda de contactos por la llamada virtual `0x2c`; después pasa por `00cf7130` (quitar repetidos). Entre eso y el uso puede haber una espera (`wait_for_flag`) y un candado (`00c911d0`).

## Pasadas

Ruta corta Lucky 38 / refugio, compresión normal, `NVSW_COLA_HAVOK=1` en todas:

| Serie | Pasada | `NVSW_COMPRESION_JUSTA` | Resultado |
|---|---|---|---|
| 22:36 | 1 | 0 | completa |
| 22:36 | 2 | 1 | completa |
| 22:36 | 3 | 1 | cierre, después del segundo tramo de Lucky 38 |
| 22:56 | 1 | 0 | completa |
| 22:56 | 2 | 1 | cierre, después del primer giro en el refugio |

La b263 no mostró este cierre en 11 pasadas, casi todas sin `NVSW_COLA_HAVOK=1`.

## Qué se sabe y qué no

- **Comprobado:** lugar, pila y que el objeto leído es nulo.
- **Comprobado:** entre b263 (`d2f48a230`) y b264 el único cambio dentro de `havok/` es `phantom_cast_ray` (`8e8933503`, en `casts.rs`): con mundo nulo sigue sin filtro en vez de cerrarse. También cambiaron `real_sync.rs`, `real_threads.rs`, `engine.rs` y `exe.rs` de `engine-core`, y `host/src/lib.rs`.
- **Descartada como causa necesaria:** `NVSW_COLA_HAVOK=1` posterga operaciones (`drain_once`, `append_suffix`, `rearm`), pero el tercer cierre fue con ella apagada.
- **Sospecha, sin probar:** el arreglo de `phantom_cast_ray` deja seguir un estado que antes se cerraba ahí.
- **Menos probable, sin descartar:** `NVSW_COMPRESION_JUSTA=1`. Sólo cambia mapas de memoria de video, aunque puede mover los tiempos. 2 de 3 contra 0 de 2 no alcanza para culparla.

## Qué se pide

1. Seguir de dónde puede salir el nulo: quién escribe los pares eliminados, qué hace `00cf7130` y quién puede pisar esa lista, que vive en la pila del juego, antes de `:3600`.
2. Decir si `NVSW_COLA_HAVOK=1` puede producirlo, con el orden exacto de operaciones. Comparar con el original: `00cf7c10`, `00cf70f0`, `00cf7130`, `00d0c290` y vecinas.
3. Revisar si los cambios de `engine-core` entre b263 y b264 son neutros con sus opciones apagadas.
4. Si la causa queda demostrada, escribir el arreglo. Si no, un rastro apagado por defecto que, al encontrar un par con nulo, anote una sola vez: los dos objetos, posición y cantidad, copia de la lista antes y después de `00cf7130`, `+0x8c`, `+0x94`, `+0x9c` y `+0xa4` del mundo, y el hilo.

No alcanza con saltear el par nulo: el juego usa esos contactos para sonidos y daño, y puede quedar un contacto viejo. Si se propone como red de seguridad, decir qué queda sin limpiar.

## Límites

- Rama propia `local/codex-cierre-pares`, en un worktree aparte. Commits locales; sin push, sin pedir builds y sin usar la consola.
- No compilar `engine-typed` ni nada que dependa de él en esta PC. Sólo crates chicos, con límite de memoria, como dice `ESTADO.md`.
- Todo cambio de comportamiento, apagado por defecto. Sin bajar gráficos ni overclock, y sin tocar partidas.
- Repo público: sin datos personales; no agregar `.codex-attachments/`.
- Al terminar, anotar en `codex.md`: resultado, qué está probado, qué no y qué medir.

## Archivos

- Informes de cierre: `medidas/claude-b264-refugio-justa-2236/cierre-b264.log` y `medidas/claude-b264-refugio-justa-2256/cierre-b264-2.log`.
- Símbolos: `nro/b264/nvhost-b264.elf`; `addr2line -Cfie` funciona con `0x212940`.
- Antecedentes: `CIERRE-COLA-HAVOK.md` y `PROBLEMAS.md`.

## Tercer cierre (26/12, 23:36): también con la cola apagada y al agregar pares

- `NVSW_COMPRESION_JUSTA=1`, `NVSW_COLA_HAVOK=0`, sin monitor. Segunda pasada de la serie de FPS, al volver a entrar al refugio desde Lucky 38.
- Pila: `collide_entities_broad_phase_continuous` (`world_simulation.rs:3619`) -> `hkp_typed_broad_phase_dispatcher_add_pairs` (`inertia_vectors.rs:3076`). El **primer** objeto del par es 0, igual que en los otros dos.
- Direcciones: `012077a0` acá y `012087a0` antes, las dos en la pila temporal de Havok.
- **`NVSW_COLA_HAVOK=1` no es necesaria para el cierre.** El par ya llega malo en la lista de altas, así que no es sólo un problema de pares viejos por quitar.
- Cuenta de la b264: 3 cierres en 8 pasadas con JUSTA=1 y 0 en 3 con JUSTA=0. Por azar pasaría cerca de 1 de cada 3 veces: no alcanza para culparla ni para descartarla.
- El rastro sólo miraba las bajas. Se extendió a las altas (`antes 00cf7080`, `escrituras +`). `rastro_pares.rs` compilado y probado aislado; el resto de `engine-typed`, sin compilar.
- Informe: `medidas/claude-b264-refugio-fps-2336/cierre-b264-3.log`.
