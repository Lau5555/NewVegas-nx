<p align="center">
  <img src="media/logo-nx.jpg" alt="NewVegas-nx logo: a Pip-Boy-style handheld with Switch controllers, showing an NCR Ranger and the Lucky 38" width="320">
</p>

<h1 align="center">NewVegas-nx</h1>

[![Download](https://img.shields.io/github/v/release/Lau5555/NewVegas-nx?include_prereleases&label=Download&color=brightgreen)](https://github.com/Lau5555/NewVegas-nx/releases)
[![Rust](https://img.shields.io/badge/Rust-2021_edition-orange.svg)](https://www.rust-lang.org/)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](../LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Nintendo_Switch-e60012.svg)](#play-it)
[![Discord](https://img.shields.io/badge/Discord-join-5865F2.svg?logo=discord&logoColor=white)](https://discord.gg/fn6cyHMm4S)

**Fallout: New Vegas on the Nintendo Switch, rebuilt in Rust.**

NewVegas-nx is a port of [nv-rs](https://github.com/slaterain/nv-rs) for consoles with Atmosphère. It runs
the game from your own copy's files and draws directly with deko3d. The goal: a stable **30 FPS without
overclocking**.

> [!IMPORTANT]
> NewVegas-nx is an independent project, not affiliated with or endorsed by Bethesda Softworks, ZeniMax
> Media, Obsidian Entertainment, Microsoft or Nintendo. It contains no game files; you need your own
> legally obtained copy of the game. See [LEGAL.md](../LEGAL.md).

| Goodsprings | Vikki and Vance casino | Pip-Boy |
|---|---|---|
| ![Goodsprings at night](../switch/capturas/goodsprings.jpg) | ![The casino in Primm, with residents](../switch/capturas/casino.jpg) | ![The Pip-Boy](../switch/capturas/pipboy.jpg) |

---

## Play it

**New install: [download b257](https://github.com/Lau5555/NewVegas-nx/releases/tag/switch-b257)**, the
recommended test build.

1. Copy the `switch` folder from the ZIP to your SD card.
2. Copy your own `FalloutNV.exe` and `Data` folder to `switch/fnv-game-link/`.
3. Hold **R** while opening a game, then choose **nvswitch**. Don't start it from the album.

**Already installed?** Newest test build: [![Newest test build](https://img.shields.io/github/v/release/Lau5555/NewVegas-nx?include_prereleases&filter=switch-b*&label=&color=brightgreen)](https://github.com/Lau5555/NewVegas-nx/releases)
It is the first one on the [releases page](https://github.com/Lau5555/NewVegas-nx/releases). Its notes say which files to replace, what changed
and the recommended settings. From b284 on, **Update** in the main menu downloads and installs it without a PC.

**b287 is new and only briefly tested**, on a Switch Lite. It fixes the broken menus of b286. Back up your
`nvswitch.nro` and saves first, or stay on [b284](https://github.com/Lau5555/NewVegas-nx/releases/tag/switch-b284), the more tested update.

Save in a new slot, wait a few seconds before closing the game, and keep a copy of your `Saves` folder.

## Where it stands

**Playable, but still slow.** The current stage is optimization and fixes.

| | What | Today |
| :---: | --- | --- |
| ✅ | **The game on Switch** | The open world, combat, V.A.T.S., dialogue, the Pip-Boy, saves, sound, radio and the controller. |
| ✅ | **Native code** | 47,513 of the game's 47,770 functions (99%) run as native Rust, nearly all from phase-1ne's work. |
| ✅ | **Native graphics** | Draws directly with deko3d, the Switch's own low-level graphics library. |
| ✅ | **Quick menu** | Change image and performance options inside the game, in English or Spanish. |
| ✅ | **Update from the game** | Finds, downloads and installs new builds from the main menu. |
| 🔨 | **Optimization** | Now: fewer hitches, faster combat and faster drawing, on the way to a stable 30 FPS. |
| 🔨 | **Fixes** | Now: occasional crashes, memory use on long sessions and image glitches. |
| ✅ | **Languages** | Choose text and voices separately, with the files from your own copy. |
| 🔨 | **Motion controls** | Optional: aim, swing, throw and grab with the Joy-Con, from the new Tweaks page. |
| 🔨 | **Per-hand vibration** | Optional: each Joy-Con reacts to what happens in the game. |
| 🔨 | **Safe Mode** | Optional: no blood or gore, and modest clothing. It doesn't cover everything yet. |
| 🔨 | **Mod support** | Started: commands used by MCM and JAM, not yet tested on a console. |
| ⬜ | **Tale of Two Wastelands (TTW)** | Planned. |
| ⬜ | **Co-op** | Planned. |

✅ means working, not free of bugs. 🔨 is in progress. ⬜ is for the future.

## How fast it is

Without overclocking. Places and builds differ, so the two columns don't compare directly.

| Where | b257 | b269, one run |
|---|---|---|
| Outdoors | 24–29 FPS | 26 FPS |
| Indoors | 15–37 FPS | 23–28 FPS |
| Small fights | 12–17 FPS | 18 FPS |
| Very large fights | 8–13 FPS | not measured |

The b269 run used two optional performance settings.

## Known problems

- Combat is the slowest part, and large fights drop well below 30 FPS.
- Hitches when entering new areas, saving or opening loot, and occasional crashes.
- The sky is too bright when HDR is off.

## Debug menu

1. Load a **test save** first, and keep a separate copy of your real ones.
2. Hold **L + R + −** to open the quick menu.
3. Press **R** until you reach the **Debug** tab (L goes back).
4. **Up / Down** choose, **ZL / ZR** jump a page, **A** runs the action. **B** or **L + R + −** closes it.

It has fast travel, god mode, walking through walls, free camera, time of day, caps and XP. You can add your
own lines to `sdmc:/switch/nv-rs-switch/debug.txt` as `Label | console command`, then restart the game.

**Careful:** these are the game's own console commands. Travelling to the DLC areas can break quests, and
`killall` can also kill friendly characters.

---

## How it's made

Like nv-rs, this port is built largely with AI coding agents. Changes are measured on a real console.

## Get involved

- **Play and report:** [open an issue](https://github.com/Lau5555/NewVegas-nx/issues), in English or Spanish,
  with the build, the place, what happened and a screenshot if you can.
- **Chat** on the project's [Discord](https://discord.gg/fn6cyHMm4S).
- **Support** the project on Ko-fi: coming soon.
- **Read the code:** the [current branch](https://github.com/Lau5555/NewVegas-nx/tree/local/switch-phase-b222),
  its [technical notes](https://github.com/Lau5555/NewVegas-nx/blob/local/switch-phase-b222/switch/README.md)
  and its [work log](https://github.com/Lau5555/NewVegas-nx/blob/local/switch-phase-b222/switch/PLAN-HILO-PRINCIPAL.md)
  (in Spanish).

## En español

Es Fallout: New Vegas en la Switch, para consolas con Atmosphère. **Se puede jugar, pero todavía va lento.**
Ahora estamos en la etapa de optimización y arreglos; la meta es 30 FPS estables sin overclock. A futuro:
soporte de mods, Tale of Two Wastelands y cooperativo.

Para instalarlo por primera vez, bajá la [b257](https://github.com/Lau5555/NewVegas-nx/releases/tag/switch-b257).
Si ya lo tenés, la prueba más nueva es [![Prueba más nueva](https://img.shields.io/github/v/release/Lau5555/NewVegas-nx?include_prereleases&filter=switch-b*&label=&color=brightgreen)](https://github.com/Lau5555/NewVegas-nx/releases): es la primera de la
[página de versiones](https://github.com/Lau5555/NewVegas-nx/releases). Sus notas dicen qué archivos reemplazar, qué cambió y qué ajustes conviene usar.
Desde la b284, **Update** en el menú principal la baja e instala sin la PC.

La b287 corrige los menús rotos de la b286 y deja elegir el idioma de los textos y las voces por separado. **Sólo tuvo
una prueba corta**, en una Switch Lite: guardá antes una copia de tu `nvswitch.nro` y de tus partidas, o quedate en la
[b284](https://github.com/Lau5555/NewVegas-nx/releases/tag/switch-b284), que está más probada.

No incluye archivos del juego: hace falta tu propia copia. Guardá siempre en una ranura nueva. Si encontrás una
falla, [avisá acá](https://github.com/Lau5555/NewVegas-nx/issues) o en el [Discord](https://discord.gg/fn6cyHMm4S). Ko-fi: próximamente.

En el **menú debug** (**L + R + −**, y **R** hasta la pestaña Debug) usá una partida de prueba: viajar a los DLC
puede romper misiones y `killall` también puede matar personajes amigos.

## Thanks

This port exists because of the work of:

- **[slaterain](https://github.com/slaterain)**, creator of [nv-rs](https://github.com/slaterain/nv-rs), the
  Rust engine this port is built on. The style of this page also comes from nv-rs.
- **[phase-1ne](https://github.com/phase-1ne)**, whose [nv-rs fork](https://github.com/phase-1ne/nv-rs)
  provided nearly all of the native code used here. That work continues in the
  [Mojave Conservation Initiative](https://github.com/phase-1ne/mojave-ci).
- **The people who worked with phase-1ne on that fork:** [5omeOtherGuy](https://github.com/5omeOtherGuy),
  [Bipboop-beep](https://github.com/Bipboop-beep), scorpia,
  [pt3r-dot-dev](https://github.com/pt3r-dot-dev), [rubengarciavilches](https://github.com/rubengarciavilches),
  [LuMarans30](https://github.com/LuMarans30), [sonicrules1234](https://github.com/sonicrules1234) and
  [grazelandsnomad](https://github.com/grazelandsnomad).

And personal thanks to:

- **AuramTheWolf**, for her contagious enthusiasm.
- **Mom and lil' bro**, for helping and supporting me.

nv-rs also builds in work by other mod authors; see [its credits](../README.md#credits).

## Legal and license

Original code is licensed under the [GNU GPL v3 or later](../LICENSE). Fallout and Fallout: New Vegas are
trademarks of their respective owners. Read [LEGAL.md](../LEGAL.md) for the full notice.
