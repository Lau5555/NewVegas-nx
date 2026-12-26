# Peleas por tipo de enemigo (b262, 26/12/2026)

Prueba pedida en `codex.md` (rama `local/codex-cierre-cola`): ocho enemigos por vez, misma zona (ElDoradoDryLake), cámara, distancia inicial y duración. El jugador es invulnerable y no dispara; las bajas (`killall`) van aparte. Dos pasadas normales por tipo y una de perfil, sin cierres.

## FPS

| Ocho enemigos | Antes | Entrada | Pelea | Bajas | p95 en pelea (ms) | Dibujos en pelea |
|---|---|---|---|---|---|---|
| Criaturas (necrófagos) | 23,6 / 24,1 | 20,7 / 20,6 | **17,9 / 17,9** | 21,1 / 20,7 | 63 / 65 | 521 / 528 |
| Humanos cuerpo a cuerpo | 24,1 / 24,1 | 20,7 / 20,3 | **15,9 / 17,3** | 20,9 / 20,9 | 72 / 67 | 693 / 535 |
| Humanos con armas de fuego | 24,1 / 24,1 | 19,5 / 19,3 | **14,7 / 13,8** | 19,4 / 20,4 | 80 / 94 | 836 / 970 |

- Los que disparan cuestan claramente más: 68 a 73 ms por cuadro contra 56 de las criaturas.
- Entre criaturas y humanos cuerpo a cuerpo la diferencia no es concluyente: las dos pasadas de humanos difieren entre sí más que una de ellas con las criaturas.
- Al matar a los ocho que disparan hubo un pico de 215 a 242 ms en las dos pasadas (unos 105 en los humanos cuerpo a cuerpo).

## Qué frena: casi siempre la GPU

`perf.txt`, medianas de los bloques lentos con enemigos (más de 50 ms; más de 58 con armas de fuego; pueden incluir algo de entrada o bajas). `sync` es la espera en `dkp_present` a que la GPU termine el cuadro anterior; el perfil lo confirma (hilo 15, `dkp_present` → `Fence::wait`).

| | Cuadro (ms) | `sync` (ms) | Envío de la cola (ms) | El principal espera en `present` (ms) |
|---|---|---|---|---|
| Criaturas | 54,8 / 54,9 | 45,0 / 45,3 | 4,3 / 4,5 | 26,1 / 26,2 |
| Humanos cuerpo a cuerpo | 59,1 / 56,4 | 43,1 / 44,6 | 9,6 / 5,3 | 21,6 / 22,9 |
| Humanos con armas de fuego | 64,5 / 71,1 | 46,7 / 47,1 | 13,1 / 14,9 | 14,2 / 15,4 |

- La cola está ocupada todo el cuadro y pasa la mayor parte esperando a la GPU. El principal también espera. En estas peleas bajar sólo la CPU del principal daría poco o nada.
- En 11 de 41 bloques `sync` baja a 0,30–0,44 del cuadro: ahí manda otra cosa, sin identificar.
- Sin enemigos la escena ya espera a la GPU (41,5 ms por cuadro, `sync` 34).
- Es una inferencia por la espera: el tiempo propio de la GPU por pasada no se midió (`NV_B_GPU_TIEMPOS=1`).
- No contradice la pelea del grupo grande (111 a 118 ms), donde manda el principal: son otra escena y más actores.

## CPU por cuadro (perfil, una pasada por tipo)

| ms por cuadro | Criaturas | Cuerpo a cuerpo | Con armas de fuego |
|---|---|---|---|
| Principal, ocupado | 26,3 | 30,7 | 47,4 |
| de eso, dibujar el mundo (`world_frame`) | 9,6 | 12,7 | 23,8 |
| Havok, paso de física (hilo 32) | 5,2 | 4,2 | 10,0 |
| Movimiento de actores (hilo 32) | 2,1 | 1,9 | 1,8 |
| Actualizar actores (hilo 31; incluye 0,7–0,8 de animación) | 0,7 | 0,7 | 0,8 |
| Mezcla de sonido (hilo 11, `audout::give`) | 5,7 | 6,4 | 19,5 |
| Abrir sonidos (hilo 20) | 3,3 | 4,7 | 8,5 |

- **Decisiones, rutas y animación no explican la diferencia:** son chicas y casi iguales. La búsqueda de rutas llega como mucho a unos 0,6 ms por hilo auxiliar.
- Con armas de fuego se duplican dibujar y Havok, y se triplica mezclar sonido. Lo del sonido va en otro hilo: no se sabe si le quita tiempo al cuadro.
- Impactos, partículas y marcas no aparecen como funciones propias: su costo no quedó separado.
- Los tiempos son de reloj dentro de cada función y los hilos corren a la vez: no se suman.

## Límites

- Una sola zona y dos pasadas. La distancia real cambia: los de cuerpo a cuerpo se acercan y los otros no.
- El perfil tuvo hormigas muertas cerca en distinta cantidad y sacó fotos: sus FPS no se comparan.
- Sin comprobar qué son los dibujos de más con armas de fuego (enemigos a la vista, armas, fogonazos, casquillos o marcas).

## Qué sigue

1. `NV_B_GPU_TIEMPOS=1` en criaturas y en armas de fuego: qué pasada de la GPU crece.
2. Después, las opciones de GPU ya escritas y apagadas (`NVSW_CANALES_VISTA`, `NVSW_ALFA_GPU`), de a una, en esta ruta.
3. Con armas de fuego: contar qué dibujos se agregan y cuántas voces de sonido hay a la vez.
4. Las opciones de Havok, en la pelea grande, donde manda la CPU.

Datos: `~/fnv/medidas/claude-b262-tipos-*`. Guiones: `ruta-tipos-*.txt`, `serie-tipos-262.sh` y `tipos_perfil.py`, en `~/fnv/medidas/guiones-claude/`.
