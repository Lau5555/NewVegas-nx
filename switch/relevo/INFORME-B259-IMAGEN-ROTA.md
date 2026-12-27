# Informe: imagen rota y ajustes del usuario con la b259 · 25/12/2026

**Estado (26/12, b261): la falla necesita la compresión del color (`NVSW_COMPRESION`): aparece en 2 de 2 pasadas con ella y en 0 de 2 sin ella. Con la b262 falló en 4 de 4 con compresión, y `NVSW_HDR_LIMPIO=1` NO la arregla. `NV_B_BARRERAS=todas` tampoco. Falta el mecanismo exacto. Empezar por «Preparado para la próxima build», al final.**

## 1. Imagen rota en el refugio

- **Dónde:** `coc Vault3b`, tercera pasada de una serie de medición en interiores, unos 4 minutos y medio después de arrancar.
- **Qué se vio:** la escena tapada por bloques blancos y de colores; el HUD, intacto. En la captura siguiente, 13 s después, la imagen era normal.
- **Cómo terminó:** el usuario cerró el juego. No estaba colgado (22 y 15 FPS en las capturas) y `log.txt` no muestra errores ni cuadros detenidos.
- **Ajustes de esa pasada:** HDR, profundidad de campo, desenfoque radial, refracciones y desplazamiento del agua encendidos con `NVSW_INI`. No eran los ajustes actuales del usuario.
- **Datos propios:** la configuración, el entorno y la partida 17 quedaron idénticos.

### Qué se sabe de la causa

- **Sospecha del 25/12 (confirmada el 26/12, ver el final):** la compresión del color (`NVSW_COMPRESION`). Está encendida por defecto desde la b258; el registro de la b257 dice «no» y el de la b259, «sí». El daño son bloques y sólo en la escena.
- **En contra o sin saber:** las dos pasadas anteriores, también con compresión, terminaron la ruta, pero sin fotos: no se sabe si se vieron bien. Tampoco se sabe si falla con los ajustes actuales del usuario.
- **Idea del usuario, posible y sin probar: compresión y HDR juntos.** `textura_nativa` (`crates/wgpu-dk/src/objetos.rs`) comprime todos los destinos de color 2D que no son de cómputo, sin mirar el formato; entra también `Rgba16Float`. En los registros de la serie, ese formato aparece en la pasada con los cinco efectos y no en la de ajustes actuales. Los halos alrededor de los bloques hacen pensar que el brillo del HDR agranda el daño, aunque no sea su origen. Si `NVSW_COMPRESION=0` lo arregla, el paso siguiente sería excluir sólo ese formato (build nueva) para conservar el resto de la mejora.
- **Prueba empezada y cancelada:** sin y con compresión, con fotos. Se detuvo en el arranque de la primera pasada, por pedido del usuario. No hay ninguna foto: **no aporta nada a favor ni en contra**.

### Prueba de la compresión (aparte de la del HDR)

1. b259, cuatro pasadas: `NVSW_COMPRESION` en 0, 1, 1, 0; cinco entradas al refugio en cada una, con fotos. Ruta y guion ya preparados.
2. Si falla sólo con 1, es muy probable que sea la causa: se apaga con `NVSW_COMPRESION=0` en `entorno.txt`, sin build nueva. Costo esperado: perder el +2 a +4 % que dio con la b256.
3. Si falla con 0, la causa es otra. Si no falla nunca, no queda descartada: es intermitente.

## 2. Ajustes actuales del usuario contra los anteriores

Los cinco efectos de arriba apagados (ahora) contra encendidos (antes). b259, sin cargador, CPU 1020 y GPU 460,8 MHz. **Una sola pasada de cada una**; falta el aire libre.

| Tramo | Antes (FPS) | Ahora (FPS) | Cambio |
|---|---:|---:|---:|
| casa, quieto | 37,89 | 47,33 | +24,9 % |
| salón, quieto | 38,71 | 48,95 | +26,5 % |
| Wrangler, quieto | 16,55 | 18,10 | +9,4 % |
| Gomorra, quieto | 24,77 | 28,29 | +14,2 % |
| Lucky 38, quieto | 22,70 | 25,82 | +13,7 % |
| refugio, quieto | 15,81 | 21,67 | +37,1 % |

