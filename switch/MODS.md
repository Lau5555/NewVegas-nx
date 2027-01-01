# Mods on the Switch port

[English](#english) · [Español](#español)

## English

Mods go in a folder of their own, next to `Data`, and are turned on from the main menu. Nothing is copied into
`Data`, so removing a mod is just turning it off.

**You need build b261 or newer.** The recommended first install (b257) does not have this: install it, then update
to the newest build on the [releases page](https://github.com/Lau5555/NewVegas-nx/releases). **Do not use mods on
b260:** the game closes at start.

### Install a mod

1. Close the game and copy your `Saves` folder somewhere safe.
2. Unpack the mod **on your PC**. If it has an installer with options (FOMOD), choose them there, with a mod
   manager, and take the final files.
3. On the SD card, open `switch/fnv-game-link/` and look for the `mods` folder, next to `Data`. The game makes it
   the first time it starts; you can also make it yourself.
4. Give each mod its own folder in `mods`. Inside goes what the mod would put in `Data`:

   ```
   switch/fnv-game-link/
   ├── FalloutNV.exe
   ├── Data/
   └── mods/
       ├── My texture mod/
       │   └── textures/
       └── My quest mod/
           ├── MyQuest.esp
           ├── MyQuest.bsa
           └── meshes/
   ```

5. Start the game and open **Mods** in the main menu. A new mod is listed in grey: it is off.
6. Turn it on and wait for **Mods saved**.
7. Close the game and open it again. Changes apply on the next start.

If the mod's ZIP has a `Data` folder inside, or everything inside one extra folder, you can leave it that way.

### Buttons on the Mods page

| Switch button | What it does |
|---|---|
| B (bottom) | Turns the mod on or off |
| Y (left) | Moves it up |
| X (top) | Moves it down |
| A (right) | Goes back |

### Order

- When two mods change the same thing, **the lower one wins**.
- Put the mod that others need (its "master") **above** them.
- Loose files in an active mod win over the game's `.bsa` files. You don't need *archive invalidation*.
- The game keeps the order in `mods/orden.txt`. Don't edit or delete that file: use the Mods page.

### What works

| Mod | Works? |
|---|---|
| `.esp`, `.esm` and `.bsa` files | Yes |
| Loose textures, models, sounds, music and menus | Yes |
| Mods that need xNVSE, JIP LN NVSE or UI Organizer (UIO) | Often: they are built into the port. **Don't copy their `.dll`** |
| Mods with The Mod Configuration Menu (MCM) | Its plugin is built in, but it has not been tested on the console |
| Mods that need JohnnyGuitar NVSE | Not yet: only part of it is built, and it is off |
| Mods that need any other `.dll` (NVSE plugins) | No |
| ENB, ReShade, 4GB patcher and other Windows programs | No |

### If something goes wrong

- **The game doesn't start:** take the last mod you added out of `mods`. If it still doesn't start, add the line
  `NVSW_MODS=0` to `switch/nv-rs-switch/entorno.txt`: the game starts without any mod. Remove the line to use
  them again.
- **The mod isn't on the list:** check that it is in `mods/<name>/` and not inside `Data`, and that it is unpacked.
- **It's on but does nothing:** restart the game. Then open `log.txt`, in the same folder as `entorno.txt`, and
  search for `[mods]`: it says which mods are in use and which file is missing (`no se carga: falta ...`).
- **An old save breaks:** don't turn off a mod you have already saved with. Go back to the save you copied.

Add mods one at a time and play a little before adding the next one.

### Speed

Mods cost more here than on a PC. No mod has been measured with and without it on the same route yet, so this is
an estimate:

| Cost | Kind of mod |
|---|---|
| Low | Text, prices, recipes, small fixes, one weapon or outfit |
| Medium | New places, quests, interface, textures of about the original size |
| High | Many people or enemies, more grass or objects, 2K/4K textures, scripts that never stop |

Large textures also use memory the console doesn't have to spare: choose the smallest version.

### Tested

| Mod | Build | Result |
|---|---|---|
| The Living Desert 2.7.3 | b261 | Starts, loads and its people show up. Cost: high. Outdoors, mostly 20 to 36 FPS, with drops to 10–15 near the Mojave Outpost; how much is the mod's is not known. Needs the four story DLCs and Gun Runners' Arsenal. A long playthrough is still missing. |

Tried one? [Tell us](https://github.com/Lau5555/NewVegas-nx/issues): name and version, build, whether it starts
and loads, and the FPS on the same route with and without it.

---

## Español

Los mods van en una carpeta propia, al lado de `Data`, y se activan desde el menú principal. Nada se copia dentro
de `Data`: para sacar un mod alcanza con apagarlo.

**Hace falta la build b261 o una más nueva.** La que se recomienda para instalar por primera vez (b257) no lo
trae: instalala y después actualizá a la más nueva de la
[página de versiones](https://github.com/Lau5555/NewVegas-nx/releases). **En la b260 no uses mods:** el juego se
cierra al abrir.

### Instalar un mod

1. Cerrá el juego y guardá una copia de tu carpeta `Saves`.
2. Descomprimí el mod **en la PC**. Si trae un instalador con opciones (FOMOD), elegilas ahí con un gestor de mods
   y usá los archivos finales.
3. En la SD, abrí `switch/fnv-game-link/` y buscá la carpeta `mods`, al lado de `Data`. El juego la crea la primera
   vez que abre; también podés crearla vos.
4. Poné cada mod en su propia carpeta dentro de `mods`, con lo que iría en `Data`:

   ```
   switch/fnv-game-link/
   ├── FalloutNV.exe
   ├── Data/
   └── mods/
       ├── Mi mod de texturas/
       │   └── textures/
       └── Mi mod de misiones/
           ├── MiMision.esp
           ├── MiMision.bsa
           └── meshes/
   ```

5. Abrí el juego y entrá en **Mods**, en el menú principal. Un mod nuevo aparece en gris: está apagado.
6. Activalo y esperá el aviso **Mods saved**.
7. Cerrá el juego y volvé a abrirlo. Los cambios valen desde el arranque siguiente.

Si el ZIP del mod trae una carpeta `Data` adentro, o todo dentro de una carpeta de más, podés dejarlo así.

### Botones de la página Mods

| Botón de la Switch | Qué hace |
|---|---|
| B (abajo) | Activa o desactiva el mod |
| Y (izquierda) | Lo sube en la lista |
| X (arriba) | Lo baja en la lista |
| A (derecha) | Vuelve |

### Orden

- Si dos mods cambian lo mismo, **gana el que está más abajo**.
- El mod que otros necesitan (su «maestro») va **más arriba** que ellos.
- Los archivos sueltos de un mod activo le ganan a los `.bsa` del juego. No hace falta *archive invalidation*.
- El juego guarda el orden en `mods/orden.txt`. No lo edites ni lo borres: usá la página Mods.

### Qué funciona

| Mod | ¿Sirve? |
|---|---|
| Archivos `.esp`, `.esm` y `.bsa` | Sí |
| Texturas, modelos, sonidos, música y menús sueltos | Sí |
| Mods que piden xNVSE, JIP LN NVSE o UI Organizer (UIO) | Muchas veces: ya vienen en el port. **No copies sus `.dll`** |
| Mods con The Mod Configuration Menu (MCM) | Su complemento viene incluido, pero no se probó en la consola |
| Mods que piden JohnnyGuitar NVSE | Todavía no: hay sólo una parte, y viene apagada |
| Mods que piden cualquier otro `.dll` (complementos de NVSE) | No |
| ENB, ReShade, el parche de 4 GB y otros programas de Windows | No |

### Si algo sale mal

- **El juego no abre:** sacá de `mods` el último mod que agregaste. Si sigue sin abrir, agregá la línea
  `NVSW_MODS=0` en `switch/nv-rs-switch/entorno.txt`: el juego arranca sin ningún mod. Para volver a usarlos,
  borrá la línea.
- **El mod no está en la lista:** fijate que esté en `mods/<nombre>/`, no dentro de `Data`, y descomprimido.
- **Está activado y no hace nada:** reiniciá el juego. Después abrí `log.txt`, en la misma carpeta que
  `entorno.txt`, y buscá `[mods]`: dice qué mods se usan y qué archivo falta (`no se carga: falta ...`).
- **Una partida vieja se rompe:** no apagues un mod con el que ya guardaste. Volvé a la partida que copiaste.

Agregá los mods de a uno y jugá un rato antes de sumar otro.

### Rendimiento

Acá los mods pesan más que en una PC. Todavía no se midió ninguno con y sin él en el mismo recorrido, así que esto
es una estimación:

| Peso | Tipo de mod |
|---|---|
| Bajo | Textos, precios, recetas, arreglos chicos, un arma o una armadura |
| Medio | Lugares nuevos, misiones, interfaz, texturas de tamaño parecido al original |
| Alto | Muchos personajes o enemigos, más pasto u objetos, texturas 2K/4K, scripts que no paran |

Las texturas grandes también usan memoria que a la consola no le sobra: elegí la versión más chica.

### Probados

| Mod | Build | Resultado |
|---|---|---|
| The Living Desert 2.7.3 | b261 | Abre, carga y aparecen sus personajes. Peso: alto. En el exterior, casi siempre entre 20 y 36 FPS, con bajones a 10–15 cerca del Puesto del Mojave; no se sabe cuánto es por el mod. Pide los cuatro DLC de historia y Gun Runners' Arsenal. Falta una partida larga. |

¿Probaste uno? [Contanos](https://github.com/Lau5555/NewVegas-nx/issues): nombre y versión, build, si abre y carga,
y los FPS en el mismo recorrido con y sin el mod.
