# Origen

Copia de `app/thirdparty/uam` de renut-nx (banjo-nx / SwitchWakerHD sobre devkitPro/uam 1.1.0 `5a5afc2`),
tomada el 16/12/2026 para el plan 6b (E1, `switch/PLAN-DEKO3D.md`). Sus cambios están en `PATCHES.md` y en
`docs/deko3d-shader-optimisations.md` de renut-nx.

Licencias: uam (fincs) zlib (`LICENSE`); `mesa-imported/` MIT (Mesa); los parches de SwitchWakerHD MPL-2.0; los
pases de banjo-nx MIT. Créditos: fincs (uam, deko3d), Mesa/nouveau, SwitchWakerHD, banjo-nx, renut-nx (masterspike52).

Agregado de nv-rs switch: `dkp_uam.cpp` (la API C que enlaza `crates/wgpu-dk`) y el bloque final de
`CMakeLists.txt` (`NVSW_DKP_UAM`). Se compila con `switch/scripts/build_uam_renut.sh`.

Adaptación parcial de renut-nx, renut_nx_ultimate_base, 760533886
(ports 2165/2187, Unleashed Recompiled, unleashed-deko3d y dmc_devil-nx).
Auxiliares de vida de valores y registros fijos de la serie intermedia
(fnxf_xiii, pgr3-nx) y búsqueda de fusiones del 41, de la copia del 28/12.
Se mantienen las licencias de los archivos de destino, zlib para uam
y MIT para Mesa/nouveau, incluido nv50_ir_peephole_order.inl. Se conservan
los cambios previos de SwitchWakerHD (MPL-2.0) y banjo-nx (MIT).
Para los cambios locales y sus opciones ver PATCHES.md.
