//! Grupo y descripción de cada opción de la pestaña nv-rs, y la ayuda de la pestaña de pruebas.
//! Los textos resumen los comentarios de `host/data/game_ini.tsv`. ASCII y dos renglones como mucho.

/// Los grupos, en el orden en que se muestran.
pub(super) const GROUPS: &[(&str, &str)] = &[
    ("GENERAL", "GENERAL"),
    ("IMAGEN", "PICTURE"),
    ("RENDIMIENTO Y CARGAS", "PERFORMANCE AND LOADING"),
    ("ARREGLOS DEL JUEGO", "GAME FIXES"),
    ("CIERRES Y BLOQUEOS", "CRASHES AND HANGS"),
    ("MODS Y SCRIPTS", "MODS AND SCRIPTS"),
    ("OTRAS", "OTHER"),
];
const GENERAL: usize = 0;
const PICTURE: usize = 1;
const SPEED: usize = 2;
const GAME: usize = 3;
const CRASH: usize = 4;
const MODS: usize = 5;
const OTHER: usize = 6;

/// Una clave que la tabla sume más adelante aparece igual, en «Otras».
const UNKNOWN: (&str, usize, &str, &str) =
    ("", OTHER, "Sin descripcion todavia.", "No description yet.");

#[rustfmt::skip]
const NVRS: &[(&str, usize, &str, &str)] = &[
    ("bModoPrueba", GENERAL, "Arranca con los valores de fabrica, sin tocar lo guardado. Para saber si un problema viene de estas opciones.", "Starts with factory values and keeps what you saved. Tells whether a problem comes from these settings."),
    ("bSaltyNX", GENERAL, "Permite que los overlays de SaltyNX (FPS y otros) lean los datos del juego.", "Lets SaltyNX overlays (FPS and others) read the game's data."),
    ("bModsMenu", GENERAL, "Agrega al menu principal una pagina para activar y ordenar mods y plugins.", "Adds a main menu page to turn mods and plugins on and put them in order."),
    ("iMenuFrameLimit", GENERAL, "Maximo de FPS en menus, Pip-Boy, dialogos y pausa. 0 = sin limite propio.", "Most FPS in menus, Pip-Boy, dialogue and pause. 0 = no limit of their own."),
    ("bMenuCap", GENERAL, "Aplica el limite de FPS de los menus. Las pantallas de carga quedan libres. Necesita bUncap.", "Applies the menu FPS limit. Loading screens stay unlimited. Needs bUncap."),

    ("bSunLightFromSky", PICTURE, "Con sombras de sol, la luz sale del sol o la luna que se ve, y las sombras apuntan bien.", "With sun shadows on, light comes from the visible sun or moon, so shadows point the right way."),
    ("sDrawItems", PICTURE, "Reusa el dibujo de objetos quietos. A prueba: misma imagen, pueblos mas fluidos. 0 = original.", "Reuses the drawing of still objects. In testing: same picture, smoother towns. 0 = original."),
    ("bPhysicsBlend", PICTURE, "Objetos que caen, cuerpos y restos se mueven suaves entre un paso de fisica y otro.", "Falling items, bodies and debris move smoothly between physics steps."),
    ("bPauseBackdropCovers", PICTURE, "El fondo oscuro de la pausa cubre pantallas mas anchas que 16:9.", "The dark pause backdrop covers screens wider than 16:9."),
    ("bFaderCover", PICTURE, "Los fundidos a negro cubren pantallas mas anchas que 16:9.", "Fades to black cover screens wider than 16:9."),
    ("bStripLodWater", PICTURE, "No crea el agua lejana debajo del Strip, que nunca se ve.", "Skips the distant water under the Strip, which is never seen."),
    ("bLODFixesInstalled", PICTURE, "Dibuja completos los objetos lejanos generados con xLODGen. A prueba.", "Draws distant objects made with xLODGen in full. In testing."),

    ("bUncap", SPEED, "Quita la espera fija del juego original. El limite de FPS lo pone la pestana de graficos.", "Removes the original game's fixed wait. The graphics tab sets the FPS limit."),
    ("bThreadHeap", SPEED, "Cada hilo tiene su propia memoria chica: menos tirones en peleas y pausa mas rapida con mods.", "Each thread keeps its own small memory: fewer stutters in fights, faster pause with mods."),
    ("bDirectFiles", SPEED, "Lee los archivos sin pasar por otro hilo, y quita los limites de 512 abiertos y 2 GB.", "Reads files without another thread, and lifts the 512 open files and 2 GB limits."),
    ("bTextureReadFirst", SPEED, "Lee cada textura antes de frenar el dibujo, para que no tenga que esperarla.", "Reads each texture before locking the renderer, so drawing does not wait for it."),
    ("bIOWait", SPEED, "Las esperas de carga terminan apenas esta listo, no en pasos de 50 ms.", "Loading waits end as soon as things are ready, not in 50 ms steps."),
    ("bLoadSteps", SPEED, "Reparte la carga del mapa en varios cuadros. Lo lejano puede tardar hasta 1 s en aparecer.", "Spreads map loading over frames. Far objects may take up to 1 s to appear."),
    ("bCellEntryWait", SPEED, "Al entrar a una zona no espera las que se cargan por adelantado.", "Entering an area does not wait for the ones loading ahead."),
    ("bGridSteps", SPEED, "Reparte en varios pasos los objetos de cada zona nueva. A prueba.", "Brings in each new area's objects over several steps. In testing."),
    ("bCellOffsets", SPEED, "Encuentra las zonas de cada mod con una tabla, sin buscar en el archivo cada vez.", "Finds each mod's areas with a table instead of searching the file every time."),
    ("bTopicIndex", SPEED, "Busca los dialogos con un indice: cargas mas rapidas con mods de dialogo.", "Looks up dialogue with an index: faster loads with dialogue mods."),
    ("bHavokRefCounts", SPEED, "El hilo principal no espera a la fisica para contar referencias. A prueba.", "The main thread does not wait for physics to count references. In testing."),
    ("bWorldDrawThread", SPEED, "Dibujar el mundo en otro hilo. Todavia no funciona: el juego lo ignora.", "Draws the world on another thread. Not working yet: the game ignores it."),

    ("bHighFrameRateLanding", GAME, "Al caer quieto, la caida es igual que a 60 FPS.", "Landing while standing still falls as far as at 60 FPS."),
    ("bHighFrameRateSlowMotion", GAME, "La camara lenta entra y sale segun el tiempo, no segun los FPS.", "Slow motion starts and ends by time, not by FPS."),
    ("bGrabPush", GAME, "Arrastrar cuerpos tiene la misma fuerza a cualquier FPS.", "Dragging bodies pulls with the same strength at any FPS."),
    ("bModFitWorn", GAME, "Al poner una mejora de arma, primero se fija si esta puesta y despues la saca.", "Fitting a weapon mod checks whether it is worn before removing it."),
    ("bFacialHairByRaceFolder", GAME, "Cada raza muestra solo su propia barba al crear el personaje.", "Each race is offered only its own facial hair in the character menu."),
    ("bCrashFixWheelStimpak", GAME, "Curar a un companero gasta un solo estimulante, el tuyo, y no tambien uno suyo.", "Healing a companion uses one stimpak, yours, and not one of theirs as well."),

    ("bCrashFixes", CRASH, "Arregla cierres y fugas de memoria del original. Cada bCrashFix se cambia aparte y manda sobre esta.", "Fixes the original's crashes and leaks. Each bCrashFix below overrides this one."),
    ("bCrashFixInventoryUse", CRASH, "Evita el cierre al usar en el Pip-Boy sin nada elegido.", "No crash when using in the Pip-Boy with nothing selected."),
    ("bCrashFixInventoryEquip", CRASH, "Evita el cierre al equipar en el Pip-Boy sin nada elegido.", "No crash when equipping in the Pip-Boy with nothing selected."),
    ("bCrashFixQuantityDrop", CRASH, "Evita el cierre al soltar una cantidad de algo que ya no esta.", "No crash when dropping an amount of something already gone."),
    ("bCrashFixContainerHover", CRASH, "Evita el cierre al apuntar en un contenedor a un objeto que ya no existe.", "No crash when pointing at a container item that no longer exists."),
    ("bCrashFixNamelessItem", CRASH, "Un objeto sin nombre se muestra en blanco en las listas, sin cerrar el juego.", "An item with no name shows blank in lists instead of crashing."),
    ("bCrashFixRepairTarget", CRASH, "Evita el cierre al reparar si la lista cambia con el menu abierto.", "No crash when repairing if the list changes while the menu is open."),
    ("bCrashFixMissingAnimForm", CRASH, "Evita el cierre por animar a alguien a quien le falta el objeto equipado.", "No crash when animating someone whose equipped item is missing."),
    ("bCrashFixMissingHudTile", CRASH, "Si al HUD le falta una pieza, lo oculta y anota cual, sin cerrar el juego.", "If the HUD lacks a piece, hides it and logs which one instead of crashing."),
    ("bCrashFixTextureEntries", CRASH, "Evita que una textura se libere dos veces despues de una carga.", "Keeps a texture from being freed twice after a loading screen."),
    ("bCrashFixTextureLookups", CRASH, "Evita tomar una textura que se esta borrando despues de una carga.", "Keeps loading from taking a texture that is being deleted."),
    ("bCrashFixNavMeshFallback", CRASH, "Evita el cierre al ubicar personajes sin camino cerca, como al salir del Refugio 21.", "No crash placing characters with no path nearby, as when leaving Vault 21."),
    ("bDeadLightGuard", CRASH, "Saca de la lista las luces ya destruidas. Evita cierres en peleas.", "Takes destroyed lights out of the list. Avoids crashes in fights."),
    ("bHalfLoadedMove", CRASH, "Evita el cierre por personajes a medio cargar al correr entre zonas.", "No crash from half-loaded characters when running across areas."),
    ("bPlayerHighProcess", CRASH, "Evita el cierre al moverte muy rapido entre zonas que se estan cargando.", "No crash when moving very fast across areas still loading."),
    ("bGridShiftWait", CRASH, "Evita que el juego se congele al cruzar muy rapido a zonas nuevas.", "Keeps the game from freezing when crossing very fast into new areas."),
    ("bPartLockFaceGen", CRASH, "Evita que el juego se trabe al cargar una partida por las caras.", "Keeps face loading from hanging the game when a save loads."),
    ("bScriptsAfterAITasks", CRASH, "Los scripts esperan a la fisica, asi no mueven objetos a la vez y traban el juego.", "Scripts wait for physics, so they never move objects at once and hang the game."),
    ("bQuitAudioStop", CRASH, "Evita que el juego se trabe al salir con el audio en su propio hilo.", "Keeps the game from hanging at quit with audio on its own thread."),

    ("bJIPInstalled", MODS, "JIP LN NVSE incluido. Lo necesitan MCM, oHUD y muchos mods.", "JIP LN NVSE built in. MCM, oHUD and many mods need it."),
    ("bJIPGamePatches", MODS, "Los cambios de JIP al juego. Algunos se notan, como el calculo del dano.", "JIP's changes to the game. Some affect play, such as how damage is worked out."),
    ("bJIPVanillaCmds", MODS, "Usa la version de JIP de siete comandos del juego.", "Uses JIP's version of seven of the game's commands."),
    ("bJIPCosaveFix", MODS, "Guarda bien los datos extra de JIP y no lee los danados.", "Saves JIP's extra data correctly and skips damaged data."),
    ("bCosaveKeep", MODS, "Al guardar, conserva los datos de plugins que el port no incluye.", "When saving, keeps data from plugins the port does not include."),
    ("bUIO", MODS, "UI Organizer incluido: suma al HUD y a los menus lo que traen los mods de interfaz.", "UI Organizer built in: adds what interface mods bring to the HUD and menus."),
    ("bMCM", MODS, "MCM incluido: el menu de ajustes que usan muchos mods. El mod MCM se instala aparte.", "MCM built in: the settings menu many mods use. Install the MCM mod separately."),
    ("bJGInstalled", MODS, "JohnnyGuitar NVSE incluido, con los comandos hechos hasta ahora. A prueba.", "JohnnyGuitar NVSE built in, with the commands done so far. In testing."),
    ("bJGEditorIDs", MODS, "Guarda el nombre interno de cada objeto, para la consola y los scripts.", "Keeps every object's editor name, for the console and scripts."),
    ("bNVSEExtractArgs", MODS, "Entiende las expresiones de xNVSE dentro de los comandos del juego.", "Understands xNVSE expressions inside the game's commands."),
    ("bNVSEErrorGuard", MODS, "Un error dentro del aviso de errores no se repite sin fin.", "An error inside a script's error handler does not repeat forever."),
    ("bNVSEImodCheck", MODS, "El aviso de fin de efecto de pantalla sale solo cuando corresponde.", "The end-of-screen-effect event fires only for real screen effects."),
    ("bNVSEInvRefCheck", MODS, "Un script con un objeto o una puerta incompletos no cierra el juego.", "A script given an incomplete item or door does not crash the game."),
    ("bNVSESizeCaps", MODS, "Pone un tope al tamano de listas y textos de los scripts.", "Caps the size of script lists and texts."),
    ("bNVSENullGuard", MODS, "Un script que lee una lista que no existe recibe 0 y el juego sigue.", "A script reading a missing list gets 0 and the game goes on."),
    ("bNVSECycleGuard", MODS, "Una lista que se contiene a si misma no agota la memoria.", "A list that holds itself does not run out of memory."),
    ("bNVSEListGuard", MODS, "Corta las listas de scripts que dan vueltas sin fin.", "Ends script lists that loop back on themselves."),
    ("bNVSEUISortPaths", MODS, "Ordena bien las listas de los menus de mods.", "Sorts the lists in mod menus correctly."),
];