- Más FPS en los 18 tramos: de +4,0 % (Gomorra girando) a +37,1 % (refugio quieto).
- No se midió cuánto aporta cada ajuste por separado.
- A cambio se pierden esos efectos; sin HDR el cielo se ve demasiado brillante (PROBLEMAS.md, §7).

## 3. Proyectos y mods revisados

| Qué | Conclusión |
|---|---|
| zlib Updated - NVSE | No hace falta: el port ya usa un zlib moderno (`native_inflate`), encendido por defecto. |
| Cathedral Assets Optimizer | No para los archivos originales: poca ganancia esperable y riesgo. Podría servir para mods con texturas sin comprimir. No se midió. |
| Project G.E.C.K. (Fallout 3 de Xbox 360 en Switch, AGPL) | Sólo referencia. Sus 29,6 FPS en la zona más pesada son a 480p con FSR. Ideas para estudiar: color R11G11B10 y cuarto núcleo como programa instalado. |

## Agregado del 26/12: el HDR tenía valores inválidos

Hallazgo de una revisión de Codex, comprobado después en el registro y en el código. Después se escribió un interruptor de prueba (abajo).

**Comprobado en el registro** (`completo-log.txt` de la serie de interiores de la b259). El monitor `HDR watch` avisa en el cuadro 6817:

| Textura (`Rgba16Float`) | Píxeles inválidos (NaN o infinito) | Puntos sueltos muy brillantes |
|---|---:|---:|
| 1280x720 (dos líneas iguales) | 6.905 | 5.757 |
| 640x256 | 3.946 | 1.170 |
| 256x256 | 1.605 | 744 |
| 64x64 | 966 | 129 |
| 16x16 | 220 | 4 |

Es compatible con los bloques blancos y de colores. El registro no dice en qué paso nacen los valores.

**Comprobado en el código:**
- `crates/wgpu-dk/native/bridge.c`, `make_memory`: un bloque guardado del mismo tamaño y tipo se reutiliza sin limpiarlo.
- `crates/d3d9-wgpu/src/device.rs` (~4803): sin un borrado pendiente, la pasada usa `LoadOp::Load` y conserva lo que había en la textura.

**Hipótesis, sin confirmar:** una textura HDR nueva recibe un bloque usado y se lee antes de escribirla entera. La compresión del color sigue bajo sospecha.

La memoria nueva del montón tampoco se limpia: no hace falta que el bloque sea reutilizado para que traiga basura. wgpu promete texturas nuevas en cero y este backend no lo cumple.

**Escrito, apagado: `NVSW_HDR_LIMPIO`** (`crates/wgpu-dk/src/hdr_limpio.rs`). Toca las texturas 2D nuevas en las que se dibuja: las de color en coma flotante y, con la compresión encendida, todas las comprimidas.
- Sin poner: nada cambia.
- `mira`: anota y no limpia. Líneas `[hdr-limpio] nueva WxH FMT: bloque reutilizado|nuevo, N de M muestras con basura, K inválidas` (tope 200). Sirve para ver si nacen sucias.
- `1`: anota y las limpia antes de cualquier uso.

Comprobado en la PC: 17/17 pruebas de `wgpu-dk`; `bridge.c` compila para Switch sin avisos; el Rust exclusivo de la consola pasa el control de tipos (compilado como Linux, no como Switch). **Sin comprobar: la compilación completa y el efecto en la consola.**

**Prueba, con la próxima build** (necesita permiso): la ruta de interiores con HDR; el aviso salió en la tercera pasada, así que hacen falta al menos tres.
1. `mira`: ¿hay líneas con inválidas justo antes de un `HDR watch`, con las mismas medidas? Si las hay, la hipótesis gana fuerza; si el aviso sale con las texturas limpias de nacimiento, se descarta.
2. `1`: el aviso no debería volver. Es intermitente: una serie limpia no lo prueba.
3. Aparte, `NVSW_COMPRESION=0`, que no necesita build.

## Para hacer el arreglo (prueba del 26/12 con la b261)

