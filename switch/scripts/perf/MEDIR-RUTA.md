# Medición de la tarjeta B desde b269

Para las próximas rutas usar `medir_ruta.py` en lugar de volver a ejecutar los ensayos archivados de b268 y b269. Las mediciones históricas se conservan tal como se tomaron. No usar `medianas.py` para resumir estas rutas. El lanzador clásico `medir-swkit.sh` es para otras builds y puede instalar NRO.

## Sin consola

Desde switch/scripts/perf se pueden ejecutar las pruebas o validar una carpeta que tenga ruta.txt, ruta.csv y un log.txt de una sola sesión.

```sh
python3 -B -m unittest -q test_medir_ruta
python3 -B validar_ruta.py "$CARPETA"
```

## Con la Switch libre y autorización para la tanda

Usar el entorno local de nx-autodev 0.9.0, Python 3.11 o posterior, Pillow y las referencias visuales del kit. Definir SWITCH_HOST con la dirección confirmada, sin SWITCH_CONSOLE. ENTORNO_BASE debe apuntar a la copia local de entorno.txt que se verificó con el usuario. Se compara byte a byte. No reutilizar una copia vieja si cambiaron las opciones. Requiere HOME libre, la tarjeta B, batería de al menos 24 %, Animaciones en tareas apagada y la partida de prueba Save1_Exterior. No instala ni cambia de build. Verifica de nuevo B en cada arranque contra el NRO y SHA256SUMS locales.

```sh
python3 -Bu medir_ruta.py b269 c0 --base "$ENTORNO_BASE" --consola-libre --solo-control
```

Ese comando hace una sola pasada de control con canales activos y C0 apagado. Para una tanda completa autorizada, omitir --solo-control. Se hacen dos calentamientos WA y WB fuera de la comparación y luego A1, B1, B2, A2. La opción es canales, alfa, grupos o c0. Desde b270 también heap, ram, precarga, lote o mips. Para mips se exige [mips] en B y su ausencia en A. El relleno diferido y los bytes transferidos sin duplicar son acumulados, no una reducción del tamaño final de las texturas. Para lote se exige la marca de uso efectivo [lote] en B y su ausencia en A. Los KiB informados son acumulados, no el pico de memoria libre. A vale 0 y B vale 1 salvo en heap, donde A mide cada 30 s y B desactiva el conteo periódico. Los controles instrumentados de GPU y física quedan apagados. Comparar únicamente dentro de una tanda. Revisar compilaciones, posición final, dibujos, peores cuadros y diferencias visuales antes de recomendar un ajuste.

## Efectos y fallos

Cada pasada escribe sus propios ruta.txt, entorno temporal y carpeta de prueba en la SD, que se conserva con sus guardados y tirones. La ruta incluye combate y killall en la sesión aislada. El guion compara INI, listado y tamaños de partidas, autoguardados y cierres. No compara el contenido de cada partida manual. Cuando log.txt alcanza 512 KiB se respalda y verifica en PC y en la SD antes de reiniciarlo por el tope de 1 MiB. Sólo retira ruta.txt y ruta.csv si son los de esa pasada y pasaron la validación. El juego reemplaza deko3d-stderr.txt al arrancar. Se conserva el anterior en PC. perf.txt se separa por prefijo de bytes.

En un fallo conservar la carpeta impresa y detenerse. Si se cortó la conexión o no aparece entorno-restaurado, comprobar HOME libre y comparar entorno.txt con antes/entorno.txt y medicion.txt. Sólo restaurar con autorización cuando el contenido aún coincide con la configuración de la prueba. No relanzar encima de rutas pendientes ni borrar archivos desconocidos. El archivo abba.json sólo se genera al completar la tanda. Un aviso de compilación exige revisar la caché. El recuento corresponde al último informe disponible.

### mascara (desde b270 con 5201c364e)

El perfil cambia sólo los grupos de enemigos de la ruta por ocho humanos armados. Compara NVSW_ALFA_MASCARA en 0/1/1/0 con ALFA_GPU y OPACOS apagados. Comparar dentro de esta tanda. Verificar pelo, rejas, follaje, humo y destellos. Separar compilaciones en frío y revisar p95 y dibujos por cuadro.

