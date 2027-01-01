# Codex · Informes de NVRS-NX

Al terminar cada análisis, agregar una entrada arriba con fecha, versión revisada,
evidencia, hipótesis y próximo paso. Registrar también qué se probó y qué falta.
Si cambia una conclusión, dejar la corrección junto al hallazgo original.

## 27/12/2026 · b266 · Qué isla falla y cómo detectar si fue destruida

Rama `local/codex-islas-candado`. Revisión de `490786e63..d77a9e375`,
ampliación diagnóstica `61a26440c`. El informe anterior de protección
experimental conserva el detalle de candados y caminos indirectos.

**Comprobado.** Volví a simbolizar la pila del cierre con la tabla de
símbolos del ELF b266 y límite de memoria virtual. En la integración
simple, `cleanup_dirty_islands` ordenaba la lista. En el comparador
00cb3f90 las instrucciones ELF +47fbc28 y +47fbc2c cargan A+48h y B+48h.
+47fbc30 intenta leer el primer cuerpo de A con W10=0. W9 contenía un
puntero no nulo de B. El otro hilo de personajes estaba liberando un
búfer temporal en 0054a070 desde `update_3d_position`. No vi una segunda
limpieza en ese instante. La captura no reconstruye escrituras previas.

Una isla recién construida tiene tamaño cero y apunta a su almacenamiento
interno (+54h). Quitar un cuerpo reduce el tamaño. El destructor 00d07720
sí pone la dirección de la lista a cero. Ver en `engine-typed/src/havok/`
`island_solver/hkpsimulationisland_dispatch.rs:30–32`,
`island_solver/hkpsimulationisland_record.rs:54–78`,
`constraint_context.rs:1844–1891` y `simulation_operations.rs:217–241`.

**Hipótesis.** Compatible con una isla destruida o en destrucción, también
con un puntero equivocado o memoria sobrescrita. El hecho de tener cero
cuerpos por sí solo no explica el valor nulo. La carrera sigue sin verse.

**Próxima prueba.** Con `NVSW_ISLAS_CHOQUES=1`, buscar en cuelgue.txt
o log.txt «[islas] lista nula». El detector conserva 256 eventos globales
y muestra hasta cinco de esa dirección en orden, con hilo e índice (+22h,
65535 indica fuera de lista). `ListaAnulada` sin posterior `Creada` apunta
a destrucción reciente. `Destruyendo` con índice vigente merece revisar
la baja. Reutilización, eventos desplazados o escrituras concurrentes
impiden concluir sólo por ausencia de eventos. Se intenta escribir antes
de la lectura fallida, sin omitirla. El detector cuesta sincronización y
puede alterar los tiempos. Medir FPS con él apagado. Mantener el ajuste
de animaciones elegido por el usuario.

**Pruebas.** Pasaron las cuatro de `engine-core` filtradas por
`sync_direct::tests` con 3000M, offline. Aviso previo de conversión de
función a entero en `engine-core/src/mem.rs:6722`. Se repitieron el
modelo de inserciones y limpiezas, el análisis sintáctico con rustfmt y
git diff --check. No se compiló engine-typed. Faltan verificación en
Horizon, reproducción, costo y prueba de que el candado corrige la causa.

## 27/12/2026 · Memoria de envíos gráficos tras el cierre de b264

Revisión en `local/codex-islas-candado`, código de memoria de `490786e63`.
Sólo análisis. La asignación fallida de `BufferDk::escribir` identifica el
punto del cierre. Faltan el tamaño pedido y el mayor bloque disponible
(`PROBLEMAS.md`, §6). El registro de `4d6f53350` está en la rama de trabajo
y quedó fuera de la b266 instalada.

**Comprobado.** `crates/d3d9-wgpu/src/device.rs:3458–3523` entrega cuatro
vectores por lote (registros, datos inmediatos, staging y tabla). Si usa
el hilo de envío, mueve su propiedad y luego los devuelve vacíos al pool.
`clear()` conserva la capacidad. El canal local no fija un máximo de bytes
(`:15329–15415`). Esto no prueba crecimiento sin límite en una sesión.

`crates/wgpu-dk/src/objetos.rs:623–633` copia cada escritura a un Vec.
`memoria.rs:15–55,127–159` supera el umbral de 32 MiB **después** de
reservar y encolar. Luego pide un bloque contiguo para todas las escrituras
alineadas a 256 y vuelve a copiar. Los Vec duran hasta después del envío
(`ejecutar.rs:62–76`), el intermedio hasta que termine la GPU
(`nativo.rs:122–142,171–189`). Pueden coexistir capacidad del lote,
copia pendiente e intermedio. Los KiB acumulados en el registro miden
tráfico, no memoria residente.

**Qué optimizar primero.** Medir máximos de bytes pendientes, capacidad de
los cuatro vectores en uso y retenidos en el pool, tamaño del intermedio,
bytes en vuelo y mayor bloque libre. Si domina la retención, limitar por
bytes lo que vuelve al pool. Si domina la copia, transferir propiedad de
los vectores completos a la cola nativa y devolverlos tras copiar al
intermedio. Mantener la copia de slices prestados, el orden de las escrituras
y los recursos vivos hasta su fence. Si falla un bloque contiguo grande,
evaluar intermedios por tramos. Reducir sólo el umbral no evita que falle
el primer `to_vec()`. Sin ahorro medido ni causa de fragmentación confirmada.

## 27/12/2026 · b266 · Protección experimental de la lista de islas

Rama `local/codex-islas-candado`, base `490786e63`. Detector `dc5f05571`,
candado y rastro de limpiezas `9956892b1`. Cambios locales posteriores
a b266. Ambos interruptores empiezan apagados. Rutas relativas a
`crates/engine-typed/src/havok/` salvo indicación.

### Comprobado en las fuentes

- `choques.rs:76–168,185–252`. El detector usa el id de hilo del motor.
  Antes, consultar TLS podía crear un bloque al primer uso
  (`engine-core/src/engine.rs:777`). La limpieza anterior figuraba activa
  también durante las llamadas externas. Ahora se registran por separado
  la llamada completa y los accesos cortos a la lista. Para informar
  «casilla ajena» se exige una operación sola y que no haya entrado otra
  durante la lectura. Incluso otro mundo puede suprimir un aviso. Se
  comprueban capacidad, alineación y mapa antes de seguir punteros de la
  lista. Esto reduce falsas alarmas, sin convertir la lectura en atómica.
- `NVSW_ISLAS_CANDADO=1` usa la sección del propio mundo en +c0h.
  `world_simulation.rs:357–395,1339,1574,1730,2041–2081,2406–2411` (completado en 510317e3b) cubre las
  inserciones, las marcas y la transferencia al unir. La baja de
  `entity_simulation.rs:1882–1907` comparte la sección. La unión transfiere
  y retira bajo una misma toma y destruye después. El constructor permite
  cero si falla la reserva (`hkpworld_l.rs:692–701`). En ese caso se avisa
  una vez y se sigue sin protección. Invalidar esa medición.
- `world_simulation.rs:2085–2199`. Una toma ordena y renumera. Cada
  extracción vuelve a consultar cantidad y base, retira el último, borra
  su índice y lee las marcas. Se suelta antes de compactar acciones,
  activar, desactivar, buscar pareja o unir. Una llamada anidada puede
  vaciar la lista o agregar entradas. No se guarda el puntero al arreglo
  entre vueltas. Las actualizaciones internas de +26h toman la sección
  brevemente (`:1855,1981,2003,2502`). Con ambos interruptores apagados
  se conservan las llamadas y el orden de acceso del juego, incluida la
  toma original en 00cb5480. Quedan consultas de opciones en caché.
- Hay limpieza en la integración simple
  (`simple_contacts/hkpsimulation_simulation_steps.rs:126–130`) y al
  iniciar la alternativa multihilo antes de procesar los trabajos
  (`multi_shape/hkpmultithreadedsimulation_threaded_steps.rs:196–240`,
  `hkpworld_e.rs:549–568`). Son alternativas en `world_queries.rs:3968–3989`.
  Otra entrada limpia dos veces al dormir el mundo
  (`world_queries.rs:3617–3673`). La carga la llama después de 00453550
  (`../forms/components.rs:5533–5559`), ya fuera de su sección
  (`../cell_refs/tes.rs:1352–1382`). Además `lock_step` puede omitirse por
  ajuste (`../game_update/tes_helpers.rs:96–104`). No encontré evidencia
  de dos limpiezas concurrentes del mismo mundo.
- Las listas de activas y dormidas tienen más escritores. Alta simple y
  por lote (`hkpworld_j.rs:255`, `hkpworld_l.rs:192–221`), retirada y
  vaciado (`methods.rs:2027`, `hkpworld_j.rs:410–467`), intercambio
  al borrar, unión, activación, desactivación y partición
  (`world_simulation.rs:1012,1260,1562,1823,1968,2474`). La sección
  nueva sólo protege la lista pendiente y las marcas indicadas.

### Hipótesis y límites

El índice duplicado puede dejar una isla destruida en la lista. Falta
probar que causó el cierre. Tampoco queda protegida la vida de la isla
tras extraerla, ni una decisión de unión entre dos tomas del candado.
Una petición que llegue entre la lectura de `either_marked` y su aplicación
puede quedar desactualizada. No se cambió esa política sin evidencia.

En el recorrido estático desde `bhk_world_update` no encontré toma directa
de 01267b80 en los caminos seguidos. Revisé cargas pendientes, acciones,
paso y retiradas (`world_queries.rs:3859–4012`). La búsqueda por nombres
de función únicos en Havok y colisión no resuelve virtuales, entre ellas
las acciones (`world_object_updates/bhkworld_world.rs:440,462`), la simulación
(`hkpworld_e.rs:245–257`) y avisos. Sí se toma en cambios de movimiento
(`collision_object.rs:382`), transformaciones de armas
(`inertia_vectors.rs:754`) y movimiento directo (`../collision/body.rs:73`).
No demostré una inversión de candados ni su ausencia. El crecimiento aún
puede llamar al asignador mientras mantiene +c0h.

### Verificación y siguiente prueba

`rustfmt --emit stdout` procesó los tres archivos y `git diff --check`
pasó. Sin compilar engine-typed ni ejecutar sus pruebas Rust. Modelo Python
separado de dos inserciones con capacidad libre, cuatro pasos por hilo.
Reprodujo el borrado equivocado y los dos órdenes serializados conservaron
los índices. También se verificaron los 256 valores del byte de marcas y
50.000 operaciones con 3.629 limpiezas anidadas. No mide frecuencia real,
tiempos, fallos de asignación ni sincronización de la consola.

Con autorización futura, mantener el ajuste de animaciones elegido por
el usuario. Comparar detector solo y detector con candado en el mismo
recorrido. Registrar también cierres y bloqueos. Si aparecen limpiezas
simultáneas, investigar la propiedad del paso antes de ampliar la sección.
Repetir sin detector para medir FPS y tirones. No hay prueba de que esto
resuelva los pares nulos de b264.

## 27/12/2026 · b265 · Tercer cierre de pares y revisión de 375918ab0

Rama `local/codex-pares-altas`, base `714c483b8`. Complementa
[CIERRE-B264-PARES](CIERRE-B264-PARES.md). Sólo diagnóstico.
**Se desconoce quién produjo el cero.** No se descartó ningún contacto.

### Comprobado en b264

Volví a simbolizar las tres pilas con el ELF de b264. Las tres pasan por
`run_line → position_player_in_frame → 00453550 → cell_update_3d → bhk_world_update`
y llegan a `collide_entities_broad_phase_continuous`. Es un paso de física
durante el traslado del jugador. Eso no identifica al cuerpo del par.
En la última sesión de `log-pasada2-cierre.txt` el último tramo completo es
`lucky-2` (4492). La orden siguiente en `ruta.txt` es `coc Vault3b`. La
ejecución no llegó a registrar que esa orden volviera.

| Cierre | Operación | Dirección del par | A, B en hexadecimal | Restantes incluido éste |
|---|---|---|---|---|
| 1 | baja | 012087a0 | 0, 0 | 2 |
| 2 | baja | 012087a0 | 0, fba4f597 | 1 |
| 3 | alta | 012077a0 | 0, 0 | 3 |

En el tercero, ELF +1ed34c y +1ed354 leen W8 y W9 desde W28 y W28+4.
Ambos valen cero. +1ed370 falla al leer el byte con signo en A+5 (W10=5),
antes del filtro. W24 cuenta lo que queda. En los otros dos falla A+4
(+212940). `NVSW_COLA_HAVOK=0` en el tercero descarta que activar esa opción
sea necesario para fallar. No vi otro hilo dentro de Havok en esas pilas
capturadas. Una escritura anterior sigue siendo posible.