### Qué se probó

Misma build, HDR y los otros cuatro efectos encendidos, sin mods. Cinco idas de Lucky 38 al refugio (`coc Vault3b`) por pasada. Sólo cambia `NVSW_COMPRESION`.

| Pasada | Compresión | Lecturas del HDR | Con valores inválidos | Con puntos brillantes sueltos | Fotos rotas |
|---|---|---:|---:|---:|---|
| 1 | no | 709 | 0 | 0 | ninguna |
| 2 | sí | 559 | 454 | 369 | 014, 015 (009 y 011 son fuego de un ataque) |
| 3 | sí | 712 | 606 | 414 | 014 (en Lucky 38) |
| 4 | no | 711 | 0 | 0 | ninguna |

- **Cuándo empieza:** justo después de la primera entrada al refugio, en las dos pasadas con compresión (cuadros 1785 y 1777).
- **Qué cambia en ese momento:** hay una textura HDR de 1280x720 más (de 4 a 5, unos 7 MB). También pasa sin compresión, y ahí no falla.
- **Se propaga:** en el primer aviso de la pasada 2 hay 7.510 píxeles inválidos en 1280x720, y también en 640x256, 256x256, 64x64 y 16x16. Después sigue fuera del refugio.
- **No siempre se ve:** la pasada 3 tuvo inválidos en 606 lecturas y una sola foto rota. Una foto limpia no alcanza para aprobar: hay que mirar el contador.
- **FPS medios, pasadas 1 a 4 (sin, con, con, sin):** Lucky 38 22,5 / 22,9 / 22,9 / 22,6; refugio quieto 18,1 / 16,9 / 19,1 / 19,5; refugio girando 20,0 / 18,9 / 21,8 / 22,6. Es ruido: en esta ruta no se ve ventaja de la compresión. El +2 a +4 % se midió con la b256, en otra ruta.
- Las cuatro terminaron sin cierres. Chip: 46,2 °C como máximo.

### Qué está demostrado y qué no

- **Demostrado:** sin compresión la falla no apareció; con compresión apareció siempre, en el mismo punto.
- **Hipótesis:** la textura nueva recibe memoria con marcas de compresión viejas, y la GPU lee mal los bloques que nadie escribió antes.
  - `textura_nativa` (`crates/wgpu-dk/src/objetos.rs`) comprime todo destino de color 2D que no sea de cómputo.
  - `make_memory_from` (`crates/wgpu-dk/native/bridge.c`) reutiliza bloques con sólo mirar tamaño y flags. No sabe si la textura anterior era comprimida, ni limpia nada.
  - `wgpu` promete que una textura nueva se lee como ceros; `wgpu-dk` no lo cumple.
- **Otra explicación posible (falsa, ver «Repaso del código» al final):** `dkp_end_pass` descarta el color con `dkCmdBufDiscardColor`. Si algo lee después esa textura comprimida, el resultado también sería basura. La limpieza inicial no arreglaría ese caso.

### Arreglos posibles, en orden

1. **Limpiar con la GPU cada textura comprimida nueva, una vez, antes de usarla.** Conserva la compresión; el costo es una limpieza por textura creada, no por cuadro. Ya está escrito para todas las comprimidas y las HDR, en todos sus niveles y capas: `NVSW_HDR_LIMPIO=1` (`crates/wgpu-dk/src/hdr_limpio.rs`, commit `f82157796` y el siguiente que lo extiende), apagado y sin probar en consola. La condición es la misma que pone la compresión (`comprimible`, en `objetos.rs`). Si funciona, dejarlo encendido por defecto.
2. ~~Revisar los descartes~~: no aplica, el motor nunca pide descartar el color (ver el final).
3. **Separar los bloques reutilizados** de texturas comprimidas y sin comprimir en `make_memory_from`. No alcanza solo: una comprimida puede heredar marcas de otra comprimida.
4. **Último recurso: no comprimir las HDR.** Conserva la compresión en el resto; se pierde una parte de la mejora, sin medir.

Mientras tanto, `NVSW_COMPRESION=0` en `entorno.txt` evita la falla en esta prueba, sin build nueva.