### texkill (b270 con NVSW_TEXKILL_VECTOR)

Usa la misma ruta de ocho armados que mascara. Cambia sólo TEXKILL vectorial (0/1/1/0), con ALFA_MASCARA apagada. Comprobar recortes y siluetas, p95 y compilaciones.

### recortes (desde b270 con 5201c364e y d858eee88)

En la ruta de ocho armados, A apaga máscara alfa y TEXKILL vectorial, B activa ambos. Fija NV_D3D9_MUL=rapida y NVSW_CANALES_VISTA=1 en las dos condiciones. Calentar ambas antes de ABBA. Comparar p95, FPS, dibujos y compilaciones. Revisar pelo, rejas, follaje y destellos. Para atribuir un cambio, repetir con mascara y texkill por separado y comprobar que el entorno base use también multiplicación rápida.

### Interpretación de ABBA

A y B conservan el resumen agrupado. variacion_fps_pct compara las medias de FPS de las pasadas con igual peso. pasadas incluye A1, B1, B2 y A2. repeticion_pct compara la segunda con la primera del mismo modo. Si esa variación alcanza el efecto, los dibujos difieren más de 3 % o faltan datos de compilación, el resultado queda sin resolver. En pelea y refugio comparar al menos tres tandas. Una señal preliminar no es un intervalo de confianza.

### offsets (b270 con NVSW_OFFSETS_LOCAL)

Ruta normal con A=0 y B=1. Exige en B la marca del primer grupo de cuatro desplazamientos locales. Priorizar exterior y casino. Comparar tiempo de dibujo y cola además de FPS. La marca confirma uso, no cantidad de reservas evitadas.

### Diagnóstico de personajes en una sesión separada

En una versión con el contador, NVSW_PERSONAJES=1 escribe en log.txt una línea [personajes] cada 60 cuadros completados de main_frame. Las tandas de rendimiento de medir_ruta.py lo fuerzan a 0. Este diagnóstico usa un candado y conjuntos de direcciones, por lo que altera los tiempos.

Para comparar tiros, cuerpo a cuerpo y criaturas, usar sólo ventanas completas dentro de cada pelea, sin cargas ni transiciones. fin es el cuadro final inclusivo de la sesión. El intervalo cubre fin−59 a fin. Al cerrar se descarta la ventana incompleta. Si no se conoce el cuadro inicial del tramo, no atribuir la ventana a esa pelea.

- serial cuenta visitas de actores al bucle serial. con_anim cuenta las que tenían animación, incluso si se encoló. serial_rep cuenta visitas adicionales a la misma dirección en el mismo cuadro. No incluye el recorrido paralelo.
- luces cuenta llamadas a update_object_lighting, incluso de la vía paralela. luces_rep cuenta llamadas adicionales para el mismo actor en un cuadro.
- aciertos cuenta retornos por caché de bone_matrices. calculos cuenta entradas que pasan el control de caché. recalculos cuenta las adicionales para una misma instancia de piel en el cuadro. huesos suma el tamaño pedido en esos cálculos, no vértices procesados. Incluye todas las mallas que usan esa función.

Sumar cada columna y dividir por cuadros para comparar carga media. Para la proporción de aciertos usar aciertos / (aciertos + calculos) si hay llamadas. No sumar serial_rep ni recalculos al total. Una repetición puede corresponder a otro shader o a una transformación distinta. Las tareas que crucen el corte se cuentan al registrar el evento.

En esta carpeta, ejecutar `python3 -B personajes.py log.txt 2401 2760` sólo si esos son los cuadros del tramo. Los límites son inclusivos. Usar el registro de una sesión. El resumen devuelve los límites efectivos y rechaza discontinuidades entre ventanas. Una proporción de aciertos nula en JSON indica que no hubo llamadas.

### Intermedios de escritura (NVSW_SUBIDAS_CUENTA=1)

Diagnóstico aparte, apagado durante ABBA. En exterior, casino, pelea y cambios de celda, recoger líneas [subidas] de log.txt. El corte se encola cada 60 presentaciones. El primer intervalo puede incluir cargas. Las liberaciones pueden corresponder a pedidos de intervalos anteriores.

