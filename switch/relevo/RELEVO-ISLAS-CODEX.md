# Relevo para Codex: choques en la lista de islas de la física · 27/12/2026

## Seguimiento local de Codex · 27/12/2026

Base 490786e63. Detector revisado en dc5f05571 y candado experimental
en 9956892b1, completado en 510317e3b para move_fixed_actions (00cb5dd0).
El control textual cubre seis inserciones directas. El cambio de movimiento
a fijo es una vía posible, sin evidencia de que interviniera en el cierre.
[Informe y límites](codex.md). Los apartados siguientes
describen la base y el pedido original. Ninguna de las dos opciones
se activa por defecto. Sin compilar el motor ni probar en consola.

- En `61a26440c` el detector registra desde la creación de islas. El
  aviso inicial puede salir antes del primer acceso a la lista. Si falla
  A o B en 00cb3f90, buscar «[islas] lista nula» y las fases Creada,
  Destruyendo y ListaAnulada en cuelgue.txt. El comparador sigue su
  camino original. En b266 falló A. Que no haya cuerpos no explica por
  sí solo una dirección nula. No se demostró uso tras liberación.

- `NVSW_ISLAS_CHOQUES=1` distingue el cruce en la lista del aviso
  `limpiezas simultaneas` entre hilos, que incluye el tiempo de callbacks.
  Un cruce no demuestra daño. Las casillas se comprueban sólo en una
  ventana sin otra operación registrada.
- `NVSW_ISLAS_CANDADO=1` protege la lista pendiente. Si aparece
  `mundo sin seccion +c0`, la prueba no garantiza protección.
- Respetar la configuración del usuario. El cambio de animaciones de
  la prueba propuesta abajo requiere acuerdo previo.

## Dónde está

- Rama `local/switch-phase-b222`, sin subir. El detector entró en `a6830f6ab`; esta página, en un commit posterior.
- Tu informe (`local/codex-islas-b266`, `a0ac8435d`) está revisado contra el código y **no está unido** a esta rama. Sus correcciones ya
  están en [PROBLEMAS.md](PROBLEMAS.md): buscar «Revisado en el código por dos lados» y «Diseño del arreglo».
- **Nada de esto se compiló ni se probó.** De `choques.rs` sólo se revisó el formato.

## Qué se sabe

- Dos hilos pueden tocar a la vez la lista de islas pendientes (mundo `+0x40`). Es posible en el código; **no se vio ocurrir**.
- Daño posible: dos islas con el mismo índice `+0x22`; al borrar una, `00cb3fd0` anula la casilla de la otra y la isla liberada queda en la lista.
  Encaja con el cierre de la b266, pero no lo prueba. No explica por sí solo los pares con objeto nulo de la b264.
- «Animaciones en tareas» apagada no lo descarta: el paso de física corre en el hilo auxiliar mientras el principal sigue con los personajes.
- `lock_step` (`011c3d84`) no cubre el movimiento de personajes: aparte de `00453550`, lo usan la carga y la retirada de objetos.
- `+0xc0` lo crea el constructor del mundo salvo si falla la reserva (`havok/hkpworld_l.rs`, cerca de 695). En la base sólo lo toma `append_dirty_island_once`.

## Qué hay escrito

`crates/engine-typed/src/havok/choques.rs`, apagado salvo `NVSW_ISLAS_CHOQUES=1`. Enganches: `mark_island_dirty` y `cleanup_dirty_islands`
(`world_simulation.rs`) y el borrado `00cb3fd0` (`entity_simulation.rs`). Avisos `[islas]`:

| Aviso | Significa |
|---|---|
| `detector de choques encendido` | Tiene que estar; sin él la prueba no vale. Sale al primer uso de la lista |
| `cruce` | Dos hilos a la vez en la lista del mismo mundo: condición, no daño |
| `casilla ajena` | El índice de una isla no apunta a ella: daño |

Ningún aviso no descarta el choque. Los últimos pueden perderse en un cierre, porque los escribe el hilo del latido.

## Qué sigue

1. **Revisar `choques.rs` y sus enganches** con ojos nuevos: que compile al leerlo, que no dé falsas casillas ajenas (limpieza anidada,
   islas agregadas mientras se vacía la lista) y que apagado no cambie nada.
2. **Propuesta, sin decidir por el usuario:** escribir el arreglo del diseño con interruptor propio, apagado, para que una sola build traiga
   detector y arreglo. La condición que importa: soltar `+0xc0` antes de activar, desactivar o unir islas.
3. **Seguir lo no comprobado:** si otro hilo puede correr `cleanup_dirty_islands` a la vez, quién más cambia las islas activas y dormidas, y
   si algo llamado desde `bhkWorld::update` toma `01267b80` (su cuerpo no lo toma directamente; no se siguieron todas las llamadas).
4. **En la próxima build:** `NVSW_ISLAS_CHOQUES=1` en el lugar del cierre, con `bTaskletActorSceneGraphUpdates` en 1 y después en 0. Medir FPS
   aparte, con el detector apagado.

Las pilas del cierre de la b266 casi no se pudieron traducir a nombres con `addr2line`.

## Reglas del usuario que tocan esto

- Push, build, instalar y usar la consola: **pedir permiso cada vez**. Nada de eso está autorizado para este trabajo.
- Una build nueva, sólo con la anterior probada entera y revisada. El usuario todavía no dijo que la b266 lo esté.
- No compilar `engine-typed` en la PC (agota la memoria): va al CI. Leer el ELF, siempre con tope de memoria.
- El repo es público: sin datos personales. El apagado de «Animaciones en tareas» lo eligió el usuario: respetarlo salvo en la prueba acordada.
- Anotar lo hecho en [codex.md](codex.md) y corregir esta página si algo resulta falso.