### Cómo comprobarlo (build nueva, con permiso)

1. Misma ruta, compresión siempre encendida: `NVSW_HDR_LIMPIO` en 0, 1, 1, 0.
2. **Aprobado:** 0 lecturas con inválidos en las pasadas con 1, y que las de 0 sigan fallando. Si las de 0 no fallan, la prueba no sirve.
3. Repetir 1 con los ajustes del usuario y medir FPS contra `NVSW_COMPRESION=0`.
4. `NVSW_HDR_LIMPIO=mira` no puede descartar la hipótesis: lee la memoria con la CPU y no ve las marcas de compresión.

**Datos locales:** `~/fnv/medidas/claude-b261-refugio-compresion-1319` (registros y fotos). **Guion:** `~/fnv/medidas/guiones-claude/serie-refugio-compresion-261.sh`.

## Resultado con la b262 (26/12): la limpieza no la arregla

Misma ruta y mismos ajustes, compresión siempre encendida. Sólo cambia `NVSW_HDR_LIMPIO`.

| Pasada | Limpieza | Lecturas del HDR | Con valores inválidos | Con puntos brillantes sueltos | Primer cuadro malo | Fotos rotas |
|---|---|---:|---:|---:|---:|---|
| 1 | no | 711 | 606 | 66 | 1777 | ninguna |
| 2 | sí | 710 | 605 | 64 | 1781 | 008 |
| 3 | sí | 553 | 448 | 61 | 1809 | 008 |
| 4 | no | 560 | 454 | 61 | 1785 | ninguna |

- **La prueba vale:** las dos pasadas sin limpieza fallaron. Con limpieza también, en el mismo momento (primera entrada al refugio) y con la misma cantidad de píxeles (6.761 a 7.349 en 1280x720).
- **La limpieza corrió:** 65 texturas limpiadas en cada pasada con `1`.
- **Descartado como arreglo:** limpiar una vez cada textura nueva. El contenido inicial no parece ser la causa; se puede ensuciar después.
- **Sigue en pie:** hace falta la compresión (0 inválidos en las dos pasadas sin ella, b261).
- **Las fotos no alcanzan:** `fotos-rotas.py` cuenta blanco puro y confunde el fuego de un ataque con la falla. Manda el contador `HDR watch` de `log.txt`.
- **FPS:** diferencias dentro del ruido. Las cuatro terminaron sin cierres.

**Datos locales:** `~/fnv/medidas/claude-b262-refugio-limpio-1529`. **Guion:** `~/fnv/medidas/guiones-claude/serie-refugio-limpio-262.sh`.

## Repaso del código (26/12): el descarte no es, y qué probar

- **El descarte del color era una sospecha falsa.** `dkp_end_pass` sólo descarta con `StoreOp::Discard`, y ningún crate del motor lo pide.
- **Causa: todavía sin saber.** Leyendo deko3d quedan estas candidatas, todas sin probar:
  1. ~~Barrera corta~~ al leer un destino comprimido: `DkBarrier_Primitives` en vez de `Full`. **La barrera pedida ya era `Full`**; falta ver si se omite alguna (abajo).
  2. **Bloque reutilizado:** la misma memoria pasa de un tipo de compresión a otro (32 a 64 bits) y se le cambia el mapa sin más.
  3. **Copias entre imágenes comprimidas**, con el copiador o el motor 2D.
- **Opción nueva, necesita la próxima build:** `NVSW_COMPRESION=sin-hdr` no comprime los destinos en coma flotante y conserva la compresión en los demás. Sin valor, todo queda como antes. Es un rodeo, no la causa: la escena HDR pierde la compresión, así que puede perder parte del +2 a +4 %.
- **Orden de prueba, mismo refugio y contador HDR:**
  1. `DKP_BARRIER=full` con la b262, sin build nueva. Si da 0 inválidos, es una barrera y el arreglo conserva la compresión entera.
  2. Con la build siguiente, `NVSW_COMPRESION=sin-hdr`: inválidos y FPS contra `NVSW_COMPRESION` en `1` y en `0`.

### `DKP_BARRIER=full` con la b262 (26/12): no arregla