### De dónde salen A y B (líneas de b265, bajo engine-typed/src/havok)

- `world_simulation.rs:288–300,3540–3581` reúne handles en entidad+24h
  y llama a la virtual +2c. En el EXE la tabla 010cd5cc apunta en ese
  lugar a 00d12b80. `hkp3axissweep.rs:2012–2025,1101–1129` toma id de
  32 bits del handle y usa A = nodo móvil en base (+a0) + 16×id.
  B viene del índice de 16 bits del extremo cruzado. Por eje mueve
  mínimo abajo, máximo y mínimo arriba, en orden X, Y, Z.
- `notify_enter/exit` (:1329,1357) usan en X 00d11c60/00d11d00.
  Si B lleva la marca impar actualizan marcadores. En Y/Z usan
  00d11bc0/00d11c10. X baja escribe por `push_handle_pair` (:169),
  los demás por `component_push_handle_pair` en `entity_simulation.rs:84`.
  Igual que x86, al alcanzar capacidad (máscara 3fffffff) crecen, calculan
  slot en base+8×i, publican tamaño i+1 y escriben primero A y luego B
  desde cada nodo+0c. Publicar antes sólo expone un par incompleto si
  alguien lee simultáneamente. El cero pasa la prueba de valor par.
- Nodo 0 reservado con +0c=0 (:837–854). En `remove_object_batch`
  (:3767–3855, 00d193e0) se copia el nodo de 16 bytes, se pone a cero
  el **índice del handle** (d19641) y se deja un puntero de baja en
  nodo+0c (d19651). Se corrigen los índices de los supervivientes movidos.
  La baja individual (:2188, 00d14600) reindexa al reemplazante y deja
  el índice del retirado. Reusar uno retirado podría seleccionar el
  centinela, otro cuerpo o memoria fuera del rango vivo. Además haría
  falta un cruce que emita un par. El centinela A por sí solo no explica
  B nulo o impar. No hay prueba de tal reuso.
- El cero de :2376 es intencional en `query_single_aabb` (00d14ef0).
  Es un campo vacío para la consulta, nunca un id que se resuelva como
  nodo ni un objeto válido para despachar. Esa consulta no produce estas
  listas por la virtual +2c. El EXE comprueba destino no nulo en d152f7
  antes de escribir el cero y B. Rust presupone almacenamiento válido.

### Memoria y diferencias frente al EXE

- 00d0d3f0 y `world_simulation.rs:671,3540–3684` usan cabeceras de
  altas y bajas en +38h y +28h del marco de 48h. Datos en el router TLS
  (00c85750). Cada reserva redondea por separado a 128 bytes, en orden
  8×C, 8×C, 32×n y 4×n (C de mundo+33c, cajas y handles al final).
  El área principal es [012077a0,012677a0), `world_queries.rs:2845–2894`.
  Las direcciones concuerdan con las primeras posiciones si se empieza
  en la base y C está entre 497 y 512. La separación de 4096 no prueba
  que se haya pisado nada. Ninguna versión comprueba allí el límite al
  avanzar el cursor. Liberar restaura la dirección guardada sin validar
  el propietario. Se sueltan handles y cajas tras la virtual y su desbloqueo,
  luego bajas y altas tras el despacho y desbloqueo de isla.
- Capacidad inicial con bit 31, sin propiedad. `world.rs:118–170`
  (00c90940) solicita 1 o el doble del tamaño, copia 8×tamaño al pasar
  al heap y luego realoja. Sólo libera el bloque propio. El slot puede
  cambiar al crecer. Los auxiliares de lote usan el asignador del router
  (+0c). No encontré solapamiento con tamaños normales y liberación en orden.
  TLS separa cursores en la instalación normal de tareas
  (`world_queries.rs:4442–4490`, `world_object_updates/bhkworld_world.rs:238–279`).
  No demuestra rangos disjuntos en el momento del fallo.
- El EXE inicializa la segunda cabecera después de reservar la primera.
  Rust inicializa ambas antes. Ambos toman el candado condicional +10
  para el barrido y el de isla vía 00c911d0/00c91210 para despachar.
  Mundo+94 es contador. No vi un candado ausente. x86 recarga mundo+58
  tras tomar el primero (d0d610), Rust conserva el puntero para la virtual.
  Ambos recargan al soltarlo.
- En 00d12b80 x86 empieza por máximo X, lee base de nodos antes del
  handle/id (d12c00, d12c11, d12c1d) y recarga marcadores +d8 en cruces X.
  Rust arma mínimos y máximos por eje, lee id antes de base y conserva
  marcadores por objeto. Coinciden desplazamiento lógico 15, mínimo
  enmascarado, excepción ffff del máximo, índices de extremos sin signo,
  pasos de 16 y 8 bytes para nodos y pares. No vi inversión de A y B.
- En bajas x86 lee cantidad, base y dispatcher, Rust en orden inverso.
  En altas **x86 vuelve a leer la cantidad** después de consultar presupuesto
  y registrar perfil (d0d764, d0d7c8). Rust reutiliza `added_size` anterior
  a la virtual +24 del asignador y lee dispatcher antes de base. Si alguien
  acorta la lista entretanto, podría despachar de más. Falta demostrar
  una modificación. En 00cf7080 x86 lee A, byte con signo A+5 y B.
  Rust lee ambos objetos antes del byte. Tras aceptar el filtro ambos
  vuelven a leer el par. En limpieza x86 consulta el asignador aun sin
  crecimiento. Comparación estática de estos caminos, sin prueba exhaustiva.

### Rastro y próxima medición

`375918ab0` cubre el tercer fallo. `world_simulation.rs:3614–3658`
mantiene el contexto de bajas a altas y registra base y cantidad entregadas
si se acepta el presupuesto. `inertia_vectors.rs:3076–3096,211–221`
avisa antes de +5 y al releer antes de +4. Apagado quedan comprobaciones
y la consulta inicial de entorno. No vi cambios en operaciones, lecturas
de objetos adicionales ni copias del rastro apagado. Encendido afecta tiempos.
Sólo informa el primer nulo dentro del rango activo de esta ruta por hilo,
con envío único por proceso, hasta 4096 entradas por lista y 32 eventos recientes.

Repetir el segundo traslado Lucky → Vault3b con `NVSW_RASTRO_PARES=1`,
cola apagada y alternando compresión justa en recorridos idénticos.
Conservar `[pares264]` de `log.txt` o `cuelgue.txt`. Buscar la primera diferencia.

1. Si A ya nace cero en `escrituras +` o `-`, comparar nodoA con base viva,
   id con cantidad de nodos y handle con nodoA+0c. En altas **faltan handle
   e id** aunque `moving` ya los guarda (`rastro_pares.rs:171–208`).
   Para distinguir centinela de índice viejo agregar ambos, base y cantidad
   de nodos al escribir, eje, y correlacionar con la última baja del handle.
2. Si nace sano, seguir slot y base al crecer y al retorno de +2c. Comparar
   antes y después de 00cf7130 por contenido, pues reordena. Su rama grande
   marca cancelaciones con A=0 (cf72dc) y debe compactarlas fuera del
   tamaño vivo. Si recién aparece allí, revisar compactación y alias.
3. Comparar tras 00c911d0, antes de 00cf7080 y al leer. Contrastar cantidad
   de la última copia con `n` despachado. Falta una copia justo al volver
   de bajas y otra tras presupuesto para separar ambas ventanas. Distinguir
   además aviso previo y posterior al filtro. Para probar una pisada registrar
   límite, rango reservado, cursor e hilo al reservar y soltar en cada router.
   Dos rangos vivos superpuestos o un cursor que retrocede sobre una lista
   viva serían evidencia concreta.

### Compresión justa

`wgpu-dk/native/bridge.c:462–494,501–544,899` cambia el tipo de mapeo
C32_2CRA a Generic_16BX2 para bloques comunes, conserva tamaño y punteros
y separa el pool por flags bajo mutex. La marca es local al hilo durante
la creación y reintento. No se conserva un valor anterior ante anidamiento.
Los contadores atómicos cuentan intentos. No vi una escritura directa sobre
Havok. Cambios de tiempos o distribución de memoria son posibles.
`exact_compression` inicializa un entero estático sin sincronización.
Dos primeras llamadas concurrentes implicarían una carrera en C incluso
con la opción en cero. Falta comprobar concurrencia. Conviene inicializar
una vez antes de crear hilos o usar una primitiva de inicialización única.

3/8 con opción activa y 0/3 apagada no establecen causalidad. Sin una
primera escritura incorrecta identificada no propongo parche. Se revisaron
fuentes, instrucciones, registros y ruta. Sin compilación, pruebas en
consola ni cambios de código.

## 26/12/2026 · b264 · Par nulo en las bajas de Havok

Rama `local/codex-cierre-pares`, base `e3036bdda`, diagnóstico `872284ed8`.
Complementa [el informe inicial](CIERRE-B264-PARES.md). No hay causa raíz
demostrada. No se salta ningún par ni se cambia el orden de los contactos.

### Lo comprobado en las dos excepciones

El ELF resuelve qué lado falla. En `nvhost+212920` se lee el primer objeto
en W8 desde la dirección de juego W28. En +212928 se lee el segundo en W9.
En +21293c se suma 4 sólo a W8. La carga de tipo en +212940 falla con W8=4.
El segundo todavía no tiene el ajuste de +212944. En ambos casos el primer
objeto era cero y la posición estaba en `012087a0`. W24 es la cantidad
pendiente, incluida esa posición, no necesariamente el tamaño inicial.

| Serie | Primer objeto | Segundo objeto | Quedaban |
|---|---|---|---:|
| 22:36 | 0 | 0 | 2 |
| 22:56 | 0 | fba4f597 (impar) | 1 |

La dirección está a 4096 bytes del inicio de la pila temporal principal de
Havok, `012077a0` a `012677a0` exclusivo (world_queries.rs:2845,2892–2894).
Repetir esa dirección es compatible con reutilizar el mismo espacio entre
pasos. No demuestra que dos hilos lo compartieran a la vez. Los encabezados
están en el marco de juego, los datos parten del cursor del router TLS
(agents.rs:88, world_simulation.rs:671). Pueden mudarse al heap al crecer.
Un escritor con el mismo cursor, un alias de arreglos o una escritura fuera
de rango podrían pisarlos. No se identificó al escritor en estos registros.

### Orden en la base y en el ejecutable original

1. `collide_internal` (world_simulation.rs:4396–4415) incrementa mundo+94,
   recorre las islas y llama a `00d0d3f0` con export_flag=0. No se ejecuta
   wait_for_flag en esta pila. `00d0c290` cancela eventos de tiempo de
   impacto, no forma la lista de bajas. El incremento es una cuenta, sin
   exclusión mutua propia.
2. Se reservan altas, bajas, cajas y handles. gather_aabbs toma entidad+24
   hexadecimal. Con la tabla `010cd5cc` leída del EXE local, el slot +2c
   lleva a `00d12b80` (update_aabbs_uint32). El +28 lleva a `00d12040`.
   Se sigue handle → índice → nodo de 16 bytes. notify_exit usa `00d11d00`
   para X y `00d11c10` para los demás ejes. Ambos copian los campos +c
   de los nodos (hkp3axissweep.rs:169 y entity_simulation.rs:84).
3. Tras devolver el candado del barrido si existe, se liberan handles y
   cajas. Las bajas siguen reservadas. `00cf7130` (llamada en `00d0d68d`)
   compara el menor tamaño con 32. El camino chico busca coincidencias en
   ambos órdenes. El grande usa un mapa y pone ceros en **altas** antes
   de compactarlas. Ambos copian pares completos al compactar **bajas**
   (transform_and_triangle/hkptypedbroadphasedispatcher_dispatch.rs:4–187).
   Con fuentes válidas, tamaños correctos y listas separadas no generan
   un primer objeto cero en las bajas.
4. El original llama a `00c911d0` en `00d0d74d` (sección en mundo+b8 si
   existe), luego a `00cf70f0` en `00d0d75f`. Lee los tipos en `00cf7107`
   y `00cf710b` antes de llamar al receptor de cada baja. Igual secuencia
   en inertia_vectors.rs:211–224,3094. Los receptores anteriores pueden
   ejecutar código entre pares. Sólo después vienen altas y liberación.

### ¿Puede causarlo NVSW_COLA_HAVOK?

