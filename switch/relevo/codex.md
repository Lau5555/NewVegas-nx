# Codex · Informes de NVRS-NX

Al terminar cada análisis, agregar una entrada arriba con fecha, versión revisada,
evidencia, hipótesis y próximo paso. Registrar también qué se probó y qué falta.
Si cambia una conclusión, dejar la corrección junto al hallazgo original.

## 26/12/2026 · Cierre en la carga de b261

El ELF confirma recursión en la cola de Havok. El original también recurre.
El candado global no permite atribuir el bloqueo a un mundo concreto.
Protección local `5e85661e1`, apagada (`NVSW_COLA_HAVOK=1` para probar).
Pasaron la regresión de la operación 22 y 512 casos anidados con dobles.
Sin compilar el motor ni probar la consola. Falta confirmar que el mundo
se libera y la cola se vacía. [Informe](CIERRE-COLA-HAVOK.md).

## 26/12/2026 · Peleas grandes, segunda revisión desde b262

**Base medida.** Havok ocupó 55,5 puntos del cuadro en b253. No hay
mediciones nuevas en consola. En b261 la caja de terreno no dio una
ganancia clara.

**Rama local/codex-fisica-2.** Tres opciones nuevas apagadas. Medir primero
`NVSW_INTEGRA_LOCAL=1` (fb81b7cef), después `NVSW_CUERPOS_FILA=1`
(7bd85e2c9) y al final `NVSW_PRODUCTO_TRI=1` (246518841). Las ganancias
podrían ser de décimas de punto o nulas. Comparar cada una por separado.

**Verificación.** Pasaron modelos de matrices, orden de operandos y
solapamiento de memoria. Falta compilar el motor, cotejar bits reales y
medir en ABBA. El [informe de física](FISICA-CADAVERES.md) incluye los
rangos, riesgos y una lista de funciones que escriben en Havok desde el
juego. No se difirieron escrituras.

## 26/12/2026 · Render y trabajo nativo

Revisión de código hasta `5ec370a2e` y perfiles anteriores. Meta de 33,3 ms
por cuadro en CPU y GPU, con relojes de fábrica y calidad de PC.

**Medido.** En exteriores de la b253, el dibujo del mundo ocupó el 39,5 %
del hilo principal y la actualización de escena el 26,2 %. Dentro de esta
última, esqueletos 12,3 %, cola de partículas 5,8 % y `skin_bound` 3,4 %.
Los tiempos se solapan. La b261 registró 1.200 lecturas de texturas en
150 cuadros observados por el monitor HDR. Se desconoce el costo en ms.

**Orden de pruebas propuesto**

1. Comparar el monitor HDR normal con `NV_D3D9_HDR_WATCH=off` en ABBA,
   con HDR activo en ambas variantes. En `d3d9-wgpu/src/bright.rs`, el
   monitor analiza texturas cada cuatro cuadros. Apagarlo elimina el
   diagnóstico de píxeles inválidos. Mantenerlo activo al investigar el refugio.
2. Medir tiempos por pasada con `NV_B_GPU_TIEMPOS=1` por separado.
   En una versión que los incluya, probar `NVSW_CANALES_VISTA=1` y
   `NVSW_ALFA_GPU=1` por separado. Quedaron fuera de la b261. Comparar
   pelo, rejas, vegetación, transparencias y tirones de compilación.
   La mejora anterior de 3,6 ms en el salón fue con `NVSW_OPACOS=1`
   y `NVSW_PREVIA_Z=2` juntos. La previa sola no adelantó dibujos en b229.
3. Con `NV_NATIVE_RENDERER_STATS=2`, ordenar por costo los dibujos que
   quedan fuera de las plantillas de `engine-typed/src/draw/extract.rs`.
   Revisar partículas, controladores y pasadas de iluminación y de piel.
   Comparar constantes, orden de dibujo e imagen antes de ampliar la cobertura.

**Ideas sin medir.** Precalcular las posiciones de los recursos que
`wgpu-dk/src/dibujo.rs` busca por binding. Invalidarlas al cambiar la
disposición. En `scene/queue.rs::update_geometries`, contar las mallas
actualizadas por la cola de partículas. En `scene/skin.rs::skin_bound`,
probar operaciones vectoriales sólo con resultados idénticos bit a bit.
La compresión de profundidad requiere resolverla antes de leerla.

## 26/12/2026 · Imagen rota en el refugio, b259

**Actualización posterior.** La b261 reprodujo la falla en 2 de 2 pasadas con compresión y 0 de 2 sin ella. El informe específico tiene prioridad sobre las hipótesis iniciales de esta entrada.

**Comprobado.** El registro de la tercera pasada corrige la primera lectura
del [informe del refugio](INFORME-B259-IMAGEN-ROTA.md). Tras entrar en
Vault3b, el monitor HDR detectó en el cuadro 6817 dos destinos de 1280×720
con 6.905 píxeles no finitos y 5.757 puntos brillantes aislados en cada uno.
Otros cuatro destinos menores también tenían valores inválidos. El HUD se
veía bien y la captura 13 segundos después era normal. No se sincronizó
la captura con un número de cuadro exacto.

**Hipótesis.** En `wgpu-dk/native/bridge.c::make_memory` se reutilizan
bloques sin limpiar. En `d3d9-wgpu/src/device.rs`, una pasada puede pedir
`LoadOp::Load`. Falta comprobar si se leyó una región sin inicializar.
Tampoco se demostró que la compresión de color causara el fallo.

**Próximo paso.** Registrar el primer uso de cada destino HDR y comparar
la compresión de color apagada y encendida en la misma ruta. Mantener
los cinco efectos originales y el monitor HDR. Sin reproducción nueva.

## 26/12/2026 · Física y cadáveres, b261

**Medido.** Dos pasadas sin pares inertes. Tras la pelea quedaban 68 y 44
cuerpos activos, 21 animados en cada pasada. Los pares cadáver-fijo no
permiten contar cadáveres únicos. El relevo actualizado en `cdbfb36e5`
informa que guardar la búsqueda del terreno no dio ganancia.

**Revisión.** Las condiciones de sueño examinadas coinciden con el
ejecutable de PC. Queda por distinguir movimiento residual, sueño
deshabilitado, veto de velocidad y reactivaciones. Ver el
[informe de física](FISICA-CADAVERES.md) para las funciones y direcciones.

**Pruebas y pendientes.** Usar `NVSW_FISICA_CUENTA=1` y `NVSW_SUENO=1`
juntos para diagnosticar. Comparar después `NVSW_MOPP_BLOQUES=1` y
`NVSW_VELOCIDADES_PAR=1` por separado, sin contadores. Pasaron los
modelos de Python de memoria y operaciones. Falta probar el Rust integrado.
La rama compartida restauró las condiciones de compilación de Switch en
`6d5d9f73c` tras detectar llamadas a un módulo ausente en PC.