| Pasada | Barrera | Lecturas | Con valores inválidos | Primer cuadro malo |
|---|---|---:|---:|---:|
| 1 | normal | 706 | 600 | 1801 |
| 2 | full | 707 | 603 | 1789 |
| 3 | full | 713 | 606 | 1777 |
| 4 | normal | 561 | 455 | 1781 |

- Falla 4 de 4, igual con las dos. FPS dentro del ruido. Sin cierres.
- **La prueba no cambiaba nada (lo vio Codex; comprobado):** con `NVSW_BARRERA_LIGERA=0` toda barrera pedida incluye la L2 y `bridge.c` ya elige `Full`. Registros: 0 ligeras de unas 55.000 a 59.000 en las cuatro pasadas. Valen como cuatro repeticiones de la falla.
- **Prueba que sí sirve, sin build:** `NV_B_BARRERAS=todas` pone una barrera entre cada comando de las listas (no entre dibujos de una misma pasada). Orden: sin ajuste, todas, todas, sin ajuste; comprobar que suba la cantidad de barreras.
- **Datos:** `~/fnv/medidas/claude-b262-refugio-barrera-1611`. **Guion:** `~/fnv/medidas/guiones-claude/serie-refugio-barrera-262.sh`.

### La memoria reciclada tampoco parece ser (registros de la serie de la limpieza)

- En las pasadas 2 y 3, la textura 1280x720 `Rgba16Float` creada al entrar al refugio vino en un **bloque nuevo y en cero**, y se limpió. La falla sale justo después (cuadros 1781 y 1809).
- Eso descarta la reserva de bloques de `bridge.c` para esa textura. No descarta marcas de compresión viejas del lado del sistema o de la GPU.
- Al fallar hay **dos texturas 1280x720 con la misma cantidad exacta** de píxeles inválidos (7349 y 7349; 6787 y 6787): una parece copia de la otra. Las más chicas también salen mal, probablemente heredado.
- **Corrección (Codex, comprobado):** los pares no prueban una copia directa. `StretchRect` de color de una muestra dibuja un triángulo, y las dos texturas figuran como destinos de dibujo; en las pasadas 1 y 2 de la serie de barreras hay una sola (36024 y 36199). `copy_for_sampling` sí copia directo, pero su destino no va comprimido. Antes de cambiar el copiador, registrar ID de origen y destino, orden y compresión de copias y dibujos HDR. Detalle: `codex.md` de `local/codex-cierre-cola` (`201b9b2eb`).

## `NV_B_BARRERAS=todas` con la b262 (26/12, 16:55)

Refugio, compresión y monitor HDR encendidos, orden no / todas / todas / no.

| Pasada | Barreras | Lecturas HDR con píxeles inválidos | Píxeles inválidos en el primer aviso de 1280x720 |
|---|---:|---:|---:|
| 1, no | 58.032 | 455 de 562 | 36.270 |
| 2, todas | 82.370 | 608 de 713 | 6.851 |
| 3, todas | 81.748 | 454 de 559 | 6.973 |
| 4, no | 56.593 | 610 de 716 | 36.138 |

- **No arregla: falla 4 de 4.** Esta vez la opción sí actuó: unas 25.000 barreras más por pasada (+43 %).
- La diferencia de píxeles (36.000 o 7.000) no se atribuye a la opción: en la serie anterior aparecieron los dos valores sin cambio efectivo.
- Hace improbable que falte una barrera entre comandos. No cubre los dibujos de una misma pasada.
- Sin cierres. Partida 17, lista de partidas e ini idénticos; configuración repuesta.
- **Sigue, con build:** registro de ID de textura, origen y destino, orden de copias y dibujos HDR y compresión efectiva, hasta el primer cuadro inválido; y probar `NVSW_COMPRESION=sin-hdr`.

## Preparado para la próxima build (26/12)

Las dos opciones están escritas y apagadas. Ninguna se probó en la consola.

