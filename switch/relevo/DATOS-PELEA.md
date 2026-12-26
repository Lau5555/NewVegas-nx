# Pelea grande · cinco estructuras para investigar

Base de lectura `3fc463cac`. Perfil b253, `claude-b253-perfil-combate-2105`.
Sólo diagnóstico. El muestreo por función no registra direcciones de datos,
fallos de caché ni ciclos en espera de memoria. No se puede ordenar las
estructuras por costo de dispersión real. Esta lista prioriza familias de
Havok con mucho tiempo propio y accesos indirectos visibles en el código.

## Medición y cálculo

En el hilo 32 hay 31 090 muestras entre corteA y corteB. En ruta.csv hay
475 cuadros (185, 114, 97 y 79 en pelea-1 a pelea-4), 100 200 ms en total.
El promedio de 210,95 ms incluye las cuatro etapas, no representa un combate
fijo de 16 enemigos. Para reproducir, simbolizar con el ELF de b253 y
perfil_hilo.py, restar las muestras P de cada dirección, agrupar por los
fragmentos de símbolo indicados abajo antes de redondear. Se cuentan también
los envoltorios genéricos cuyo símbolo identifica la función. Usar el primer
módulo de Havok, y el submódulo para packfile_agents y simple_contacts.
Tiempo aproximado por cuadro = muestras propias × 210,95 / 31 090.
Incluye cálculo, despacho, instrumentación y esperas internas. No sumar
estos tiempos al perfil inclusivo ni interpretarlos como ahorro de FPS.

| Estructura candidata y módulo | Muestras | ms/cuadro aprox. | Lecturas y escrituras observadas en crates/engine-typed/src/havok | Riesgo con mods y partidas |
|---|---:|---:|---|---|
| Acumuladores de velocidad A/B y filas, `solver` | 1793 | 12,16 | `iterations` sigue las filas hasta cada par. `velocity` lee ambos. `apply_angular_shares` y `apply_split` escriben las velocidades que lee la fila siguiente. | Alto con articulaciones de esqueletos modificados. Una copia vieja cambia impulsos y posiciones que pueden persistir al guardar. |
| Sectores de agentes cuerpo contra triángulos, `hkpagent1nmachineprocess_agent_tracks` | 1023 | 6,94 | `hk_agent1n_machine_process` y `One::entry` cruzan claves de formas y registros. `Rebuild::pass_entry`, `end_entry` y `flush_to_sector` reconstruyen sectores. | Alto con mallas de mods. Retener una clave tras recargar celda puede mezclar contactos, daño y sonidos. |
| Registro de par y transformaciones de los cuerpos, `agents` | 965 | 6,55 | `process_agent` y `process_entry` siguen punteros del par. `fill_input` arma la entrada temporal. `swept_offset` y `pred_gsk_process` usan movimiento y vértices para actualizar el contacto. Incluye `profile_record`. | Alto con formas convexas cambiadas. Al cargar se reconstruyen referencias. Reusar una transformación puede desplazar un impacto. |
| Nodos y extremos por eje, `hkp3axissweep` | 841 | 5,71 | `overlaps_other_axes` y `cast_ray` consultan índices. `move_object_endpoints` cruza tres tablas con nodos de 16 bytes y actualiza extremos y pares. Incluye el ordenamiento genérico `quick_sort_recursive`. | Alto con objetos añadidos o retirados. Un índice inválido tras cargar puede omitir colisiones o alterar consultas de rayos. |
| Átomo de contactos y filas de Jacobiano, `hkpsimplecontactconstraintinfo_link` | 814 | 5,52 | `hk_simple_contact_constraint_data_build_jacobian` lee el átomo y los cuerpos en query+0x30 y +0x34. Construye filas junto con `friction_row`. El solver las consume. | Alto con masas o fricción modificadas. Una fila incorrecta cambia el reposo. El efecto sobre una partida sería indirecto por el estado físico. |

## Pendiente

Las hipótesis de riesgo no son fallos observados. No se propone cambiar el
formato de memoria ni de guardado. Medir primero, por separado, las opciones
ya escritas `NVSW_INTEGRA_LOCAL`, `NVSW_CUERPOS_FILA` y `NVSW_PRODUCTO_TRI`.
Comparar por etapa contra la misma base, con igual cámara y cantidad de
cuerpos, tiempo del paso, espera del principal, contactos, posiciones y
cuadros largos. En particular las dos primeras permiten contrastar las filas
1 y 5, y la tercera la 2. Una mejora puede venir de menos instrucciones.
Para atribuirla a dispersión hacen falta contadores de caché o una traza de
direcciones por función. No se compiló ni se ejecutó el juego.