fn entry(key: &str) -> &'static (&'static str, usize, &'static str, &'static str) {
    NVRS.iter().find(|e| e.0 == key).unwrap_or(&UNKNOWN)
}

/// El lugar en la lista: primero el grupo, después el orden de esta tabla.
pub(super) fn order(key: &str) -> usize {
    NVRS.iter().position(|e| e.0 == key).unwrap_or(NVRS.len())
}

pub(super) fn group(key: &str) -> usize {
    entry(key).1
}

pub(super) fn nvrs(key: &str) -> &'static str {
    let e = entry(key);
    super::tr(e.2, e.3)
}

/// Lo que se sabe de una opción de pruebas, medido en la consola.
#[derive(Clone, Copy)]
enum State {
    Factory,
    Better,
    #[allow(dead_code)]
    Startup,
    NoGain,
    Unclear,
    Worse,
    Untested,
    #[allow(dead_code)]
    Broken,
    LogOnly,
}
use State::*;

impl State {
    fn text(self) -> &'static str {
        let (es, en) = match self {
            Factory => (
                "Encendida de fabrica. Apagar solo para comparar",
                "On from the factory. Turn off only to compare",
            ),
            Better => (
                "Medida: sube los FPS, segun la zona",
                "Measured: raises FPS, depending on the area",
            ),
            Startup => (
                "Medida: mejora arranque y tirones, no los FPS",
                "Measured: better startup and stutters, same FPS",
            ),
            NoGain => (
                "Medida: sin mejora visible de FPS",
                "Measured: no visible FPS gain",
            ),
            Unclear => (
                "Medida una sola vez: resultado no claro",
                "Measured only once: unclear result",
            ),
            Worse => (
                "Medida: empeora. Conviene OFF",
                "Measured: worse. Best left OFF",
            ),
            Untested => ("Sin medir todavia", "Not measured yet"),
            Broken => (
                "Probada: todavia no funciona bien",
                "Tested: does not work well yet",
            ),
            LogOnly => (
                "Solo anota en el registro. No mejora los FPS",
                "Only writes to the log. Does not raise FPS",
            ),
        };
        super::tr(es, en)
    }
}