1. **`NVSW_COMPRESION=sin-hdr`** contra `NVSW_COMPRESION=1`, orden 1 / sin-hdr / sin-hdr / 1, con el monitor HDR encendido: dice si evita la falla y cuántos FPS cuesta.
2. **`NVSW_RASTRO_HDR=1`**, en una pasada aparte y con compresión normal (`crates/wgpu-dk/src/rastro_hdr.rs`). No usar esa pasada para medir FPS: el monitor lee todos los cuadros.
   - Necesita el monitor: con `NV_D3D9_HDR_WATCH=off` no escribe nada.
   - Guarda en memoria los comandos HDR de los últimos 24 cuadros. Sólo escribe cuando el monitor pasa de sano a inválido: del último cuadro sano al malo, hasta 4 cuadros, 400 líneas por cuadro y 3 volcados por sesión.

**Cómo leer `[rastro-hdr]` en `log.txt`:**

- `B` al principio: hubo una barrera antes del comando. `-`: no hubo.
- `T12:1280x720:Rgba16Float:comp`: número de textura, tamaño, formato y si va comprimida.
- Cada pasada dice destinos, si carga o limpia, dibujos, mezcla, zonas, recortes, programas y texturas atadas. Atada no asegura que el programa la lea.
- «¡ES SU DESTINO!»: una textura atada es también la que se está escribiendo.
- «monitor: lectura N de T…»: en qué punto del orden leyó el monitor. Lo que importa está antes de esa línea.

**Qué buscar:** el primer comando que escribe la textura mala, si carga contenido viejo o lo limpia, y si le falta la `B`.

## Resultado con la b263 (26/12): `sin-hdr` evita la falla y cuesta FPS

Misma ruta y misma partida de prueba. Primero con el monitor HDR y fotos; los FPS aparte, sin monitor.

| Pasada | Compresión | Cuadros leídos | Con valores inválidos |
|---|---|---:|---:|
| 1 | normal | 709 | 603 |
| 2 | `sin-hdr` | 709 | 0 |
| 3 | `sin-hdr` | 713 | 0 |
| 4 | normal | se cerró el juego, no vale | — |
| 4 repetida | normal | 715 | 610 |

FPS, orden normal / `sin-hdr` / `sin-hdr` / normal (promedio de dos pasadas):

| Tramo | Normal | `sin-hdr` | Cambio |
|---|---:|---:|---:|
| Exterior quieto | 22,26 | 21,95 | -1,4 % |
| Lucky 38, 1 | 23,12 | 22,66 | -2,0 % |
| Lucky 38, 2 | 23,50 | 23,09 | -1,7 % |
| Refugio quieto, 1 | 18,65 | 17,73 | -4,9 %, dentro del ruido |
| Refugio quieto, 2 | 18,60 | 17,49 | -6,0 %, dentro del ruido |
| Refugio girando, 1 | 22,64 | 19,54 | -13,7 %, con 7 % más de dibujos |
| Refugio girando, 2 | 22,51 | 20,88 | -7,3 % |

**Qué significa:** la falla necesita destinos HDR comprimidos. `sin-hdr` es un rodeo, no el arreglo, y cuesta alrededor de 1 FPS en el refugio y medio o menos afuera.

**Sin comprobar:** el primer comando que daña la imagen (ver el rastro, al final), el costo en peleas, y si la imagen rota altera los FPS de la compresión normal en el refugio.

Datos: `medidas/claude-b263-refugio-sinhdr-1841`, `-1913` y `-fps-1920`. La `-1912` no arrancó.

## Cierre del juego en la b263 (26/12, 19:05), aparte de la imagen

Fue en la pasada 4, con compresión normal. Puntero nulo en `havok::casts::phantom_cast_ray`, llamado desde `ragdoll_cast_ray` y `bhk_ragdoll_penetration_util_update` en el hilo principal: la zona de detección ya no tenía mundo físico y el código lo lee igual. Que venga de un cambio de celda es una sospecha. Las opciones nuevas de física estaban apagadas. Ocurrió 1 vez en 9 pasadas de la b263.

Arreglo escrito el 26/12 en `crates/engine-typed/src/havok/casts.rs`: si el mundo es nulo, no se pide el filtro. La primera vuelta recorre la misma lista sin leer el mundo y no falló, por eso alcanza con esa lectura. **Sin compilar ni probar:** compila en el CI, que no corre las pruebas de física que cubren esta función.

