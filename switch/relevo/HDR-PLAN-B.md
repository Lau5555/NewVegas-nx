# b264 · Marcas de compresión y copia de pantalla HDR

Revisión sobre `807eff6e8`. No hay evidencia suficiente para reconocer la
copia al crear la textura. Se mantiene el comportamiento de todas las opciones.

## Qué sabemos de las marcas

- [deko3d, dk_memblock.cpp][mem] crea un solo objeto nvmap y usa el mismo
  handle para las vistas pitch, genérica y comprimible C32_2CRA de un bloque
  de imagen. Para un tipo especial [modifica el tercer mapa][modify] en el
  intervalo ocupado. [Rgba16Float comprimida a una muestra][kinds] usa
  C64_2CRA. El pedido inicial C32 y el uso posterior C64 son pasos distintos.
- [libnx][nx] pasa handle y kind a MapBufferEx. Para Modify comprueba la base y
  redondea el intervalo a páginas. [El ioctl][io] devuelve al llamador el
  resultado y la dirección, sin confirmar qué marcas se concedieron.
  [Switchbrew][as] describe el mapa y el requisito de tamaño alineado.
  [Las características de GM20B][chars] indican 128 KiB de compresión.
  [deko3d][dev] abre el espacio con páginas de 64 KiB y [alinea][image]
  tamaño y comienzo de la imagen especial a esa página. Los 4 KiB de
  DK_MEMBLOCK_ALIGNMENT del bloque por sí solos no bastan para deducir la
  alineación de una imagen. En bridge.c:896–906 se usa el tamaño del
  layout y desplazamiento cero.
- En el controlador Linux [nvgpu para GM20B][fb] la página mínima apta
  es 64 KiB y una línea de marcas cubre 128 KiB. [mm_gk20a.c][choose]
  redondea el tamaño hacia arriba en líneas. [El asignador][alloc] busca
  un intervalo contiguo bajo mutex y reserva el índice cero. En el caso
  [sin exposición de las marcas al usuario][align] la alineación es una línea.
  [El mapa][map] recupera las marcas del dma_buf y sólo reserva si faltan.
  Ajusta el índice por desplazamiento. Si falla la reserva cambia al tipo
  sin compresión. [Al liberar el búfer][free] devuelve el intervalo.
  Esto permite compartir marcas entre vistas del mismo almacenamiento.
  No aparece un camino normal que asigne las mismas a dos búferes vivos
  distintos. Muchos búferes comunes que pidan esa tercera vista sí pueden
  gastar marcas aunque luego no la usen.
- [Nouveau][nouveau] también guarda las marcas en el objeto de memoria y
  cuenta referencias. [Su implementación de memoria virtual][vmm] puede
  bajar al tipo normal si no obtiene espacio. Es una segunda referencia
  de diseño. No prueba que la ruta de compresión esté activa en Tegra.
- **Cantidad.** [nvgpu][ram] toma como referencia la RAM en MiB. [GM20B][ltc]
  parte de ocho líneas por MiB, redondea la memoria de respaldo y limita el
  valor por [0x1ffff][max] (131 071). Para 4 GiB serían inicialmente 32 768.
  Estas cantidades no son un presupuesto medido de Horizon. Desconocemos
  cupos por proceso, otras reservas, fragmentación y tratamiento de Modify
  tras una degradación. Una imagen de 1280 × 720 × 8 bytes requiere al
  menos 57 líneas bajo ese modelo, antes de considerar el layout real.

## Qué implica para b263

En log.txt de la pasada del refugio, líneas 334 y 475, se pasa de 412 MiB
en 2176 bloques a 534 en 2892. Son dos muestras del total de placa.
Con una reserva por bloque, aun suponiendo que todos pidan marcas, 534 × 8
más una línea de redondeo por bloque da unas 7164 líneas como estimación
conservadora en la segunda muestra. No incluye otros clientes ni picos.
El modelo Linux debilita el agotamiento simple y sobre todo la hipótesis
de alias entre búferes. No descarta presión en Horizon ni un fallo en el
cambio de tipo. El monitor ve T9 sana por su ruta de lectura, lo que no
garantiza que el muestreo del dibujo la lea igual.

