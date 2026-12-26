# Cierre al cargar en b261 · 26/12/2026

Base `bc58d213f`. Protección experimental `5e85661e1` en `local/codex-cierre-cola`.
Se activa con `NVSW_COLA_HAVOK=1`. Apagada por defecto.

## Evidencia

El informe 01798306335 y el ELF muestran un acceso 32 bytes por debajo de la
pila. Se repite el retorno `0x58b7b4` de `00cf7c10`. La operación 22 llama a
`rigid_body_warped` (`00ca8700`), que vuelve a encolarla si el mundo está ocupado.
Se estiman unas 3.500 vueltas por el tamaño de cada marco. El informe corta en 32.

El ejecutable también comprueba `+94` en `00ca8714`, llama a la operación en
`00cf8050` y vuelve a entrar en `00cf82c8`. La traducción anterior
(`engine-havok/.../run_00cf7540.rs`) conserva esa recursión. En ambos, el
candado recursivo de referencias `00c90490/00c904e0` protege la cola.
Es global (`[012681d4]+18`, dueño por TLS). No se identificó un candado
omitido en ese tramo. `lock_world` (`00c91180`) cuenta en `+bc`, aparte de `+94`.

**Sin demostrar.** Otro hilo de animación esperaba ese candado al encolar.
Eso no identifica el mundo ni quién dejó la cuenta alta. Son posibles una
carrera, una sección todavía activa o una cuenta desbalanceada. El caso
de guiones de `host/src/fixes.rs` es un antecedente. Se conserva
`NV_SCRIPTS_AFTER_AI_TASKS`.

## Escrituras y reanudación

Rutas de `engine-typed/src/havok`. Desplazamientos hexadecimales.
`hkpworld_l.rs:409–418` inicia las tres primeras cuentas o marcas en cero y la profundidad en uno.

| Campo | Escritores relevantes y protección |
|---|---|
| +94 | `rigid_body.rs:357,108`, `hkpworld_f.rs:97–116`, secciones de `hkpworld_i/j`, `world_simulation.rs:864–882` e integración en `hkpsimulation_simulation_steps.rs:151`. Lecturas y escrituras sin candado propio. |
| +8c | `00cf7690` suma bajo el candado y descuenta 30/31. `hkpworld_c.rs:68` lo borra antes de tomarlo. La protección vuelve a contar ambos arreglos bajo el candado al diferir. |
| +9c | Bloqueo temporal en `hkpworld_h.rs:398–419`, `hkpworld_k.rs:845–915`, `world_simulation.rs:2507–2682` y `hkpsavecontactpointsutil_saved_contacts.rs:305–318`. Sin candado propio. |
| +a4 | `00cf7c10` suma y resta bajo el candado por cada lote separado. La salida previa al intercambio no lo toca. |

Al bajar `+94` a cero con `+9c` libre y `+8c` positivo, `rigid_body::unlock_world`,
`hkpworld_f::end_critical_section` y `world_simulation::world_unlock` llegan a
`00c91120 → 00cf7c10`. Al quitar `+9c` también revisan pendientes los caminos
anteriores de h/k y simulación. Contactos lo hace al final de la carga (línea 648).

## Cambio y límites

En `handle_and_word_helpers/support_91_compares_the_second_words_when_the_first_words_match_group.rs`,
`drain_once` deja intacta la cola si está bloqueada al entrar. Si se bloquea
durante el lote, conserva primero los hijos y mueve detrás sólo el resto sin
ejecutar de cada nivel, desde el más interno. Evita el intercambio final que
borraría esos hijos. Mueve cinco palabras por registro sin volver a adquirir
referencias ni liberar sus objetos. Una 22 reencolada adquiere su propia
referencia y la original se libera una vez. La operación 12 mantiene su
arreglo separado y su prioridad. No se agregan candados ni esperas.

`rearm` publica el total antes de releer el bloqueo. Si ya se liberó, reintenta
sin acumular marcos. **Si nadie libera el mundo, la cola queda pendiente.**
Esto no sincroniza las escrituras externas ni prueba progreso entre hilos.

Pasaron formato y `git diff --check`. En una caja temporal con `engine-core`
y límite de 3000 MB se probó la lógica extraída con llamadas simuladas.
Pasaron la regresión incluida (22 bloqueada al entrar y al reencolar) y 512
casos anidados de tamaños variables, con orden, referencias y contadores.
No se compiló `engine-typed`. Quedan sin probar el despacho real, el crecimiento
del arreglo, las fusiones, la concurrencia y la consola. Próximo paso cuando
se autorice una build: repetir la carga con el interruptor y registrar por
mundo e hilo las transiciones de los cuatro campos hasta que se vacíe la cola.