- hist incluye pedidos no vacíos, incluso fallidos, en seis rangos con límites superiores inclusivos 1, 2, 4, 8 y 32 MiB y un último rango mayor de 32. bytes y mayor incluyen relleno de las copias.
- La suma del histograma debe coincidir con fallos + ranuras + pozo + nuevos. ranuras puede incluir el alta de una placa de ranuras. pozo y nuevos sólo cuentan bloques dedicados reutilizados y creados.
- vivos y pendientes son intermedios y bytes solicitados aún sin liberar al corte. pico y pico_bytes son sus máximos durante el intervalo. No incluyen el redondeo de la reserva nativa ni el depósito de bloques libres.
- liberados incluye los devueltos al depósito y las ranuras. destruidos sólo cuenta destrucciones inmediatas de intermedios dedicados. No cuenta purgas posteriores.
- Si aparece fallo de lista, sin intermedio o dkp_submit falló, conservar el registro y revisar la imagen. No dar por válida la medición de FPS.

Comparar nuevos y destruidos por presentación tras calentar. Si son raros, descartar la reserva fija para este escenario. Si se repiten, estimar capacidad con los picos y revisar margen y fragmentación antes de implementar trozos.

### riesgos (desde b271)

NVSW_RIESGOS_LOCAL=1 reutiliza tablas de dependencias vacías por hilo y listas de accesos por comando. El perfil exige evidencia de una segunda utilización en B. Verificar barreras con igual secuencia de comandos y comparar tiempos de cola y p95 en casino y exterior. No activar barreras ligeras para esta comparación.

### lectura (desde b271)

NVSW_GRUPO_LECTURA=1 clasifica la disposición al crearla. Cuando todas las entradas son de lectura, evita buscar su tipo en cada uso. Mantiene el control individual para cualquier grupo mixto. El perfil exige la marca de uso en B y mantiene riesgos apagado. Comparar el tiempo de cola en casino y exterior y verificar barreras con la misma secuencia de comandos.

### directo (desde b271)

NVSW_BINDING_DIRECTO=1 usa índices para series consecutivas en la preparación de dibujos. Deja riesgos y lectura apagados. La marca del registro sólo confirma la preparación de una serie. Para evaluar el efecto, comparar tiempo de cola y p95 con igual cantidad de dibujos en exterior y casino. Revisar también materiales, texturas y animación con iluminación cambiante.

### constantes (desde b271)

Perfil independiente de NVSW_CONSTANTES. En B, cada 60 presentaciones con comparaciones aparece una línea [constantes]. Cada pasada deja constantes.json con sumas para vértices y píxeles por separado. La cantidad de bloques comparados excluye el primer bloque, los vacíos y las lecturas que exceden el tamaño anterior. El contador de bytes omitidos incluye el redondeo a 256 B. En A no hay diagnóstico y los ceros significan apagado.

Las cifras son de la sesión completa, incluidas cargas. No atribuirlas a un personaje ni a una zona. Comparar p95, tiempo de dibujo, tirones y número de envíos por tramo. Revisar personajes en movimiento y cambios de cámara, transparencias y luces. Si comparar cuesta más de lo que ahorra, mantener apagado.

### combinadas (desde b271)

NVSW_COMBINADAS=1 evita volver a resolver pares idénticos de textura y muestreador en la misma etapa y pasada si sus grupos no cambiaron. El perfil exige una reutilización efectiva en B. Si falta la marca, no atribuir resultados a esta opción. Comparar tiempos de cola, dibujos y p95 de casino y exterior. Verificar materiales al girar, armas, transparencias y cambios de iluminación. La marca no mide la frecuencia de aciertos.

### c0armados (guion de b271, compatible desde b270)

Ocho humanos armados como en mascara. Mantiene multiplicación rápida y canales en vista. Sólo alterna NVSW_SELECCION_C0. No comparar con c0, que conserva la ruta habitual. Se verifica el entorno y falta comprobar que el shader se use en la pelea. Revisar al menos tres ABBA con caché caliente, dibujos, compilaciones, p95 y FPS. Vigilar articulaciones, armas y vértices estirados al cambiar de animación. No atribuir el resultado al shader SLS1S001 en exclusiva.