## Auditoría de NVSW_COMPRESION_JUSTA

- `crates/nvswitch/build.rs:13–15` envuelve nvAddressSpaceMap. En
  `crates/wgpu-dk/native/bridge.c:481–494` sólo se cambia C32_2CRA por
  Generic_16BX2 en bloques marcados. El tercer mapa sigue existiendo.
  Se devuelve el resultado real. No se intercepta Modify. Los dos totales
  atómicos se incrementan **antes** de saber si funcionó el mapa. También
  cuentan intentos fallidos. La lectura de ambos no es una foto indivisible.
  `src/ejecutar.rs:77–103` informa en el primer envío y cada 600 envíos.
- En :501–543 y :550–565 el pool compara tamaño y flags completos bajo
  mutex. PLAIN_BLOCK se quita sólo para el maker. En :897–906 y :937
  profundidad, stencil y compresión quedan en la clase especial y al
  devolver se guardan los flags. No vi mezcla entre clases. Dentro de la
  especial sí se reutiliza entre tipos. El pool conserva mapas vivos, una
  reutilización no genera otro pedido. Tras un fallo se purga y reintenta
  con la misma marca. Si vuelve a fallar se devuelve NULL. La separación
  también puede cambiar la tasa de reutilización y los picos de memoria.
- La marca temporal es local al hilo y cubre ambos intentos. No guarda el
  valor anterior para creación anidada. No vi reentrada demostrada.
  **Riesgo concreto** en :462–469, la primera consulta a exact_compression
  escribe un static int sin sincronización. Dos primeras creaciones comunes
  concurrentes podrían producir una carrera de C incluso con la opción
  apagada. No está demostrado que coincidan ni que explique b263. Para
  corregirlo aparte, inicializar una vez antes de publicar el dispositivo
  o usar inicialización sincronizada. No se cambió código en esta revisión.
- **0/1/1/0** sirve como primera comparación del efecto. Reiniciar el
  proceso por pasada, repetir la misma entrada y cámara, dejar compresión
  normal, mismo monitor, misma configuración y mismo tiempo dentro.
  Exigir que ambos controles reproduzcan la falla, que M sea cero en 0
  y positivo en 1, y que aparezca la misma cadena de copia. Comparar primer
  cuadro afectado, inválidos en origen y destino, errores y máximos de
  memoria. Si sólo se arregla con 1, repetir con orden inverso y contar
  éxitos, tamaños vivos, reutilización y fallos de mapa y Modify. Si falla
  con 1 sólo se demuestra que el filtro no basta. Ningún resultado de cuatro
  pasadas mide disponibilidad de marcas ni identifica por sí solo la causa.

## Plan B y criterio para habilitarlo

Se cotejaron log.txt:372–373,385–397 y deko3d-stderr.txt. En el cuadro
1759 hay 0 inválidos en T9 y 36 502 en T14. En el rastro ambas tienen la
misma descripción visible. El fragmento #9299bc36 también escribe T10 y T7.
La huella de 32 bits sólo se conoce al examinar la pasada
(`crates/wgpu-dk/src/rastro_hdr.rs:220`). Una textura atada no garantiza
que el programa la lea. No hay registro del llamador de creación de T14.

1. La ruta de textura renderizable del juego pasa por
   `crates/engine-typed/src/shader/d3d_dx9_textures.rs:197–276`,
   rendered_texture_data_create_surf. El comando en
   `crates/d3d9-stream/src/cmd.rs:403` transporta parámetros D3D y handles.
   No lleva el propósito de copia. En `shader/texture_pool.rs:73–137`
   entry_matches sólo exige igualdad de tipo para 9 y 0x16. Esos tipos
   del motor no tienen relación probada con los números del rastro.
2. `crates/d3d9-wgpu/src/lib.rs:572–589` entrega CreateTexture a
   Device::create_texture. En `device.rs:3045–3069` se traduce el uso a
   destino y se llama a new_texture. En :2856–2865 y :2909–2937 se crea
   un descriptor sin etiqueta semántica. La alternativa copy_for_sampling
   (:4404–4435) crea un auxiliar sin uso de destino y realiza una copia
   directa. No coincide con la pasada de un dibujo. Los auxiliares de
   :8639 y :12111 resuelven multimuestra. No se pudo identificar el
   llamador concreto de T14 a partir de esa captura.