No aparece una escritura directa ni una secuencia normal que vacíe la cola
entre barrido y consumo. En esta ruta world_unlock queda después del bucle
de islas. Al llegar +94 a cero con +9c libre y +8c pendiente, `00c91120`
pone +8c a cero y entra en `00cf7c10`. En el original se toma `00c90490`,
se intercambia la cola, se incrementa +a4, se procesan fusiones y registros.
La operación 22 llama a `00ca8700`. Si encuentra +94 ocupado vuelve a
encolarse con referencia nueva y se suelta la anterior. Si hay hijos, se
entra recursivamente en `00cf82c8` antes del siguiente hermano. Al volver
se decrementa +a4 y se libera en `00cf82f5`.

Con la opción, drain_once comprueba +94/+9c bajo el candado de referencias.
Si ya está bloqueado rearma sin intercambiar. Si se bloquea durante el
vaciado, los hijos quedan primero y append_suffix copia detrás los registros
aún no ejecutados sin volver a tomar referencias. rearm publica en +8c
la suma de los dos tamaños. Se deshace el anidamiento y se reintenta al
desbloquear. Estos registros de 20 bytes son distintos de los pares de 8.
Liberar un objeto no borra por sí solo la dirección ya copiada en un par.

**Hipótesis indirecta.** Una baja diferida que coincida con otro acceso al
mundo podría dejar un handle recogido antes de quitar el cuerpo. Por ejemplo,
remove_object_batch pone a cero el índice en el handle (hkp3axissweep.rs:3850
en la base). Si se leyera después ese índice obsoleto, se elegiría el nodo
centinela con +c cero (:852). Para producir el fallo además debería generarse
una salida y sobrevivir a la compactación. No se ha visto esa secuencia,
ni se ha probado que se solapen las secciones. También cabe una sobrescritura
después del barrido. Todas las pasadas llevaban la opción encendida.

En engine-core entre b263 y b264 real_threads.rs añade sólo una prueba.
real_sync.rs con ESPERAS apagada conserva la espera y los despertares,
aunque con LOCK_STATS se reutiliza una muestra de tiempo. engine.rs y
exe.rs cambian el arranque incluso sin opciones, con una lectura y
validación única. No encontré cambios de escritura de pares ni de TLS
en esos diffs. No se deduce equivalencia temporal. Tampoco hay evidencia
que vincule el parche de phantom_cast_ray o COMPRESION_JUSTA al nulo.

### Cómo medir

`NVSW_RASTRO_PARES=1`, apagado de fábrica. Con permiso y una futura build,
misma ruta Lucky 38/refugio, JUSTA=1 estable, alternar COLA_HAVOK 0/1/1/0
por proceso. Con 0 sigue existiendo el riesgo del cierre recursivo anterior.
Distinguir pilas y contar intentos por condición. Un éxito aislado no decide.

Buscar **[pares264]** en cuelgue.txt y log.txt. Una emisión por proceso ante
el primer nulo consumido en esta ruta, antes de leer el tipo. Incluye hilo,
mundo, cursor, i desde cero, cantidad y objetos exactos. Los valores de
punteros, operaciones y estado van en hexadecimal. Comparar las escrituras
originales con las fotos + y - al volver del barrido, antes y después de
quitar duplicados, tras la espera si aplica y tras el candado. Seguir el
contenido porque la compactación cambia el índice. Si A ya sale nulo,
mirar handle, id y nodo A y cruzar con las bajas recientes. Si aparece
más tarde, acotar al intervalo entre fotos y revisar bases, capacidades
y cursor. El historial conserva las últimas 32 observaciones de varios
hilos. Mundo 0 en las bajas significa que sólo se observó el barrido.
No es una traza completa de cada escritura ni una prueba de causalidad.

Cada copia y lista de escrituras se limita a 4096 pares. Se informa cuántos
se copiaron. Las capturas y la sincronización pueden alterar la carrera.
El rastro intenta escribir antes del cierre, sin garantía de persistencia.
Se revisaron ambos volcados, el ELF, el EXE local, el orden de los puntos de
captura y la sintaxis con rustfmt. git diff --check limpio. La prueba
snapshot_survives_overwrite_and_respects_capacity quedó escrita sin correr.
Sin compilar engine-typed, sin build y sin consola.

## 26/12/2026 · b264 · Copia de pantalla HDR

Rama `local/codex-hdr-plan-b`, revisión `b7fadab1a` sobre `807eff6e8`.
[Informe con fuentes, líneas y protocolo](HDR-PLAN-B.md). El controlador
abierto de GM20B reutiliza las marcas del búfer entre mapas y puede
degradar el tipo al agotarse. Horizon sigue sin confirmar. La comparación
0/1/1/0 sirve para evaluar el filtro. Los contadores miden intentos.
Posible carrera al inicializar exact_compression. Sin cambios en el puente.

Revisados los registros del cuadro 1759 y los caminos de creación.
T14 recibe su número después de elegir la compresión. El mismo programa
dibuja en T10 y T7. Falta una identidad anterior a la reserva y válida al
reutilizar. Por eso no se agregó modo, contador ni pruebas de selección.
Sin compilar ni usar consola. Próximo paso, correlacionar el préstamo
del motor con el handle D3D, la textura y su primer dibujo.

## 26/12/2026 · Lectura única del ejecutable

Rama `local/codex-exe`, cambio `315b7672d`, base `3fc463cac`.
Sin interruptor. Host::start_with y Engine::with_exe preparan una única
instantánea por arranque. La misma validación Steam/GOG precede al filtrado.
Se libera el archivo completo antes de Engine::new. Sólo sobreviven la ruta,
las cuatro secciones y el resultado de leer importaciones. Los errores de
importación se entregan después del mapeo, en el punto de registro. Se
mantienen --check, el orden de las secciones y la elección de página de código.
Riesgo residual si se reemplaza el EXE durante el arranque, se sigue usando
la versión inicial. Comparar arranque completo y pico de memoria en Switch,
porque el trabajo de lectura se desplazó antes de la marca 5a.

Pasaron las 12 pruebas del módulo exe con NV_EXE local, incluida la
comparación de bytes e importaciones y los errores de rechazo. La prueba
opcional de GOG no tuvo un segundo archivo. engine-core, 1291 aprobadas.
En la suite completa fallan dos pruebas de typed/mod.rs, ya presentes en la
base (detalle en la entrada siguiente).
Sin compilar host ni probar el arranque en consola.

## 26/12/2026 · Esperas en eventos y semáforos

Rama `local/codex-esperas`, cambio `9a7c65aad`, base `3fc463cac`.
Idea de mojave-ci `d0d0f3229`. En Switch usar `NVSW_ESPERAS=1` junto
con `NVSW_TIRONES` apuntando al archivo del registro y sin `NV_HITCH_LOG=0`.
Por defecto apagado. real_sync::wait ahora puede sumar la espera del
principal en eventos y semáforos aunque no se active NV_LOCK_STATS.
Las tomas inmediatas y consultas sin espera salen antes de medir.
Las esperas mixtas ya tenían registro en la ruta del kernel.
Mirar «main waited for other threads», cantidad y sitio de la espera
más larga. Incluye preparación y salida de la espera, también los
vencimientos. El reloj y el registro pueden alterar el tiempo observado.

Prueba aislada hitch_sync_objects OK con 0 y 1. Dos vencimientos suman
cero o dos según la opción, y la toma inmediata y el sondeo suman cero.
engine-core en serie con la opción encendida, 1289 aprobadas.
En la suite completa fallan dos pruebas de typed/mod.rs, líneas 1852 y
2227 (families_past_31 y families_after_a_setup). Se repiten en serie
en las dos ramas independientes de EXE y esperas. Al revisar la base se ve una discrepancia.
Las dos pruebas esperan que registrar otra función quite el bit de
toda la familia. En typed/mod.rs, replaced (bloque 32) mantiene
el bit en modo on y desvía sólo la dirección reemplazada. Los valores
observados conservan precisamente los bits 40 y 3 respectivamente.
Verificado después: en la base `3fc463cac` fallan igual, no las causan estas ramas.
Falta verificar el archivo de tirones y el costo en Switch.

## 26/12/2026 · Dibujos de b262 por tipo

Rama `local/codex-dibujos`, cambio `57c792093`, base `3fc463cac`.
Se recalcularon las seis rutas sin perfil. Promedios por pasada en pelea,
criaturas 521/528, cuerpo a cuerpo 693/535 y tiros 836/970. Los humanos
arrancaron en 420 en ambos grupos. En entrada ya difieren (546/546 frente
a 601/611) y en bajas siguen separados (553/526 frente a 669/636).
En pelea son unos 289 extra con armas frente al cuerpo a cuerpo, con mucha
variación. Los totales solos no identifican si son equipo, luces o efectos.

`NVSW_TIPOS_DIBUJO=1` al crear Device. Por defecto apagado. En stderr,
`[tipos]` cada 60 presentaciones junto al contador de execute_draw.
Dividir por 60. Cada dibujo entra una vez en sin o indices según declare
BLENDINDICES. Índice del casillero = 1 si hay prueba alfa + 2 si hay mezcla
+ 4 si además el destino es ONE. Las posiciones 4 y 5 quedan vacías.
Top muestra los seis pares de shaders más frecuentes, (cantidad, (VS, PS))
en hexadecimal, cantidad incluida. Identificar cambios de shader entre
ventanas de pelea completas. No confundir índices con NPC, ni destino ONE
con un disparo. El top puede dejar fuera pares raros.
Repetir las tres rutas y cruzar con tiempos GPU. El contador mide dibujos
D3D9, no tiempo por pase. La tabla y la escritura pueden afectar la medición.
No se cambió la imagen. En PC pasaron 396 pruebas de d3d9-wgpu, una omitida.
Se corrigió el recuento esperado en el test de las 16 combinaciones.
Falta medir en consola y atribuir los dibujos extra.

## 26/12/2026 · Datos de la pelea grande, b253

Rama `local/codex-datos`, informe `f0dd6cc7b`, base `3fc463cac`.
[Cinco candidatos](DATOS-PELEA.md) con lectores, escritores y riesgos.
Se recalcularon 31 090 muestras y 475 cuadros. La familia solver suma
unos 12,16 ms/cuadro propios. Falta aislar el costo de memoria.
Sólo informe, sin interruptor nuevo. Antes de cambiar código medir
`NVSW_INTEGRA_LOCAL`, `NVSW_CUERPOS_FILA` y `NVSW_PRODUCTO_TRI` por separado.
Riesgo principal al copiar datos, usar velocidades o contactos desactualizados.

## 26/12/2026 · Mojave Conservation Initiative (MCI)