## Primer intento con `NVSW_RASTRO_HDR=1` (b263, 26/12, 20:00): sin datos

El juego se cerró al entrar al refugio por la cola de la física (ver `PROBLEMAS.md`, `NVSW_COLA_HAVOK`), antes de guardar una línea del registro. No dice nada sobre la imagen. Hay que repetirla.

## Rastro HDR completo (b263, 26/12, 20:05): dónde nace la falla

Una pasada, con `NVSW_RASTRO_HDR=1` y `NVSW_COLA_HAVOK=1`. Terminó sin cierres. Una sola pasada no demuestra que esa protección evite el cierre.

Primer cuadro malo: 1759, primera entrada al refugio. Último leído sano: 1488. Desde el 1759, todos malos. T9 y T14 son 1280x720, Rgba16Float, comprimidas. Orden en el 1759:

1. Se crea T14.
2. Tres pasadas dibujan la escena en T9. El monitor la lee: **0 inválidos**.
3. Un dibujo a pantalla completa, sin mezcla, copia T9 a T14 (carga, no limpia; programa `#9299bc36`).
4. El monitor lee T14: **36.502 inválidos**, máximo 65504.
5. T9 lee T14 en 58 dibujos y así la falla vuelve a la escena. En el cuadro siguiente ya hay inválidos en una 1280x720 y pasan a las chicas.

El mismo programa, leyendo T9 y escribiendo en T10 (640x256), salió sano en ese cuadro.

**Qué significa:** la falla aparece en la copia de T9 a T14, una textura recién creada. No viene de los dibujos de la escena.

### Hipótesis nueva: se agotan o se comparten las marcas de compresión

- La GPU guarda aparte, en un espacio limitado, las marcas que dicen cómo está comprimido cada bloque.
- deko3d (`dk_memblock.cpp`, `MemBlock::initialize`) mapea **todos** los bloques de imagen con un tipo comprimible (`NvKind_C32_2CRA`), también los de texturas comunes. Después (`getGpuAddrForImage`) sólo cambia el tipo de los que lo usan.
- Al entrar al refugio la placa pasa de 2.176 a 2.892 bloques (412 a 534 MiB; ese total no es sólo de imágenes).
- Si el sistema entrega marcas por mapa y se quedan cortas, T14 puede quedar sin marcas propias. Explicaría que haga falta la compresión, que empiece con una textura nueva, que siga en todos los cuadros y que no la arreglen limpiar ni las barreras.
- **No está demostrado:** no hay documentación a mano de cómo reparte esas marcas el sistema de la consola. También siguen posibles una lectura mala de T9 comprimida y una copia que no cubra todo.

### Preparado: `NVSW_COMPRESION_JUSTA=1` (apagado)

- Sólo los bloques de imágenes comprimidas o de profundidad piden el mapa comprimible; el resto usa el común. Los bloques guardados de cada clase no se mezclan. No quita compresión a ninguna imagen.
- Código: `crates/wgpu-dk/native/bridge.c` y `--wrap=nvAddressSpaceMap` en `crates/nvswitch/build.rs`.
- `log.txt` dice `mapas comprimibles pedidos N, hechos sin compresión M`. Con la opción, M tiene que ser mayor que 0; si no, la prueba no vale.
- Comprobado en la PC: `bridge.c` compila con la herramienta de Switch y enlaza con deko3d y libnx; `wgpu-dk`, 20 pruebas bien (no cubren esta opción). **Sin compilar el binario entero ni probar en la consola.**

**Prueba (build nueva, con permiso):** misma ruta, compresión normal, monitor HDR encendido, `NVSW_COMPRESION_JUSTA` 0 / 1 / 1 / 0. Aprobado: 0 inválidos con 1 y falla con 0. Después, FPS aparte. Si con 1 falla igual, la hipótesis cae y sigue `sin-hdr` sólo para la copia T14.

Datos: `medidas/claude-b263-refugio-rastrohdr-2005`.

### Revisión de Codex (26/12): la hipótesis pierde fuerza, la prueba sigue

Fuentes y líneas en `HDR-PLAN-B.md`.