3. `crates/wgpu-dk/src/objetos.rs:401–416,795–845` decide HwCompression
   y crea la imagen antes de notificar a rastro_hdr::creada. En
   `rastro_hdr.rs:47–57,96–125` el número se asigna por orden de registro
   y puntero. El sufijo comp refleja la política solicitada. Ni el número,
   ni el cuadro 1759, ni ser el segundo destino HDR garantizan el rol.
   Cambiar el layout tras reconocer el dibujo arriesga vistas ya creadas y
   contenido previo, especialmente porque la pasada carga el destino.

**Decisión.** No agregar un modo que pueda descomprimir T9 u otro destino.
Sin selector no hay contador ni prueba de selección que validar. Próximo
paso propuesto, correlacionar en un rastro opcional la solicitud del motor
(tipo, llamador, préstamo y devolución), handle y generación D3D, identidad
de la textura wgpu y primer productor. Repetir al salir y volver a entrar.
Sólo si existe una marca exclusiva antes de crearla y se conserva al
reutilizarla, transmitirla explícitamente. Probar T9, copia, otro HDR
idéntico, T10, T7, recreación y cambio de orden. Exigir que sólo cambie
la copia y que el registro cuente creaciones nativas exitosas sin duplicar
al volver a enlazar una vista.

[mem]: https://github.com/devkitPro/deko3d/blob/373bfd43d8b2d805fa2eb7d406dbb823032df958/source/dk_memblock.cpp#L50-L97
[modify]: https://github.com/devkitPro/deko3d/blob/373bfd43d8b2d805fa2eb7d406dbb823032df958/source/dk_memblock.cpp#L132-L142
[kinds]: https://github.com/devkitPro/deko3d/blob/373bfd43d8b2d805fa2eb7d406dbb823032df958/source/maxwell/image_formats.cpp#L26-L132
[dev]: https://github.com/devkitPro/deko3d/blob/373bfd43d8b2d805fa2eb7d406dbb823032df958/source/dk_device.cpp#L85-L98
[image]: https://github.com/devkitPro/deko3d/blob/373bfd43d8b2d805fa2eb7d406dbb823032df958/source/dk_image.cpp#L458-L480
[nx]: https://github.com/switchbrew/libnx/blob/846b36ed45ee65afaafc683edc77cb115b58c689/nx/source/nvidia/address_space.c#L59-L81
[io]: https://github.com/switchbrew/libnx/blob/846b36ed45ee65afaafc683edc77cb115b58c689/nx/source/nvidia/ioctl/nvhost-as-gpu.c#L62-L95
[as]: https://switchbrew.org/wiki/NV_services#NVGPU_AS_IOCTL_MAP_BUFFER_EX
[chars]: https://switchbrew.org/wiki/NV_services#NVGPU_GPU_IOCTL_GET_CHARACTERISTICS
[fb]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/gm20b/fb_gm20b.c#L104-L112
[choose]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/gk20a/mm_gk20a.c#L1789-L1827
[alloc]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/gk20a/mm_gk20a.c#L512-L530
[align]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/gk20a/mm_gk20a.c#L640-L667
[map]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/gk20a/mm_gk20a.c#L2501-L2549
[free]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/gk20a/mm_gk20a.c#L550-L560
[ram]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/gk20a/gr_gk20a.c#L5153-L5156
[ltc]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/gm20b/ltc_gm20b.c#L31-L97
[max]: https://github.com/antmicro/tx2-deep-learning-kit-bsp/blob/2cc8eb0b12be88d5f39717d63605a8a4f47464c7/kernel/nvgpu/drivers/gpu/nvgpu/include/nvgpu/hw/gm20b/hw_ltc_gm20b.h#L157-L160
[nouveau]: https://github.com/torvalds/linux/blob/master/drivers/gpu/drm/nouveau/nvkm/core/memory.c#L55-L121
[vmm]: https://github.com/torvalds/linux/blob/master/drivers/gpu/drm/nouveau/nvkm/subdev/mmu/vmmgf100.c#L273-L302
