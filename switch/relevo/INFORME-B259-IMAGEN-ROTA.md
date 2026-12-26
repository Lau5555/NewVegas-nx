# Informe: imagen rota y ajustes del usuario con la b259 · 25/12/2026

**Estado: retomado el 26/12 a pedido del usuario. Hay un arreglo de prueba apagado, sin probar en consola. La causa no está confirmada. La b259 sigue sin aprobar; para jugar, la b257.**

## 1. Imagen rota en el refugio

- **Dónde:** `coc Vault3b`, tercera pasada de una serie de medición en interiores, unos 4 minutos y medio después de arrancar.
- **Qué se vio:** la escena tapada por bloques blancos y de colores; el HUD, intacto. En la captura siguiente, 13 s después, la imagen era normal.
- **Cómo terminó:** el usuario cerró el juego. No estaba colgado (22 y 15 FPS en las capturas) y `log.txt` no muestra errores ni cuadros detenidos.
- **Ajustes de esa pasada:** HDR, profundidad de campo, desenfoque radial, refracciones y desplazamiento del agua encendidos con `NVSW_INI`. No eran los ajustes actuales del usuario.
- **Datos propios:** la configuración, el entorno y la partida 17 quedaron idénticos.

### Qué se sabe de la causa

- **Sospecha, sin probar:** la compresión del color (`NVSW_COMPRESION`). Está encendida por defecto desde la b258; el registro de la b257 dice «no» y el de la b259, «sí». El daño son bloques y sólo en la escena.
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

**Escrito, apagado: `NVSW_HDR_LIMPIO`** (`crates/wgpu-dk/src/hdr_limpio.rs`). Sólo toca texturas 2D nuevas, de color en coma flotante, en las que se dibuja.
- Sin poner: nada cambia.
- `mira`: anota y no limpia. Líneas `[hdr-limpio] nueva WxH FMT: bloque reutilizado|nuevo, N de M muestras con basura, K inválidas` (tope 200). Sirve para ver si nacen sucias.
- `1`: anota y las limpia antes de cualquier uso.

Comprobado en la PC: 17/17 pruebas de `wgpu-dk`; `bridge.c` compila para Switch sin avisos; el Rust exclusivo de la consola pasa el control de tipos (compilado como Linux, no como Switch). **Sin comprobar: la compilación completa y el efecto en la consola.**

**Prueba, con la próxima build** (necesita permiso): la ruta de interiores con HDR; el aviso salió en la tercera pasada, así que hacen falta al menos tres.
1. `mira`: ¿hay líneas con inválidas justo antes de un `HDR watch`, con las mismas medidas? Si las hay, la hipótesis gana fuerza; si el aviso sale con las texturas limpias de nacimiento, se descarta.
2. `1`: el aviso no debería volver. Es intermitente: una serie limpia no lo prueba.
3. Aparte, `NVSW_COMPRESION=0`, que no necesita build.