#[rustfmt::skip]
const TESTS: &[(&str, State, &str, &str)] = &[
    ("NVSW_TROZOS", Factory, "Pide la memoria de la placa en partes de tamano fijo, para evitar cierres por falta de lugar seguido.", "Takes graphics memory in fixed-size pieces, to avoid crashes when no large gap is left."),
    ("NVSW_CANALES_VISTA", Better, "La placa ordena los colores de cada textura sola, con shaders mas cortos.", "The GPU sorts each texture's colors by itself, with shorter shaders."),
    ("NVSW_OFFSETS_LOCAL", Unclear, "Guarda datos chicos de cada dibujo sin pedir memoria.", "Stores small data for each draw without asking for memory."),
    ("NVSW_LOTE_COMPARTIDO", NoGain, "Evita copiar los datos grandes de cada lote de dibujos.", "Avoids copying the large data of each batch of draws."),
    ("NVSW_MIPS_COMPACTOS", NoGain, "Evita una copia al subir texturas a la placa.", "Avoids one copy when sending textures to the GPU."),
    ("NVSW_ETAPAS_RAM", Factory, "Reusa desde la RAM los shaders ya preparados.", "Reuses shaders already prepared from RAM."),
    ("NVSW_PRECARGA_PAQUETE", Unclear, "Lee por adelantado hasta 2 MB de shaders guardados en la SD.", "Reads up to 2 MB of shaders saved on the SD card ahead of time."),
    ("NVSW_ALFA_MASCARA", Worse, "Otra forma de recortar hojas, rejas y pelo en los shaders.", "Another way for shaders to cut out leaves, fences and hair."),
    ("NVSW_TEXKILL_VECTOR", Unclear, "Decide de una vez si un punto se descarta, en lugar de por partes.", "Decides at once whether a pixel is dropped, instead of in parts."),
    ("NVSW_RIESGOS_LOCAL", NoGain, "Reusa entre envios las tablas que ordenan el trabajo de la placa.", "Reuses the tables that order the GPU's work between submits."),
    ("NVSW_GRUPO_LECTURA", NoGain, "Saltea revisiones en los datos que la placa solo lee.", "Skips checks on data the GPU only reads."),
    ("NVSW_BINDING_DIRECTO", NoGain, "Encuentra los datos de cada shader por posicion, sin buscarlos.", "Finds each shader's data by position, without a search."),
    ("NVSW_CONSTANTES", NoGain, "No vuelve a subir los datos de un shader si son iguales a los anteriores.", "Does not send a shader's data again when nothing changed."),
    ("NVSW_COMBINADAS", NoGain, "Recuerda las texturas ya resueltas dentro de la misma pasada.", "Remembers textures already resolved within the same pass."),
    ("NVSW_RESERVA_ETAPA", Untested, "Reserva lugar solo para las etapas de shader que se usan.", "Reserves room only for the shader stages in use."),
    ("NVSW_DEVOLVER_BLOQUES", Untested, "Devuelve juntos los bloques de ordenes, no de a uno.", "Returns command blocks together, not one by one."),
    ("NVSW_SUBIDAS_2M", Untested, "Guarda y reusa la memoria de las subidas de 1 a 2 MB.", "Keeps and reuses the memory of 1 to 2 MB uploads."),
    ("NVSW_INVALIDACION_INICIAL", Untested, "Evita limpiar dos veces la cache de la placa al empezar un envio.", "Avoids clearing the GPU cache twice when a submit starts."),
    ("NVSW_RETORNO", Untested, "Al volver de HOME ignora los botones hasta que los sueltes.", "Back from HOME, ignores held buttons until you release them."),
    ("NVSW_ZR_ESTIRADO", Untested, "Vuelve al disparo de antes, que puede unir dos toques rapidos.", "Brings back the old firing, which can merge two quick taps."),
    ("NVSW_GUARDADO_RAPIDO", Untested, "Guarda sin esperar a la SD: mas rapido, menos seguro si se corta.", "Saves without waiting for the SD: faster, less safe if it stops."),
    ("NVSW_RAYOS_PRFM", Untested, "Fisica: trae a la cache lo que van a necesitar los rayos.", "Physics: brings what the rays will need into the cache."),
    ("NVSW_EJES_FIJOS", Untested, "Fisica: codigo aparte para cada eje al mover objetos.", "Physics: separate code for each axis when moving objects."),
    ("NVSW_VELOCIDADES_PAR", NoGain, "Fisica: lee menos veces la velocidad de cada par de cuerpos.", "Physics: reads the speed of each pair of bodies fewer times."),
    ("NVSW_AABB_NEON", Untested, "Fisica: calcula varias cajas de choque a la vez.", "Physics: works out several collision boxes at once."),
    ("NVSW_APOYO_DIRECTO", Untested, "Fisica: llega directo a la cuenta del punto de contacto.", "Physics: goes straight to the contact point math."),
    ("NVSW_INVERSA_CAMARA", Untested, "Personajes: guarda una cuenta de la camara entre mallas.", "Characters: keeps one camera result between meshes."),
    ("NVSW_UNIR_PIEL", Untested,
        "Une pares opacos con las mismas filas.", "Join opaque pairs with equal rows."),
    ("NVSW_UNIR_CUENTA", Untested,
        "Cuenta uniones y descartes.", "Log joined pairs and misses."),
    ("NVSW_UNIR_COMPARA", Untested,
        "Compara vertices sin unir en GPU.", "Check vertices before GPU merging."),
    ("NVSW_FILAS_PIEL", Untested,
        "Reusa filas exactas del shader.", "Reuse exact shader rows."),
    ("NVSW_FILAS_CUENTA", Untested,
        "Cuenta matrices y descartes.", "Log matrix hits and misses."),
    ("NVSW_FILAS_COMPARA", Untested,
        "Compara los 48 bytes por hueso.", "Compare all 48 bytes per bone."),
    ("NVSW_POSE_QUIETA", Untested,
        "Reusa huesos y cajas sin cambios.", "Reuse unchanged bones and bounds."),
    ("NVSW_POSE_CUENTA", Untested,
        "Cuenta aciertos y descartes de pose.", "Log pose hits and misses."),
    ("NVSW_POSE_COMPARA", Untested,
        "Compara huesos y cajas bit a bit.", "Check bones and bounds bit by bit."),
    ("NVSW_FISICA_CUENTA", LogOnly, "Cuenta los cuerpos despiertos y los choques.", "Counts awake bodies and collisions."),
    ("NVSW_PERSONAJES", LogOnly, "Anota el trabajo que dan los personajes.", "Logs the work characters take."),
    ("NVSW_MALLAS", LogOnly, "Anota las mallas que se dibujan.", "Logs the meshes being drawn."),
    ("NVSW_SUBIDAS_CUENTA", LogOnly, "Cuenta los datos que se suben a la placa.", "Counts the data sent to the GPU."),
    ("NVSW_BARRERAS_CUENTA", LogOnly, "Cuenta las veces que la placa espera a terminar algo.", "Counts how often the GPU waits for something to finish."),
    ("NVSW_FALTANTES_ALFA", LogOnly, "Anota los dibujos con transparencia que no tenian el shader listo.", "Logs transparent draws whose shader was not ready."),
];