- En el controlador abierto para este chip (nvgpu de Linux), las marcas son de cada memoria y no se repiten entre dos vivas. Si se agotan, la imagen queda sin comprimir, no rota.
- Cuenta estimada en el refugio: unas 7.200 líneas usadas de unas 32.800. No parecen agotarse. No se sabe si el sistema de la consola hace lo mismo.
- `NVSW_COMPRESION_JUSTA`: no se mezclan los bloques de cada clase. Los contadores miden pedidos, no mapas logrados. `exact_compression` se inicializa sin sincronizar: los hilos escribirían el mismo valor, así que no obliga a rehacer la b264; corregirlo en la próxima.
- La prueba 0/1/1/0 dice si la opción evita la falla, no por qué.
- **Plan B sin escribir:** al crear T14 no hay nada seguro que la distinga de T9. Hace falta antes un rastro de quién la pide.

### b264 con `NVSW_COMPRESION_JUSTA` (26/12, 22:36): una pasada de cada una, muy buena señal

Compresión normal y `NVSW_COLA_HAVOK=1` en todas. La serie era 0/1/1/0 y quedó cortada en la tercera por un cierre de la física.

| Pasada | Opción | Mapas sin compresión | Cuadros con valores inválidos |
|---|---|---|---|
| 1 | apagada | 0 de 1460 | 451 de 557 |
| 2 | encendida | 1399 de 1471 | 0 de 717 |
| 3 | encendida | 1386 de 1428 | cortada; 0 de 117 leídos, no se cuenta |
| 4 | apagada | no corrió | |

- La opción actuó: los contadores lo muestran.
- FPS con el monitor encendido, un solo par, sólo orientativo: Lucky 38 22,9 contra 23,1; refugio quieto 16,8 contra 19,6; girando 18,4 contra 22,3. No se ve pérdida; la mejora puede deberse a la imagen rota de la pasada 1 y falta medirla aparte.
- Falta: repetir la opción encendida y medir FPS sin monitor. No se sabe por qué funciona.

Datos: `medidas/claude-b264-refugio-justa-2236`.

**Repetición (22:56), cortada en la segunda pasada por el mismo cierre:** apagada, 457 de 563 malos; encendida, se cerró antes de terminar y no se cuenta. Sigue habiendo una sola pasada completa con la opción.

**Corrección sobre los FPS:** la pasada apagada de esta serie dio 23,1 / 20,0 / 23,7 (Lucky, refugio quieto, girando), igual o más que la encendida de la anterior (23,1 / 19,6 / 22,3). La mejora de 17 % no se repitió: no hay ganancia demostrada.

Datos: `medidas/claude-b264-refugio-justa-2256`.

### b264, cuatro pasadas más (26/12, 23:11): la imagen no se rompió en ninguna

`NVSW_COMPRESION_JUSTA=1`, `NVSW_COLA_HAVOK=0`, compresión normal, sin mods. Las cuatro terminaron.

| Pasada | Cuadros malos | Mapas sin compresión / pedidos | FPS Lucky / quieto / giro |
|---|---|---|---|
| 1 | 0 de 567 | 1384 / 1455 | 23,1 / 16,6 / 19,6 |
| 2 | 0 de 715 | 1391 / 1461 | 23,1 / 19,6 / 22,4 |
| 3 | 0 de 566 | 1384 / 1454 | 23,3 / 18,2 / 21,3 |
| 4 | 0 de 566 | 1388 / 1458 | 23,2 / 19,2 / 21,5 |

Con la opción van 5 pasadas completas y 0 cuadros malos de 3131. Apagada, en la misma build: 451 de 557 y 457 de 563.
Es el arreglo recomendado. El mecanismo exacto sigue sin demostrar. Falta medir el costo en FPS sin el monitor, alternando 0/1/1/0, y probar otras zonas.

### FPS con y sin la opción (26/12, 23:36): serie cortada, no sirve para comparar

Sin monitor, 0/1/1/0. Terminó sólo la primera (opción apagada). La segunda se cerró por la física (`CIERRE-B264-PARES.md`). El costo en FPS sigue sin medir bien.
