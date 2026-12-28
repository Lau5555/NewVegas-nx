# Origen

Copia de `app/thirdparty/uam` de renut-nx (banjo-nx / SwitchWakerHD sobre devkitPro/uam 1.1.0 `5a5afc2`),
tomada el 16/12/2026 para el plan 6b (E1, `switch/PLAN-DEKO3D.md`). Sus cambios están en `PATCHES.md` y en
`docs/deko3d-shader-optimisations.md` de renut-nx.

Licencias: uam (fincs) zlib (`LICENSE`); `mesa-imported/` MIT (Mesa); los parches de SwitchWakerHD MPL-2.0. Los
pases marcados «banjo-nx» son de ChanseyIsTheBest (banjo-nx es el nombre anterior de renut-nx); renut-nx no indica
una licencia aparte para ellos y el resto de su carpeta `app/` es GPL-3.0, compatible con este port.
Créditos: fincs (uam, deko3d), Mesa/nouveau, SwitchWakerHD, ChanseyIsTheBest (renut-nx), masterspike52 (reNut).

Agregado de nv-rs switch: `dkp_uam.cpp` (la API C que enlaza `crates/wgpu-dk`) y el bloque final de
`CMakeLists.txt` (`NVSW_DKP_UAM`). Se compila con `switch/scripts/build_uam_renut.sh`.