/// Para qué sirve una opción de pruebas y qué se sabe de ella.
pub(super) fn test(key: &str) -> (&'static str, &'static str) {
    TESTS
        .iter()
        .find(|e| e.0 == key)
        .map_or(("", ""), |e| (super::tr(e.2, e.3), e.1.text()))
}

/// Siempre dos renglones, cortados entre palabras, para que lo de abajo no salte.
pub(super) fn two_lines(text: &str) -> String {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let last = lines.len() - 1;
        if lines[last].len() + 1 + word.len() > super::COLUMNS {
            lines.push(String::new());
        }
        let last = lines.len() - 1;
        lines[last].push(' ');
        lines[last].push_str(word);
    }
    lines.resize(lines.len().max(2), String::new());
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_ascii_and_takes_two_lines() {
        let texts = NVRS
            .iter()
            .map(|e| (e.0, e.2, e.3))
            .chain(TESTS.iter().map(|e| (e.0, e.2, e.3)));
        for (key, es, en) in texts {
            for text in [es, en] {
                assert!(text.is_ascii() && text.ends_with('.'), "{key}: {text}");
                assert_eq!(two_lines(text).lines().count(), 2, "{key}: {text}");
            }
            assert_ne!(es, en, "{key}");
        }
        assert!(
            NVRS.windows(2).all(|w| w[0].1 <= w[1].1),
            "un grupo quedo partido"
        );
        assert_eq!(GROUPS.len(), OTHER + 1);
        for (i, e) in NVRS.iter().enumerate() {
            assert_eq!(order(e.0), i, "repetida: {}", e.0);
        }
        assert_eq!((order("bNueva"), group("bNueva")), (NVRS.len(), OTHER));
    }
}