[Phase](https://github.com/phase-1ne/mojave-ci/tree/6bc608f9394299bc875b24db678843c01c510db9)
continúa nv-rs. Comparados 174 commits desde la revisión b4d2d8fff hasta
6bc608f93 en una copia temporal. Port de referencia d2f48a230. Sólo lectura
y documentación. Sin integrar, compilar ni medir en consola.

- **Primero, esperas.** d0d0f3229 registra eventos y semáforos del
  principal en el diagnóstico de tirones. Contrastar con la espera de IA
  y la de presentación por cuadro. Medir con hilos reales y distinguir
  espera de trabajo propio. 13a7a021b separa estadísticas de entrada ya
  presentes en nuestro frame_log.rs. No supone una reducción de latencia.
- **Pruebas.** b75a2611e y f08ca3db4 graban entradas, reloj y respuestas
  de consultas GPU. En PC sirven de modelo para encontrar la primera
  divergencia con hilos por turnos. En Switch conservar las rutas y medir
  FPS con hilos reales. Comparar antes del primer impacto y luego usar
  varias pasadas. No asumir que repetir controles reproduce toda la pelea.
- **Havok.** 97cd897a7 y e9e1a8557 corrigen redondeos en rayos al borde
  de una división MOPP y de cajas cuantizadas. El port conserva las
  expresiones anteriores. Probar rayos en el límite y a ambos lados,
  candidatos y orden de impactos, respetando x87 y la lectura vectorial
  local. Es corrección de colisiones. No hay cambio en solver.rs,
  agents.rs, packfile_agents ni shared_step.rs en el intervalo.
- **Independencia del EXE.** host/src/lib.rs:121,145 aún llama a
  Engine::with_exe (engine-core/src/engine.rs:651–655). La migración de
  objetos a memoria nativa de typed/moved.rs ya existe en el port.
  La separación de módulos y sus pruebas sirve de referencia.
- **Evitar una sustitución completa.** MCI prioriza el juego base,
  modifica la integración de extensores y retira arreglos (4af2d5c12).
  Conservar deko3d, soporte de mods y NV_SCRIPTS_AFTER_AI_TASKS.
  Usar como referencia según las reglas del proyecto.

## 26/12/2026 · Dependencia del EXE y orden del arranque

Lectura de la rama de integración hasta `d2f48a230`. El camino revisado
de carga en host y engine-core sigue igual que en b262. Proyecto separado
NVRS-Native en `08dbf66`. No se modificó ninguno de los dos motores.

**Qué usa.** `nvswitch/src/bin/nvhost.rs:2238` entra por
`host/src/lib.rs:251`. Las funciones traducidas corren en Rust.
`engine-core/src/exe.rs:23,222,251` comprueba la versión y mapea
`.rdata`, `.data`, `.tls` y `CONST` (2.694.604 bytes de tamaño virtual
total). Incluyen cadenas, constantes, tablas de métodos, globales y
estado inicial de hilo. `engine.rs:685,746` usa además las importaciones
para conectar direcciones con funciones de plataforma y fija el directorio.
La comprobación del perfil GOG incluye la sección de código, que no se ejecuta.

**Por qué no basta con Engine::new.** `static_init.rs:34,578` recorre
dos listas en la memoria del juego. La tabla Rust describe qué hacer
con muchas entradas, pero no sustituye su orden ni todos sus datos.
El arranque b262 informa 50.324 funciones traducidas y 17.736 inicializadores
(16.936 por tabla, 798 por dirección, 2 por plataforma, ninguno omitido).
Es una cuenta del arranque, no una prueba de independencia del archivo.

**Cambio útil en el port.** En Horizon hay tres lecturas completas en
`verify`, `map_data_sections` y `Engine::with_exe`. Cada análisis de
secciones también copia los bytes a vectores (`exe.rs:104–116`).
En 12 registros de las tres series del refugio b262 el intervalo 5b–5d
dio 1,4–1,7 s, mediana 1,5 s. Incluye mapear y registrar, excluye la
primera verificación. No es el ahorro esperado. Probar una sola lectura,
validar una vez y conservar únicamente las cuatro secciones necesarias
y la lista de importaciones hasta instalar ambas. Liberar el archivo antes
de crear el motor para limitar el pico de RAM. Conservar los errores de
versión, los perfiles admitidos, directorio y orden. Comparar arranque en
frío, RAM máxima, importaciones e inicializadores. Otra simplificación
es compartir el recorrido de inicializadores con un aviso de progreso
para Switch en lugar de duplicarlo en `host/src/lib.rs:940`.

**Independencia real.** Separar el lector de archivo del consumidor de
datos. Inventariar por subsistema las lecturas previas a la primera escritura,
incluidas las de memoria directa, con trazas de arranque, carga, juego,
mods y guardado en pruebas aisladas. Las trazas dan cobertura parcial.
Migrar por familias a estructuras y tablas propias, comprobar cada familia
contra el arranque de referencia y detectar accesos residuales. No cambiar
direcciones globalmente ni distribuir secciones, volcados o tablas del juego.
Una caché generada desde el EXE seguiría dependiendo del original.

**Proyecto separado.** NVRS-Native 004 lee estáticos de dos celdas desde
ESM/BSA y dibuja tres vistas en PC sin EXE. Siguen materiales y texturas
(005) y cámara (006). Aún faltan simulación, actores, guiones, guardado y
compatibilidad con mods. Para FPS del port actual importa agrupar datos
de uso frecuente y reducir trabajo por cuadro. Reordenar archivos o
ahorrar lecturas del arranque por sí solo no acelera una pelea.

## 26/12/2026 · Humanos, criaturas e IA

El usuario observa más costo con humanos. La ruta existente mezcla bandidos
y necrófagos (4+4 u 8+8) y prueba aparte seis hormigas. Cambian cantidad,
posición y ataques. En el hilo 32 de b253, `sequence_3` incluye el paso de
Havok (55,56 %), movimiento (3,81 %) y detección (~2,2 %). El nombre del
hilo no mide por sí mismo decisiones de IA. El 31 también procesa combate.

Para separar causas, comparar ocho criaturas cuerpo a cuerpo, ocho humanos
cuerpo a cuerpo y ocho humanos armados a distancia en la misma zona,
contra el jugador, con igual cámara, distancia y duración. Medir desde
antes de entrar en combate hasta la primera muerte y separar las bajas.
Comparar tiempo por cuadro en decisiones y rutas, animación, Havok,
impactos y GPU. Falta la comparación controlada. Sin consola.

## 26/12/2026 · [Peleas grandes, 20 pasadas](PELEAS-CODEX.md)

En las cinco pasadas de b261 con CSV, los segundos 6–14 de tiros
tardaron más que los últimos seis. Medianas de 100 y 77 ms por cuadro.
Los pares aumentan en las muestras finales. Falta medir el costo por tipo.
El perfil b253 mezcla oleadas. En el hilo 32 el tipo 4 de los agentes de
triángulos dedica 7,16 % a una llamada incluidos sus cálculos. El ELF b262
conserva una reserva dinámica para cuatro filas de geometría. Prioridad
a perfilar la pelea de 16 en b262 y probar arreglos fijos. Sólo análisis
local, sin cambios al motor ni consola.

## 26/12/2026 · Qué copia puede propagar la imagen rota de b262

**Corrección de la entrada anterior.** En el refugio hubo fallas en las
cuatro pasadas de la comparación con `DKP_BARRIER=full`. En las pasadas
2 y 3 de limpieza, la textura HDR nueva salió de un bloque nuevo y en cero.
Baja la prioridad de cambiar la reutilización en el puente.

**Registros.** En el primer aviso HDR de 1280×720 de cada pasada, la serie
de limpieza mostró dos lecturas con iguales cantidades de píxeles no finitos
(6844, 7349, 6787 y 6761 por par). En la serie de barreras pasó en las dos
últimas (7217 y 7439). En los seis pares también coinciden los puntos
brillantes y el máximo. En las primeras dos de barreras apareció una sola
línea de ese tamaño (36024 y 36199). Los totales no indican coordenadas.

**Qué identifica el código.** En `crates/d3d9-wgpu/src/bright.rs:279–292`
el monitor evita repetir un ID por cuadro. En `judge` guarda el ID pero no lo
imprime. Los pares dicen `drawn into, then left` (`device.rs:3752`).
Son dos ID distintos observados al dejar el destino de dibujo. Ninguna de
esas lecturas está marcada como destino de StretchRect. El monitor sólo
toma la primera lectura de cada ID y no reconstruye su historial.

- `device.rs:8564–8655` usa copia directa para profundidad. Para color
  de una muestra, StretchRect llama a `blit_into` y dibuja un triángulo
  (`8542`). La ruta de varias muestras puede resolver primero.
- `copy_for_sampling` (`4401–4432`) copia cuando un dibujo lee su propio
  destino. Crea el auxiliar de color con `target=false`. Por
  `texture_usage` (2853) y `wgpu-dk/src/objetos.rs:741` ese auxiliar
  no lleva compresión de render. También existen copias directas en
  `update_texture` y `get_render_target_data` (11755 y 12211).
- Las copias directas pasan por `wgpu-dk/src/ejecutar.rs:272` y
  `native/bridge.c:2232`. ReNuT Ultimate (5c5e409a) usa la misma llamada
  en `plume_deko3d_commands.cpp:2205,2389`. Su copia regional además acota
  el rectángulo a las dos imágenes. En deko3d 0.5.0 `dkCmdBufCopyImage`
  usa `BlitCopyEngine` (`dk_image.cpp:506–548`). La comprobación
  `m_blockW > 1` ahí se refiere a formatos de bloques, no a la compresión
  de color por hardware. ReNuT también permite comparar copia directa
  con un dibujo de pantalla completa (`gpu/render/fxaa.cpp:431–452`).
  Sólo interesa la técnica de copia.

**Conclusión y próximo paso.** Falta demostrar que hubo una copia directa
entre ambos destinos comprimidos. También podrían compartir una entrada
dañada. Antes de reemplazar el copiador, registrar en los cuadros
observados el ID que ya tiene el monitor, los ID de origen y destino
de copias y dibujos HDR, su orden y la compresión efectiva. Si aparece
una copia directa, comparar el origen antes y el destino después de ella.
Si ambos ya estaban dañados, seguir el primer dibujo que los alimenta.
Sólo lectura de código y ocho registros, sin compilar ni usar la consola.

## 26/12/2026 · Refugio en b262, ReNuT y deko3d

**Medido.** En las cuatro pasadas del refugio con compresión, el contador
HDR detectó inválidos incluso con limpieza. Últimos totales de barreras
en los registros de b262, en orden de pasada, 55.558 / 56.233 / 58.429 /
58.523. Cero ligeras en todas. El cierre de carga de b261 tiene otra traza,
en Havok. No hay evidencia que lo atribuya a deko3d.

**Corrección al orden de prueba del informe de imagen rota.** En b262
(`eb1a01e73`), `DKP_BARRIER=full` sería redundante en esas condiciones.
Con `NVSW_BARRERA_LIGERA=0`, `wgpu-dk/src/ejecutar.rs:175–178,222–225`
incluye L2. `native/bridge.c:1364–1376` ya elige Full y el final también
la fuerza. Ese ajuste sólo cambia la intensidad de una barrera solicitada.
ReNuT Ultimate (`5c5e409a`, `gpu/render/textures.cpp:3222`) espera también
al salir de copia. En nuestro puente `copied` fuerza Full en la próxima
barrera, pero la decisión de pedirla depende de los accesos registrados.

**Pista para probar.** ReNuT guarda imágenes por formato, dimensiones,
muestras, niveles, flags y teselas, y separa las pendientes de la GPU
(`plume_deko3d.cpp:818–825,2399–2431`). Nuestro `make_memory_from`
(`bridge.c:460–478,854–861`) compara tamaño alineado y flags del bloque.
deko3d 0.5.0 elige el tipo de memoria en `dk_image.cpp:453–456,496`
y para tipos especiales remapea en `MemBlock::getGpuAddrForImage`.
Esto permite investigar cambios de tipo al reutilizar un bloque. No
demuestra corrupción ni un defecto de la biblioteca.

**Siguiente prueba con permiso.** En b262, mismo recorrido, compresión
activa y monitor HDR encendido, comparar sin ajuste / `NV_B_BARRERAS=todas`
/ todas / sin ajuste. La clave está en el ELF y `riesgos.rs:85–93`.
Verificar que aumenten las barreras y comparar los inválidos por cuadro.
Agrega barreras entre comandos de las listas, no entre dibujos del mismo
pase. Si mejora, localizar la transición omitida y controlar el efecto
del cambio de tiempos. Si persiste, aislar la reutilización entre formatos
con una clave de imagen como la de ReNuT. Sólo revisión local, sin consola.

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

### Agregado después de la revisión (26/12, 23:36)

- Hubo un tercer cierre con COLA_HAVOK=0, en las **altas** (`00cf7080`, `inertia_vectors.rs:3076`), con el primer objeto nulo. La hipótesis indirecta sobre la cola no lo explica por sí sola.
- El rastro cubre ahora las altas: foto `antes 00cf7080`, comprobación antes de leer el par y `escrituras + [i,slot,nodoA,nodoB,A,B]`.
- La medición cambia: COLA_HAVOK=0 fija y alternar JUSTA, porque los tres cierres fueron con JUSTA=1. Reemplaza la alternancia de COLA_HAVOK de arriba.
- `rastro_pares.rs` compila aislado y su prueba pasa. El resto lo dirá el CI de la b265.

## 27/12/2026 · Control b266 en consola

Medido en codex-b266-control-ohwcsfot. Una pasada por ruta desde la partida 17, salida aislada, sin mods, tareas de escena apagadas, COMPRESION_JUSTA y RASTRO_PARES activos. Configuración efectiva en entorno-medicion.txt de cada ruta. Sin cierres ni avisos [pares264]. Mínimo libre 846 MiB, máximo del chip 48,1 °C. HOME libre tras cada prueba, entorno e INI verificados, mismo hash de la partida 17 y mismos nombres y tamaños de las 77 partidas.

| Ocho enemigos, 30 s | FPS antes / pelea / bajas | Dibujos por cuadro en pelea | p95 / peor en ms |
|---|---|---|---|
| Humanos armados | 24,33 / 16,61 / 21,68 | 848 | 74 / 116 |
| Necrófagos | 23,94 / 19,47 / 22,44 | 548 | 56,6 / 90 |

Corrección tras cruzar con ruta.csv. El bloque que termina en 2404 mezcla entrada y pelea. En bloques completos la mediana de envío de cola es 12,2 ms con humanos y 4,5 ms con criaturas. Posición inicial ligeramente distinta. La prueba no aísla IA ni representa la pelea de 16.

HDR activo con monitor desde el salón, dos visitas desde Lucky 38 a Vault3b. Quieto 17,02 y 15,35 FPS, giro 20,97 y 19,74. Los cinco informes suman 612 cuadros de toda la sesión sin valores no finitos ni puntos brillantes aislados. Saltos de la textura 4×4 en 2097 tras el primer viaje al refugio y 3329 después de terminar la ruta. En ambos siguieron ocho muestras limpias. Sin comprobación visual. Falta sesión larga y comprobar el diagnóstico de islas, ausente de b266.

### 27/12 · Alinear los bloques de combate

Rama local/codex-islas-candado, 27ecbd2e3. Ejecutar `python3 -B switch/scripts/perf/tipos_pelea.py CARPETA` donde están ruta.csv, perf.txt y deko3d-stderr.txt. Sin cambios en el motor.

**Medido en b266.** Una sola alineación compatible con los totales de dibujos y el redondeo a una decimal de perf.txt. Humanos, bloques de 120 cuadros que terminan en 2524, 2644 y 2764. Criaturas, esos tres y 2884. Medianas respectivas en ms por cuadro, duración 59,4 y 51,55, sync 38,5 y 42,9, espera del principal en present 4,8 y 20,15. Las esperas de los hilos se solapan. Los 7,7 ms de diferencia de envío no son ahorro garantizado.

**Leído.** device.rs en d3d9-wgpu, líneas 7187 y 12569, cuenta cada dibujo y cierra la ventana al presentar. En 12646 informa QueueSubmitNs. submit_in_parts mide queue.submit en 15141. En wgpu-dk/src/objetos.rs, 521, submit recoge las listas, cuenta estadísticas y llama a ejecutar::enviar. Falta distinguir el costo por comandos del tiempo de espera dentro de ese envío.

**Pruebas.** Cinco pruebas Python correctas. Las dos rutas b266 se alinean con perf real, también con ventanas simuladas de 60 cuadros para los 60 desfases. De seis rutas antiguas b262 sin contador, tres no permiten una alineación con tres bloques completos y se excluyen. El cruce presupone una presentación por muestra. Rechaza coincidencias múltiples o inconsistentes.

**Pendiente.** Con permiso, repetir las tres peleas con NVSW_TIPOS_DIBUJO=1. El contador ya está en la b266. Confirmar registro real y comparar categorías y pares de shaders. Los seis pares de cada ventana dan mínimos por shader. BLENDINDICES no identifica por sí solo personajes. Medir FPS aparte sin contador. Para b267 sigue pendiente validar el detector de islas antes de atribuir el cierre a una carrera.

### 27/12 · Primera tanda con NVSW_TIPOS_DIBUJO=1 en b266

Rama local/codex-islas-candado. El primer guion se detuvo después de restaurar porque buscaba el contador en deko3d-stderr.txt. Los 58 registros estaban en log.txt. Corregido el lector en 759900884, seis pruebas Python correctas. Tiroteo en codex-b266-tipos-hvsat6wk y las otras dos rutas en codex-b266-tipos-l1a_xdti. Sin repetir el tiroteo.

**Medido.** Ocho enemigos durante 30 s, una pasada de cada tipo con contador, sin mods y con animaciones en tareas apagadas. FPS y dibujos de toda la pelea. Resto de columnas sólo en ventanas completas de 60 cuadros para tipos y 120 para envío (mediana en ms). ONE incluye prueba alfa con y sin BLENDINDICES. Las dos categorías se superponen.

| Pelea | FPS | Dibujos | Cuadros clasificados | Dibujos en esas ventanas por cuadro | Destino ONE con mezcla | BLENDINDICES | Envío |
|---|---:|---:|---:|---:|---:|---:|---:|
| Armas de fuego | 16,15 | 836,4 | 420/485 | 849,57 | 135,09 | 262,01 | 10,6 |
| Cuerpo a cuerpo | 18,04 | 639,0 | 480/542 | 631,09 | 39,33 | 194,35 | 5,7 |
| Criaturas | 19,83 | 562,5 | 540/595 | 562,45 | 10,13 | 166,18 | 4,55 |

**Lectura.** De los 218,5 dibujos extra entre humanos en las ventanas clasificadas, 95,8 llevan mezcla con destino ONE. En las primeras cuatro ventanas del tiroteo son 178, 232, 169 y 195 por cuadro, contra 61, 47, 50 y 36 en cuerpo a cuerpo. Las posiciones finales difieren. ONE identifica un factor de mezcla, sin identificar operación, luz o efecto. No se midió IA ni tiempo de GPU por material. Los tiempos de envío no se suman a la espera de GPU para estimar ganancias.

**Siguiente.** Seguir la creación de pasadas con mezcla en el render nativo y cruzar origen, operación de mezcla y shaders con los cambios de estado de wgpu-dk. Evitar quitar dibujos. Comparar sin contador para validar cualquier mejora.

Tres cierres normales, sin aviso de pares. HOME libre, 82 %, mismo entorno, mismos INI y partida 17 por hash, 77 partidas con iguales nombres y tamaños. Sin instalación.

### 27/12 · Mezcla y búsquedas de texturas, después de b266

Rama local/codex-islas-candado. Ambos cambios apagados y sin integrar. No están en la consola.

**Leído.** engine-typed/src/draw/extract.rs (put, 572) guarda el tipo de pasada como u16, con cero si desborda. En d3d9-wgpu, device/native_scene.rs (execute_native_scene) entrega la plantilla a execute_draw. La ruta normal del mismo método puede incluir capturas iniciales. state.rs (component) corrige ambos factores para fuentes 12 y 13. Min y Max ignoran factores. Por eso el conteo previo de destino ONE no demuestra luz aditiva. device.rs (stage_group y sampler_layout_regs) separa registros, texturas de píxel y texturas de vértice. El puente nativo ya compara estados en bridge.c (dkp_bind, 1973). No repetir esa caché.

**8a2a011ef.** NVSW_MEZCLA=1 incluye el contador de tipos. Cada 60 presentaciones buscar [mezcla] en log.txt junto a [tipos]. one es la suma de los casilleros 6 y 7 de las dos filas. nativas cuenta los dibujos con pasada de plantilla identificada. add_one usa la operación efectiva Add con destino One para color. Los seis grupos más frecuentes aparecen como cantidad x [pasada hexadecimal o guion si se desconoce, fuente D3D9 decimal, operación decimal, VS y PS hexadecimales]. Cero es un código y se distingue del guion. La clave de shader de D3D9 es distinta del resumen del WGSL de tiempos.rs. Sin identificar material hasta medir. Contrastar ventanas completas con tipos_pelea.py. El registro puede alterar tiempos.

**2c014f28b.** NVSW_GRUPO_TEXTURAS=1. En wgpu-dk, objetos.rs (create_bind_group) y shaders.rs (ranuras) preparan dos máscaras de bindings de 0 a 31. En dibujo.rs (Estado::preparar) la intersección no vacía equivale a encontrar al menos una entrada cuyo único efecto es marcar texturas_sucias. Se evita la búsqueda binaria por entrada. Con buffers, imágenes de almacenamiento en la disposición, duplicados, índices fuera de rango o sin coincidencias se conserva el recorrido. Estado::texturas sigue resolviendo y enviando los mismos descriptores. Sin reordenar ni quitar dibujos. Costo incluso apagado de un u32 por grupo y ocho por disposición antes de alineación y una comprobación por grupo sucio. Ahorro de CPU desconocido, posiblemente pequeño si domina la espera de GPU.

**PC.** d3d9-wgpu 397 correctas, cost_at_2560x1440 omitida. wgpu-dk 21 correctas con 0 y con 1, incluida máscara de disposición. El modelo comparó 65.536 pares de subconjuntos de ocho bindings y casos de borde. Sin compilar engine-typed ni el camino exclusivo de Horizon de dibujo.rs.

**Pendiente con permiso.** En una build posterior, separar diagnóstico de rendimiento. Primero comparar mezcla en las tres rutas. Para rendimiento sin contadores alternar GRUPO_TEXTURAS 0/1/1/0 en el tiroteo. Comparar envío de cola, sync, p95, FPS y dibujos en ventanas de pelea. Verificar materiales, destellos y HUD en capturas equivalentes. Si hay diferencias visuales o no mejora repetible, dejar apagado. No atribuir a esta opción los cierres de física investigados aparte.

### 27/12 · Revisión previa a b267 en local/codex-islas-candado

**Corrección 510317e3b.** La revisión anterior omitió una inserción. En world_simulation.rs, set_rigid_body_motion_type (00cb6f70, línea 2618) al pasar a fijo puede llamar a move_fixed_actions (00cb5dd0). Si sólo la entidad o cuerpos fijos usan la acción, marcaba la isla sin tomar la sección, incluso con NVSW_ISLAS_CANDADO=1. Ahora se protege la actualización final de +25h y la inserción (2406–2411) igual que en take_fixed_island_actions. Se conserva el orden con el interruptor apagado. Las llamadas virtuales, la referencia y 00d07130 siguen fuera. No se serializa toda la vida del objeto.

**Verificado localmente.** La rama incluye 490786e63 y el diagnóstico previo de memoria 4d6f53350. Sin integrar nada. Revisión textual de las seis llamadas directas a mark_island_dirty. Cinco usan with_dirty_list y 00cb5480 delega en 00cb5420 con el interruptor, conservando su sección original cuando se apaga. El control detectó la omisión en la revisión anterior. En switch/scripts/perf, `python3 -B -m unittest prueba_islas test_tipos_pelea` dio 10 correctas. El modelo sin crecimiento conserva dos islas con índice duplicado en 8 de 70 intercalados, en ninguno de los dos órdenes serializados. No es una probabilidad de fallo en consola. git diff --check y análisis de sintaxis de 18 archivos Rust con la edición declarada correctos. No se compiló engine-typed ni el NRO.

**Sin demostrar.** La b266 carece del candado experimental. Se desconoce si 00cb5dd0 corrió durante el cierre. En hkpsimulationisland_group.rs (00d07130, líneas 13–27) la búsqueda de una acción ausente dejaría índice −1 y escribiría antes del arreglo. No se observó esa condición, ni se cambió la retirada. Sigue pendiente verificar la vida de la isla, el orden de candados y el costo real.

**Orden de validación si se autoriza.** Mantener animaciones en tareas apagadas. Revisar primero el arranque con las opciones nuevas apagadas. En la escena del cierre comparar detector solo y detector con candado. Verificar que el detector arrancó y buscar casillas ajenas, limpiezas simultáneas e historial. Sin +c0 válido no cuenta como pasada protegida. Medir FPS sin detectores y con un solo cambio cada vez. Separar NVSW_MEZCLA de NVSW_GRUPO_TEXTURAS. La versión del código sigue en 266 hasta preparar la compilación autorizada.

### 27/12 · Integración local de b267

La rama local/switch-phase-b222 avanzó de 490786e63 a 623d5a5c2 sin conflictos. Se actualizó PARCHE a 267. Incluye el diagnóstico de memoria anterior y las cuatro opciones experimentales apagadas. La b266 sigue instalada y b257 sigue publicada. La causa del cierre de física sigue abierta. El orden de prueba está en README.md. No se modificó el workflow.

## b269 · Preparación y pendientes del 28/12

Base b268, con el arreglo de memoria de GPU. La revisión de b268 incluyó
exterior, Lucky 38, Vault 3, combate y bajas. b269 conserva el ajuste de
animaciones del usuario. Sin cambios en el workflow ni en la calidad inicial.

- En Gráficos, subir desde Perfil para elegir Idioma / Language. Se guarda
  en menu-language.txt. Comprobar ambas direcciones, reabrir y reiniciar.
- Debug añade Descubrir todo el mapa sin sobrescribir listas anteriores.
  El comando tmm 1 1 0 incluye marcadores ocultos y viaje rápido. Probar
  sólo en sesión aislada sin guardar.
- Revisar OFF, 0.5, 0.7 y 1.0 de oclusión ambiental al cambiar de cuadro.
- NVSW_SELECCION_C0=1 activa el lector experimental de matrices. Por defecto
  apagado. Calentar ambos modos y comparar 0/1/1/0 con cámara estable,
  manos, caras, equipo y cuerpos caídos. Medir tiempos GPU, FPS y p95.

En PC pasaron 199 pruebas de biblioteca del render, una integración de menú,
seis pruebas de iluminación de plataforma y la integración del cambio de luces.
La selección de matrices coincidió con las seis referencias de los tres
programas de vértices en ambos modos. Falta validación en consola.

### Pendientes para después de solicitar b269

1. Estudiar si se puede cambiar la calidad de texturas sin reiniciar.
   Seguir la carga de mipmaps, la caché y la vida de las vistas en uso.
   Medir el pico al coexistir las dos versiones, la liberación y los tirones.
   Conservar la textura previa si la nueva no entra en memoria.
2. Revisar qué otros ajustes pueden aplicarse entre cuadros o al recargar
   una zona. Empezar por distancia del pasto, sombras de personajes y filtros.
   Identificar qué recursos necesitan recrearse y qué necesita reinicio.
3. Evaluar cada opción por separado antes de cambiar el menú o los valores
   por defecto. Mantener las animaciones en tareas apagadas en las pruebas.

### Seguimiento de b269

Push de la rama de prueba autorizado y verificado en `dc3ed0e12`.
[CI 52275798685](https://github.com/Lau5555/NewVegas-nx/actions/runs/52275798685)
solicitado el 28/12, 07:27 ART con el SHA completo, jobs=1 y uam=renut.
Trabajo nro en ejecución al consultar. Pendiente confirmar el resultado.
No se cambió la rama principal ni se instaló el NRO.

## b269 · Instalación y prueba en Switch del 28/12

CI 52275798685 completado sobre dc3ed0e12. ZIP, ELF y NRO verificados.
Ruta B leída de vuelta y comparada byte por byte, SHA-256 del NRO
`2cb4ae7d79e29fa30c2b9f2e55dc8acb3b2422192f676ebaa86afadf0b8a5eb4`.
Respaldo b268 verificado. No se cambió la ruta principal.

**Primera sesión.** Versión 0.269 en el registro. Carga de exterior con
NV_SAVE_OUT aislado. Español → inglés → español sin reiniciar, cuatro pestañas
en inglés, lista de mods visible, idioma guardado en es y comprobado al
reabrir. La lista Debug anterior mostró la acción nueva sin cambiar el
archivo. El registro confirmó una ejecución de tmm 1 1 0. Se vieron marcadores
en dos áreas del mapa. No se viajó ni se verificó cada lugar ni se guardó.
Oclusión OFF → 0.5 → 0.7 → 1.0 → OFF. Registro de ON y OFF en Present,
la escena nocturna se oscureció por pasos con el panel encima. Repetir de
día para revisar matices. Se salió desde HOME sin guardar cambios gráficos.

**Segunda sesión.** Selección C0 y canales en vista activos sólo en la
medición, con tiempos GPU y contadores de física. Aparecen los tres tamaños
esperados de los VS experimentales. Ruta completa de 3624 cuadros.

| Tramo | FPS | p95 ms | Peor ms | Dibujos/cuadro |
|---|---:|---:|---:|---:|
| Lucky 38 | 27,96 | 41,1 | 45,0 | 2310 |
| Refugio 3 | 23,02 | 55,0 | 112,0 | 1104 |
| Exterior | 25,78 | 44,3 | 113,6 | 1183 |
| Pelea, 16 solicitados | 17,57 | 75,4 | 148,9 | 1518 |
| Caída | 18,35 | 73,6 | 142,8 | 1537 |
| Tras las bajas | 19,96 | 56,8 | 112,4 | 1529 |

Sin rotura HDR evidente en las capturas del refugio. La GPU se estima en
52,3 ms por cuadro de pelea. Sin comparación 0/1/1/0 aún. No atribuir a C0
una mejora. El monitor de PC terminó con 143 durante la ruta y se reanudó
sobre la misma sesión. Faltan capturas en ese intervalo, el CSV del juego
está completo. HOME virtual no respondió al primer cierre. Tras abrir el
panel con el mando virtual funcionó HOME, X y confirmación normal.

Sin nuevos cierres en ambas sesiones. El pánico al arrancar corresponde a
la prueba interna de desenrollado. Verificados INI, autoguardados, listado
de partidas y entorno restaurado. La Switch quedó en HOME libre al 68 %.
Se conserva la carpeta aislada de prueba y menu-language.txt en español.

### Publicación de prueba b269 (28/12)

GitHub switch-b269 apunta a dc3ed0e12. NRO sin PGO idéntico al probado por SHA-256. Notas ES y EN. NVSW_CANALES_VISTA=1 opcional por la comparativa de b268. Falta aislar su efecto en b269 y probar sesiones largas. Sigue b257 como recomendada para jugar.

### Próxima actualización después de b269 · Controles y acabado

Pedido para la próxima versión. Investigar e implementar por etapas, sin cambiar los valores actuales por defecto. Revisión de código, sin pruebas de consola.

- [NX Controller Integration Guide](https://github.com/JohnJames29/NX-Controller-Integration-Guide/tree/9b14f5b33f9a5c91933bee775736eecbb2ae0fee/docs). Leer input-mapping, button-prompts, controller-pairing y performance. Son borradores. La guía no acredita pruebas propias en hardware de la reconexión. Adaptar las ideas al lector actual, sin sumar otro sondeo ni distribuir sus gráficos.
- [ReNUT](https://github.com/ChanseyIsTheBest/renut_nx_ultimate_base/blob/5c5e409a9d31c5bc54c9ab34cb32f77b2c1c6a8d/sdk/src/input/switch/switch_input_driver.cpp#L171) sigue en la revisión de RENUT-Y-OVERLAYS.md. Interesan la tolerancia a cortes breves, el selector del sistema y la vibración fuera del hilo principal (líneas 612–623).

**Orden propuesto**

1. Avisos de botones coherentes. En crates/engine-platform/src/d3d9real/horizon_window.rs:586 se traduce por posición. Rastrear primero quién dibuja cada aviso y si ya lo corrige. Usar la misma tabla para acción y botón físico mostrado. Comprobar A/B, X/Y, gatillos, mantener y combinaciones en diálogo, inventario, VATS, mapa y panel ES/EN. Evitar doble inversión y que L+R+− dispare acciones. Evaluar A confirmar y B volver en menús como opción independiente del combate.
2. Reconexión y regreso de HOME. Revisar padUpdate y feed.step (horizon_window.rs:789–804) y MandoConsola (xinput.rs:266). Distinguir reposo del mando de una desconexión. Soltar entradas al perder foco o mando, esperar antes de avisar y ofrecer el selector de mandos si falta el jugador. Probar Lite, Pro, cambio de mando y suspensión con ZR pulsado. Sin disparos al volver ni ventanas repetidas.
3. Ajustes opcionales. Seguir qué ruta usa la zona muerta de horizon_window.rs:289 antes de sumar otra. Probar calibración por stick con vista previa y restauración. MandoConsola::set_state (xinput.rs:318) descarta vibración. En mandos compatibles enviar sólo cambios, respetar la opción del juego y detener al desconectar, suspender y salir. Omitir en controles integrados de Lite.
4. Tirones. Comparar variantes de shaders y pipelines que faltan en dos visitas idénticas. Precargar en pantalla de carga sólo las frecuentes. Medir arranque, memoria pico, peores cuadros, p95 y demora del giro frente a b269. No atribuir mejoras de FPS a controles. Mantener pendientes los ajustes gráficos en vivo de la sección anterior.

### Preparación local posterior a b269 · local/codex-b270

Opciones experimentales de entorno.txt, todas apagadas sin configurar. La b269 publicada no incluye estos cambios.

- 0e12626b5. NVSW_PRECARGA_PAQUETE=1 aprovecha la lectura inicial del paquete de shaders para conservar hasta 512 entradas y 2 MiB de contenido más índices. Cada copia se consume al primer uso y se mantiene la validación posterior. No predice variantes ni compila pipelines. Medir tiempo de arranque, memoria, p95 y peores cuadros en dos visitas con la misma caché.
- 19ead8223. NVSW_ABXY=ABXY hace coincidir las letras físicas con las de XInput en todo el juego. BAYX conserva la distribución anterior. Sólo se admiten permutaciones de las cuatro letras. El panel conserva sus botones físicos. No sustituye gráficos de Xbox ni cambia sólo los menús. NVSW_ZONA_L y NVSW_ZONA_R admiten enteros 0 a 30 (porcentaje radial antes del juego). Sin calibrador visual todavía.
- Mismo commit. NVSW_RETORNO=1 en XInput neutraliza las pulsaciones pendientes al perder foco, cambiar de mando, abrir el panel o detectar un intervalo mayor a un segundo. Requiere soltar botones retenidos al volver. Comprobar si libnx actualiza el foco en este host y si una carga lenta produce falsos positivos. El lector sigue buscando No1 y portátil. Falta selector del sistema y prueba de desconexión real.
- a4874ef2e. NVSW_VIBRACION=1 manda las intensidades de XInput a No1 Pro o Joy-Con dobles desde un hilo con sondeo cada 20 ms. Excluye portátil. Verificar inicialización, parada al perder foco, al desconectar y al salir, además de latencia. No probar junto con otros cambios en la primera pasada.

PC: cinco pruebas aisladas con los módulos reales (paquete, letras y combinaciones, dos sticks, regreso con ZR, amplitudes). Sintaxis del lector revisada con rustfmt. No validan enlaces de libnx, el host completo ni rendimiento. Sin build ni instalación. No se pudo repetir b269 por falta de conexión. Próximo paso: comprobar HOME y repetir control b269 antes de pedir CI. Pendiente rastrear los recursos de avisos del juego y revisar el selector de mandos sin forzar pausa.

### Mientras la Switch esté suspendida · prioridades de PC

Tres consultas de foco sin conexión. No se enviaron botones ni se cambió la instalación. La última versión instalada y verificada sigue siendo b269. No se conoce el estado actual de HOME.

1. Revisar los registros de b268 y b269 para separar tirones por compilación, creación de pipelines y lectura de SD. Si falta información, preparar contadores opcionales de aciertos, bytes reutilizados y tiempo de lectura. La precarga actual conserva las primeras entradas que caben, sin medir su frecuencia de uso.
2. Simular desconexión, cambio de mando y regreso con botones retenidos. Revisar carreras entre el hilo de vibración y el cierre. Incluir pausas largas con foco para detectar entradas descartadas por error.
3. Rastrear los avisos de botones en diálogo, Pip-Boy y VATS. Preparar una tabla común para iconos y remapeo, sin distribuir recursos del juego. Después, calibración visual en el panel ES/EN.
4. Estudiar el pico de memoria al cambiar texturas en vivo y cómo conservar la versión anterior si falla una reserva.

Reservar para hardware la comparación de FPS y tirones, el foco real de HOME y la vibración. No atribuir mejoras a las opciones de b270 hasta medirlas por separado.

### 28/12 · Revisión de Phase, ReNUT y pipelines tras b269

GitHub sin PR abiertos en ambos proyectos al consultar. [Phase #123](https://github.com/phase-1ne/nv-rs/pull/123) termina en 917bb3f5e (25/12, enlace al mapa 3D). [ReNUT #5](https://github.com/ChanseyIsTheBest/renut_nx_ultimate_base/pull/5) termina en 5c5e409a9 (20/12, sesiones de clkrst y ts). Ya conocidos. [ReNUT #4](https://github.com/ChanseyIsTheBest/renut_nx_ultimate_base/pull/4) cerrado sin integrar. No trasladar resultados de Space Marine a Fallout.

**Medido.** Suma de los informes periódicos “made since the last report” de cada log.txt, sólo trabajo al dibujar. No incluyen necesariamente el final de sesión. Preparación del primer Present por separado. Series codex-b268-alfa-271805 y codex-b269-28-install/ruta.

| Sesión | Pipelines previos | Tiempo previo | Informes | Pipelines al dibujar | Módulos al dibujar | Tiempo acumulado al crearlos |
|---|---:|---:|---:|---:|---:|---:|
| b268 A1r | 3293 | 6796 ms | 9 | 0 | 0 | 0 ms |
| b268 B1 | 3810 | 7278 ms | 9 | 178 | 0 | 512 ms |
| b268 B2 | 3833 | 7376 ms | 11 | 177 | 2 | 530 ms |
| b268 A2 | 3293 | 6853 ms | 9 | 0 | 0 | 0 ms |
| b269 C0 y canales | 3293 | 20057 ms | 14 | 0 | 0 | 0 ms |

A y B usan canales. Sólo B usa alfa GPU. El archivo tirones.txt acumula sesiones. El cuadro de 1235,3 ms también presente en la copia de b269 corresponde a B2 tras el tramo de combate. No sumarlo a b269 ni a los 530 ms de informes parciales.

b269 con dos opciones experimentales, sin comparación aislada. Paquete de 641 programas, 4681 KiB, abierto en 341 ms. Al envío 600 ya había compilado 31 programas (12,3 s acumulados). Al 10800 seguían siendo 31, con 286 de caché. No sumar los tiempos de compilación al total de preparación porque pueden solaparse. El aviso UAM de extensión GL_ARB_shader_texture_image_samples no soportada merece identificación aparte. Cero pipelines atados sin objeto al último informe. En ruta.csv, pelea de 633 cuadros a 17,57 FPS, p95 75,38 ms y peor 148,88 ms. La creación al dibujar no explica esa caída sostenida.

**Código.** En crates/d3d9-wgpu/src/device.rs:6559–6579 el dibujo incorpora key.alpha. La preparación en 7295–7297 reconstruye opaque pero deja alpha en None deliberadamente. En 14116–14147 la comparación y el umbral forman parte de la clave. En crates/wgpu-dk/native/bridge.c:1286 y 2076–2077 la referencia se guarda en el pipeline y se envía con dkCmdBufSetAlphaRef. La precarga local de b270 aprovecha el recorrido inicial del paquete, sin evitar compilaciones nuevas ni reconstruir claves ausentes.

**Hipótesis y próxima prueba.** Contar las claves faltantes que ya existen al quitar sólo alpha y agrupar por comparación y umbral. Si dominan, preparar sólo las variantes observadas en otra pasada, o evaluar referencia dinámica manteniendo la comparación y el orden exacto de comandos. Medir memoria, tiempo inicial, p95 y rejas, pelo y transparencias. No está demostrado que las 355 creaciones sean todas por alfa. Dejar alfa apagada. Para los FPS sostenidos priorizar aislar C0 frente a canales solos en una serie 0/1/1/0 con caché caliente y cámara fija. Sin consola, CI ni cambios de código en esta revisión.

### b270 · Diagnóstico de variantes de alfa · ec1ba69f8

Rama local/codex-b270. En crates/d3d9-wgpu/src/device.rs, NVSW_FALTANTES_ALFA=1 activa el contador al crear el dispositivo. Apagado por defecto. Sólo ante un fallo de búsqueda durante el dibujo síncrono comprueba una copia de la clave sin el campo alpha. Exige que la base tenga objeto. Nunca la usa para dibujar ni cambia la lista guardada.

Registro [alfa] por intervalo con faltantes, fallidos, ms, pico previo a insertar, vaciados al alcanzar 4096, con_alfa, base_lista y ms_base. Los cinco grupos con más tiempo de base disponible muestran operación @ umbral en unidades de 1/4096 y casos y tiempos con base sobre total del grupo. La búsqueda ocurre antes de un posible vaciado. Una base disponible pudo crearse durante el juego. El tiempo incluye preparación de módulos y posibles vaciados, no equivale a ahorro.

PC con límite 3000M, d3d9-wgpu --lib sin engine-typed. Antes 199 pruebas, después 201 con variable ausente y 201 con valor 1. Pruebas nuevas de coincidencia, umbral, comparación y reinicio del intervalo. Sin compilación Horizon ni medición de FPS.

En una futura build autorizada, repetir el mismo recorrido con caché caliente y canales fijos. Activar el contador en ambas condiciones, alternar sólo NVSW_ALFA_GPU 0/1/1/0. Desactivar la precarga experimental. Separar tirones tras cada tramo y revisar cuánto de ms se concentra en ms_base. Si hay vaciados, revisar primero la presión de caché antes de agregar más variantes. Sin cambios en la b269 instalada.

### b270 · Preparación inicial de shaders · 8b294e59b

**Medido en b269.** Los dos bloques de menu-log.txt en codex-b269-28-install dieron 6740 y 6465 ms para 3293 pipelines anticipados, cero compilaciones UAM hasta el informe de 3300. En ruta/log.txt, con C0 y canales, 3293 pipelines en 20057 ms (1021 ms de módulos). Los 37 registros lentos [pipe199] anteriores al primer made ahead suman 12267,3 ms en UAM y 1167,1 ms de lectura. Al informe de 3300 hubo 31 compilaciones. Tiempos acumulados, pueden coincidir entre hilos y algunos son previos al cronómetro. No representan el tiempo total hasta el menú. Diferentes opciones y caché, sin prueba aislada de C0. Repetir con las mismas opciones sin borrar nada antes de atribuirle una penalización permanente.

**Código.** NVSW_SHADER_PREVIA=0 estaba en las sesiones. En pipelines.rs::etapa esto obliga a volver a producir GLSL incluso para buscar un DKSH ya disponible en shaders.rs::HECHOS. NVSW_ETAPAS_RAM=1, experimental y apagado, habilita la reutilización previa a naga sólo en memoria. Omite los registros pre- en SD aunque la previa normal esté habilitada. Mantiene la caché uam- habitual. En shader_cache.rs::resolver_etapa conserva las primeras 1024 claves válidas, comparte el DKSH por Arc y copia la tabla de texturas. El límite es por entradas, no bytes. No evita la primera compilación de shaders nuevos ni modifica el render.

**PC.** wgpu-dk --lib, 21 pruebas antes y 23 después con valores predeterminados y con previa 0 y RAM 0/1. Dos pruebas nuevas cubren reuso, ranuras, errores y límite. Avisos de código sin usar en PC. No se compiló Horizon ni se midió ahorro.

**Próximo control.** En b269 repetir primero la ruta C0 y canales con caché caliente. En una futura build autorizada fijar previa 0, dejar apagados alfa y precarga del paquete y alternar sólo NVSW_ETAPAS_RAM 0/1/1/0. Comparar made ahead, etapas sin naga, compilaciones UAM, memoria mínima, imagen y tirones. Separar las pasadas que compilen programas. Sin CI ni consola en esta revisión.

### b270 · Tirones periódicos y memoria · 73a240624

**Medido.** En codex-b269-28-install/ruta, al cruzar los cuadros del bloque 115 con la última sesión de tirones.txt (separada por reinicio de numeración), 10 de 12 lecturas coinciden exactamente con un tirón. Cuadros 534, 1769, 2349, 3135, 3674, 4242, 4850, 5480, 6154 y 6836. En esos diez, contar el heap tardó entre 63,6 y 74,2 ms. El cuadro 6836 duró 106,2 ms frente a 44,7 típicos. En codex-b268-alfa-271805 también coinciden 18 de 30 lecturas entre A1r, B1, B2 y A2. Esto respalda la sospecha ya anotada en PLAN-HILO-PRINCIPAL.md:3398. No permite descontar todo el tiempo del cuadro ni atribuir todos los tirones al conteo.

En b269 las seis últimas muestras b250 indican 538 MiB en 2865 bloques. En b267-detector-usuario la última muestra b250 indica 434 MiB en 2210 bloques y el último bloque 115, 610 MiB libres en el cuadro 28432. Son mediciones distintas, anteriores al cierre. Sin el mayor espacio contiguo en el instante del fallo, la fragmentación sigue como hipótesis. Falta una partida larga con el manejo de reserva de b268 en adelante.

**Código.** En nvhost.rs::latido, mallinfo recorre el heap bajo el candado de malloc. NVSW_HEAP_CADA se lee una vez. Ausente, inválido o 1 conserva el conteo cada 30 s. 4 lo hace cada cuatro informes (unos dos minutos). 0 omite sólo ese conteo periódico. No cambia temperaturas, relojes, batería, memoria por dueño ni diagnóstico de reservas fallidas. Sin conteo periódico se pierde la serie de memoria libre, por eso usar 0 sólo para aislar el costo.

**Pruebas.** Cinco pruebas del módulo real sin_memoria.rs en crate aislado, incluidos intervalos y ausencia de llamadas al omitir. Sintaxis de nvhost revisada con rustfmt. Sin compilar el host ni usar consola. Próxima comprobación en build autorizada, NVSW_HEAP_CADA 1/0/0/1, cámara fija, misma escena y caché caliente durante al menos tres minutos por pasada. Comparar cuadros de bloque 115 y vecinos, cantidad de tirones y peor cuadro. Medir aparte de los ensayos de shaders. Si desaparecen, evaluar espaciar la medición durante el juego. Esto no arregla los cierres por falta de memoria.

### Auditoría de mediciones antes de la próxima tanda · 28/12

Sólo PC. Revisados ensayo.py de canales, alfa y grupos b268, ruta269.py, continuar.py, auxiliares de guiones-claude y productor ruta.rs. No generalizar a otras rutas o a los scripts históricos de Freebuff. No se ejecutaron los guiones de consola.

**Verificado en archivos.** Se recalcularon 54 tramos de 13 pasadas. En b268, cuatro por serie sin calentamiento y con A1r para alfa. En b269, los seis tramos de ruta. Secuencia, duración, cuadros, FPS, percentiles, peor cuadro, conteo sobre 100 ms y dibujos medios concuerdan con los informes del juego dentro del redondeo. En cada ABBA fue idéntica la ruta y cambió una sola variable en medicion.txt. Se reproducen los cambios de pelea de canales +8,74 %, alfa +5,60 % y grupos −4,54 %. Muestra chica y combate variable. Los archivos cotejados de antes y después coinciden, incluidos autoguardados y listado de partidas. No se comparó el contenido de cada partida manual.

**Corrección.** FPS agrupados = 1000 × cuadros / suma de ms. En percentil de ruta.rs se ordenan los ms y se usa el índice entero inferior de (N−1)×q + 0,5. En el análisis anterior usé la parte entera de N×q. P95 de pelea b269 corregido a 75,38 ms (75,4 en log). Son intervalos del bucle del juego. Los dibujos se leen del último Present, por lo que el promedio del tramo sirve mejor que atribuirlos a un solo cuadro. No mide latencia física del mando.

**Antes de volver a medir**

1. No reutilizar los lanzadores b268 sin NV_SAVE_OUT aislado. El valor predeterminado del host es Saves real. Exigir salida aislada y comprobar que exista. Leer de nuevo el NRO activo y verificar su hash. Los scripts confían en una copia local si ya existe. Fijar dependencias y entorno de referencia de la tanda actual.
2. ruta269.py fija C0 y canales en 1 y alterna tiempos GPU o mezcla. También enciende contadores de física. Es diagnóstico. Para comparar C0 variar sólo C0 y fijar instrumentación, recorrido, cámara, calentamiento y condiciones de combate. No comparar directamente contra b268.
3. Tomar límites de sesión para tirones, perf y stderr. Las colas de 850000 bytes pueden unir sesiones o perder el inicio. La presencia de ruta.csv tampoco asegura éxito porque una ruta cortada también lo escribe. Validar filas, duración, log y final antes de retirar archivos de prueba. Separar cierre fallido de restauración pendiente y comprobar HOME antes de restaurar.
4. No usar medianas.py para estos resultados. Filtra tramos con peor cuadro de 1,5 s o más y promedia por mediana de ventanas. Mantener los tirones fuera del tramo identificados aparte, con su sesión.

### Guiones corregidos para próximas tandas · 9f846b70d

Rama local/codex-b270. Usar [medir_ruta.py y validar_ruta.py](../scripts/perf/MEDIR-RUTA.md) para las rutas desde b269. Reemplazan a los lanzadores por tanda de las carpetas históricas, que no se modificaron. El guion de C0 ahora cambia sólo C0 con canales fijos. SHA-256 de B descargado en cada pasada, salidas de guardado y tirones independientes, control de prefijo de los registros acumulativos, verificación de resumen y CSV antes de retirar rutas. Si el cierre falla, restaurar sólo con HOME libre y entorno conocido. Revisar archivos pendientes antes de continuar.

PC sin red, 11 pruebas simuladas incluido ciclo WA/WB/A1/B1/B2/A2, 54 tramos históricos de 13 pasadas validados. Ninguna prueba del nuevo lanzador en Switch todavía. Primera prueba recomendada con permiso, b269 c0 --solo-control. Revisar la carpeta aislada, la identificación de HOME y la restauración. El modo de control no activa C0. Para ensayar C0 se usa la tanda completa.

### b270 · Copias temporales del lote · 3936c4bf9 y a00389c12

Local/codex-b270. En b264 se vio un cierre en BufferDk::escribir desde Device::send_batch. En la rama con hilo de cola el lote ya posee cuatro Vec (ring, up, stage y table). La escritura de un búfer nativo volvía a copiar sus bytes con to_vec, para luego copiarlos en memoria::grabar al intermedio de GPU. La b269 registró 12957067 KiB totales de escrituras de cola hasta el envío 10800. Incluyen texturas y otros caminos. No permiten calcular cuántos bytes se ahorrarían.

NVSW_LOTE_COMPARTIDO=1, apagado por defecto. En el hilo de cola de d3d9-wgpu/src/device.rs se comparte el Vec por Arc para escrituras nativas de esos cuatro búferes desde 64 KiB. LoteCompartido en wgpu-dk/src/objetos.rs conserva la asignación y pasa datos inmutables a la misma cola. En memoria.rs se mantienen bytes, alineación, umbral de vaciado y copia al intermedio. El destino y el intermedio siguen las mismas reglas de vida de GPU. Tras el envío sólo se devuelve la reserva al pool si ya es exclusiva. Si la cola sigue leyendo se devuelve un Vec vacío y el escritor puede tener que reservar de nuevo. No cambia texturas, la ruta sin hilo de cola ni el manejo de falta de memoria de deko3d.

**PC.** 27 pruebas de wgpu-dk, 201 de d3d9-wgpu y 12 simulaciones de medición. Las nuevas verifican la misma dirección y contenido, recuperación de capacidad, lector demorado, límites, ruta de respaldo y rechazo de una medición sin marca. El enlace de Device con deko3d está condicionado a Horizon. La PC no ejecuta esa rama. Sin CI ni Switch.

**Hipótesis.** Una copia temporal menos del tamaño de cada vector elegible, a cambio de un Arc pequeño. Se desconoce el efecto en el pico, la fragmentación, los FPS y el cierre de b264. Probar modo lote del guion ABBA con una futura build autorizada. Mirar [lote] en B, pendientes al devolver al pool, memoria mínima, peor cuadro, p95, estabilidad visual y una partida larga. Los KiB son acumulados. Si crecen los pendientes, investigar la reutilización antes de activarlo normalmente.

### b270 · Mipmaps compactos · b183fe2df y cf01ab596

Rama local/codex-b270. NVSW_MIPS_COMPACTOS=1, apagado de fábrica. Device::upload_surface conserva la propiedad de la salida de format::convert al delegar a la cola. wgpu-dk::escribir_mip permite que memoria::preparar_textura mueva el Vec propio o copie sólo los bytes útiles si vienen prestados. Se limita a niveles de una capa con disposición exacta. En los demás casos queda el recorrido normal. La copia al intermedio de GPU completa las filas con ceros. Se conserva el tamaño alineado para el umbral de 32 MiB, los desplazamientos y las órdenes de deko3d. No se omite ningún nivel ni se cambia la resolución.

**PC.** 28 pruebas del backend, 201 del render, 14 simulaciones de medición. 400 casos en BC1, BC3, RGBA8, R8 y RGBA16F con dos tipos de propiedad (800 comparaciones byte a byte), tamaños impares, entradas truncadas y prueba adicional de varias capas. Sin compilar ni ejecutar la rama Horizon. Prueba de preparación y expansión en CPU, sin evaluar la velocidad de escribir filas pequeñas en memoria de GPU.

**Estimación de tamaño.** Para una cadena completa BC1 cuadrada de 1024 hasta 1 se guardan 699064 bytes útiles frente a 704768 con alineación, diferencia de 5704 bytes. Cuando la cola ya tiene los vectores propios también se evita duplicarlos durante la transferencia. No sumar esas cifras como memoria liberada simultánea. El intermedio de GPU no se achica. No hay mediciones de FPS, fragmentación ni cierres con esta opción.

**Pendiente.** En una build autorizada, modo mips de medir_ruta.py con lote apagado. El guion exige [mips] sólo en B. Comparar tiempos de carga, mínimos de memoria, p95 y peores cuadros, observar superficies a distintas distancias, carteles, pelo y rejas. Si hay regresión, aislar el coste de rellenar filas en memoria mapeada. Evaluar junto con lote sólo tras aislar cada efecto.

### 28/12 · local/codex-b270 · alfa en tiroteos

**Medido en registros b266.** En los seis pares más frecuentes por ventana de tiros (fin 2400 a 2760, 420 cuadros), STB1009 aparece 20 644 veces con SLS1017 y SLS1S001, al menos 49,15 dibujos/cuadro. No figura entre los seis primeros en cuerpo a cuerpo o criaturas. Eso no identifica el efecto ni su costo. Los dibujos con prueba alfa en los tramos completos son 172,2 / 171,0 / 238,1 respectivamente. No explican por cantidad la diferencia entre humanos.

**Cambio 5201c364e.** En sm/wgsl.rs, pixel_entry, NVSW_ALFA_MASCARA=1 sustituye el switch por un bit de rechazo. Mantiene umbrales, redondeo y descarte. Apagado conserva el texto anterior. Comprobados los cuatro pares de booleanos con funciones 0 a 255 y u32::MAX, y validado el WGSL. Pasaron 202 pruebas de render tras liberar temporales por cuota. rustfmt señala dos diferencias previas fuera del cambio.

**Modelo local.** Naga 30.0.1 y UAM sobre seis ejemplos con la sustitución aislada redujeron el código entre 424 y 432 bytes. STB1009 pasó de 696 a 272 bytes y maxGPR de 6 a 4. No mide tiempo GPU. La función siempre verdadera podría perder un atajo.

**Pendiente.** Perfil mascara (500d98653), 15 pruebas simuladas OK. Ruta exterior con ocho armados, distinta del escenario histórico. Verificar uso efectivo del shader, calentamiento, p95, FPS y bordes transparentes en ABBA. Sin build ni consola.

### 28/12 · local/codex-b270 · TEXKILL · d858eee88

NVSW_TEXKILL_VECTOR=1 usa any con cuatro comparaciones estrictas sólo para máscara completa. Apagado o parcial conserva la expresión anterior. En modelo local de SLS2000 bajaron las ramas UIF de 68 a 65. UAM generó 64 bytes menos en SLS2000, SLS2017, SLS2033 y SKIN2000, sin bajar registros. Ejemplos con fixup, falta medir con canales en vista. No implica más FPS.

203 pruebas de render y 16 de guion OK tras liberar caché temporal propia por cuota. El modelo cubre 2401 combinaciones con NaN, infinitos y ceros de ambos signos. Falta validar hardware, siluetas y tiempos en ABBA texkill sin máscara alfa. Sin CI ni consola.

### 28/12 · local/codex-b270 · iluminación y recortes · 407b67df4

El modelo anterior usaba multiplicación estricta. En sm/wgsl.rs, prelude selecciona fast_prelude por defecto en Horizon. Repetí la comparación con sus sustituciones y canales en vista. En cinco shaders, escribir a.xyz * a.xyz en lugar de dp3(a,a) dentro de nrm cambió el intermedio pero no el tamaño ni los registros. Se conserva nrm.

Modelo local Naga/UAM, bytes de código por shader. Sin medidas de tiempo en Switch.

| Shader | Base | Máscara | TEXKILL | Ambos |
|---|---:|---:|---:|---:|
| SLS2000 | 2384 | 1952 | 2240 | 1816 |
| SLS2002 | 1888 | 1464 | sin cambio | 1464 |
| SLS2017 | 3120 | 2688 | 2976 | 2552 |
| SLS2033 | 5144 | 4720 | 5008 | 4576 |
| SKIN2000 | 3616 | 3192 | 3456 | 3032 |
| STB1009 | 696 | 272 | sin cambio | 272 |

Perfil recortes en medir_ruta.py. Pasaron 17 pruebas locales, incluida la selección conjunta. Falta ejecutar ABBA en hardware y comprobar transparencias, p95 y recompilaciones. Sin CI ni consola.

### 28/12 · local/codex-b270 · auditoría independiente y dibujo

91844c1e4 compara FPS por pasada con igual peso. Conserva totales históricos y marca ruido, diferencias de dibujos superiores al 3 %, compilaciones y escenarios que requieren tres tandas. Pendiente automatizar comparación entre tandas y tiempos de CPU, cola, swap y temperatura.

5534a45a4 añade NVSW_OFFSETS_LOCAL=1 (apagado). Corrección al informe: device.rs:1561,6843,7019 pasa CUATRO u32 al grupo del anillo en la rama sin tabla. Al grabar dibujo, 1, 2 y 4 se copian dentro de la orden. Las demás longitudes conservan Vec, incluso más de 12. Cómputo queda igual. Sin cambios a referencias ni posiciones relativas. Apagado conserva Vec pero añade selección y lectura del enum. En PC la orden mide 40 bytes antes y después en prueba temporal. 29 pruebas de wgpu-dk y 20 del guion OK. Falta medir el costo neto en hardware con offsets, incluidos hilos 7 y 15. Los techos del perfil incluyen otros costos, no sumarlos.

Revisión de personajes: en b262 el informe da 23,8 ms de dibujo del mundo con armados frente a 12,7 cuerpo a cuerpo y 0,8 frente a 0,7 ms en actores. No separa costo de vértices. process/bones.rs:390,504 condiciona la iluminación y limpia el indicador. shader/dx9_renderer_ops.rs:2139 recorre pasadas y particiones. draw/skin.rs:187 (00e6fe30) ya retorna si coinciden entrada y registros. En fallo repite el getter (program_creator_hlsl.rs:671), una lectura simple. No eliminar actualizaciones sin contar llamadas, aciertos y huesos por cuadro. Sin modificar ni compilar engine-typed. Pendientes los contadores de actores y búferes intermedios. Sin consola ni CI.

### 28/12 · local/codex-b270 · personajes · 043aed332

NVSW_PERSONAJES=1 cuenta por ventanas de 60 cuadros completos las visitas seriales con y sin animación, pedidos de luz, aciertos y cálculos de matrices, huesos pedidos y direcciones repetidas dentro del cuadro. Apagado por defecto y en ABBA. Ver MEDIR-RUTA.md y personajes.py. No omite trabajo. El candado y los conjuntos pueden alterar tiempos. Las direcciones repetidas no identifican por sí solas trabajo redundante.

23 pruebas de guiones OK. engine-core en PC con límite de 3000 MB dio 1292 aprobadas (incluido el contador), 24 ignoradas y 2 fallos de typed/mod.rs:1852,2227, también en serie. Referencia aislada b1f0845b1 con engine-core, qos y el mapa de prueba dio 1291 aprobadas, 24 ignoradas y los mismos 2 fallos. Posible discrepancia entre las pruebas y replaced en typed/mod.rs:385, que permite reemplazos por dirección. No se modificaron esas pruebas.

Sin compilar engine-typed ni nvhost, sin CI ni consola. Pendiente validar los enganches y comparar tiros, cuerpo a cuerpo y criaturas en sesiones separadas del rendimiento. Falta identificar la fracción de recálculos con idéntica transformación y shader.

### 28/12 · local/codex-b270 · intermedios de escritura · 5306c4ae0

Revisado el informe de búferes. bridge.c usa ranuras hasta 1 MiB y busca coincidencia exacta de tamaño alineado y banderas para bloques mayores. El pedido de 1,9 MiB de b267 es una hipótesis. Los promedios históricos no determinan picos ni destrucciones por origen. No reservar todavía los 12 MiB propuestos.

NVSW_SUBIDAS_CUENTA=1 registra en la cola el origen real, tamaños, picos, liberaciones y destrucciones directas de intermedios. Conserva el mecanismo de vallas y el camino normal al apagarlo. Avisos ante fallos de lista o reserva, sin reintentar ni recuperar escrituras. Ver MEDIR-RUTA.md.

Pasaron 31 pruebas de backend, 203 de render, 23 de guiones y un modelo C temporal con UBSan de las funciones modificadas y asignador simulado. Falta compilar el puente completo y las rutas Horizon, medir GPU, fragmentación y mayor tramo libre, y atribuir otros orígenes de destrucción. Sin CI ni consola. Próximo control en exterior, casino, pelea y cambios de celda.

## Inventario del Pip-Boy · local/codex-inventario · b14303113

Desde 621393397. Comodidad, apagado de fábrica. L3 ordena, R3 busca y mantenido borra. También arriba izquierda
y derecha. Recientes por FormID durante la sesión. Referencia visual SkyUI (schlangster/skyui, sin licencia
explícita localizada, sin copiar). Contenedores y comercio tienen filtros y valores distintos.
Pasaron mando-mano 153 y menu-mods 67, incluida una lista simulada. Sin compilar el juego, CI ni consola.
Sigue probar selección y scroll al reconstruir pilas, rueda, teclado y FPS con ayuda. El panel existente
reserva memoria al dibujar mientras se ve. Revisar al integrar con los cambios de saqueo rápido.
