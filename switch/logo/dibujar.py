#!/usr/bin/env python3
"""Dibuja la pantalla de créditos del arranque (`loading_screen_nvrs.dds`).

Todo sale de este guion: no usa imágenes del juego. Letra: URW Gothic (fonts-urw-base35).
Uso: dibujar.py <salida.dds> [vista.png]
"""
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H = 1820, 1024  # 16:9; el juego estira 1024x512 a toda la pantalla
LETRA = "/usr/share/fonts/opentype/urw-base35/URWGothic-%s.otf"
azar = np.random.default_rng(2281)


def nubes(ancho, alto, pasos, base_x=3, base_y=3):
    """Ruido suave sumado en varias escalas, de 0 a 1."""
    total = np.zeros((alto, ancho), np.float32)
    peso = 1.0
    for n in range(pasos):
        chico = azar.random((base_y * 2**n + 1, base_x * 2**n + 1), np.float32)
        capa = Image.fromarray(chico).resize((ancho, alto), Image.BICUBIC)
        total += np.asarray(capa) * peso
        peso *= 0.55
    return (total - total.min()) / (total.max() - total.min())


def mezcla(a, b, t):
    return np.asarray(a, np.float32) * (1 - t[..., None]) + np.asarray(b, np.float32) * t[..., None]


y, x = np.mgrid[0:H, 0:W].astype(np.float32)
horizonte = int(H * 0.70)

# Cielo: azul gastado arriba, crema cerca del horizonte, con nubes.
cielo = mezcla((120, 125, 150), (226, 208, 168), np.clip(y / horizonte, 0, 1) ** 0.9)
n = np.clip((nubes(W, H, 7, 3, 5) - 0.42) * 2.6, 0, 1)
img = cielo * (1 - n[..., None] * 0.75) + np.array((246, 236, 208), np.float32) * n[..., None] * 0.75

# Sierras: tres perfiles, cada vez más cerca y más oscuros.
for alto, base, color, detalle in (
    (120, 0.70, (176, 152, 116), 4),
    (85, 0.715, (146, 119, 82), 6),
    (40, 0.735, (118, 92, 58), 9),
):
    perfil = nubes(W, 8, 7, detalle, 1)[4]
    borde = H * base - (perfil - 0.25) * alto
    dentro = np.clip(y - borde[None, :], 0, 1)
    sombra = 0.86 + 0.28 * nubes(W, H, 7, 12, 10)
    img = img * (1 - dentro[..., None]) + np.array(color, np.float32) * sombra[..., None] * dentro[..., None]

# Suelo: más grueso cuanto más cerca.
suelo = np.clip((y - H * 0.745) / 6, 0, 1)
prof = np.clip((y - H * 0.745) / (H * 0.255), 0, 1)
grano = nubes(W, H, 9, 5, 14)
tierra = mezcla((172, 140, 92), (112, 84, 50), prof) * (0.62 + 0.72 * grano)[..., None]
img = img * (1 - suelo[..., None]) + tierra * suelo[..., None]

# Foto vieja: todo hacia el sepia, manchas y grano.
gris = img @ np.array((0.3, 0.59, 0.11), np.float32)
img = img * 0.62 + gris[..., None] * np.array((1.06, 0.96, 0.74), np.float32) * 0.38
img *= (0.88 + 0.2 * nubes(W, H, 6, 4, 3))[..., None]
img += azar.normal(0, 5, (H, W, 1)).astype(np.float32)
hoja = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8))

# Texto.
lapiz = Image.new("L", (W, H), 0)
d = ImageDraw.Draw(lapiz)


def letra(tam, peso="Demi"):
    return ImageFont.truetype(LETRA % peso, tam)


def centrado(yy, texto, tam, peso="Demi", aire=0):
    f = letra(tam, peso)
    ancho = sum(d.textlength(c, f) + aire for c in texto) - aire
    px = (W - ancho) / 2
    if not aire:
        d.text((px, yy), texto, 255, f)
        return
    for c in texto:
        d.text((px, yy), c, 255, f)
        px += d.textlength(c, f) + aire


centrado(118, "NV-RS", 210, aire=14)
for yy in (352, 424):
    d.rectangle((560, yy, W - 560, yy + 4), fill=255)
centrado(367, "for Nintendo Switch", 46, "Book", aire=9)
centrado(456, "nv-rs by slaterain and contributors", 43)
centrado(510, "Native game code by phase-1ne and contributors", 43)
centrado(564, "Switch port by Lau5555", 43)

izq, der, arriba, abajo = 300, W - 300, 650, 870
for px in (izq, der):
    d.rectangle((px - 2, arriba, px + 2, abajo), fill=255)
for yy in (arriba, abajo):
    d.rectangle((izq, yy - 2, der, yy + 2), fill=255)
for i, linea in enumerate((
    "This port is free. If you paid for it, ask for a refund.",
    "No game files are included: you need your own copy of the game.",
    "Not affiliated with or endorsed by Bethesda Softworks,",
    "ZeniMax Media, Obsidian Entertainment or Nintendo.",
)):
    centrado(672 + i * 46, linea, 35)

# Tinta gastada, con un halo claro para que se lea sobre el suelo.
halo = lapiz.filter(ImageFilter.GaussianBlur(16)).point(lambda v: min(255, int(v * 1.5)))
hoja = Image.composite(Image.new("RGB", (W, H), (222, 200, 156)), hoja, halo.point(lambda v: int(v * 0.62)))
gasto = np.clip(0.80 + 0.35 * nubes(W, H, 8, 20, 12), 0, 0.96)
tinta = Image.fromarray((np.asarray(lapiz, np.float32) * gasto).astype(np.uint8))
hoja = Image.composite(Image.new("RGB", (W, H), (20, 14, 9)), hoja, tinta)

# Marco de tele vieja: esquinas redondas, borde irregular y sombra.
marco = Image.new("L", (W, H), 0)
ImageDraw.Draw(marco).rounded_rectangle((44, 26, W - 44, H - 44), 105, fill=255)
suave = np.asarray(marco.filter(ImageFilter.GaussianBlur(9)), np.float32) / 255
suave = np.clip((suave + (nubes(W, H, 8, 30, 18) - 0.5) * 0.45 - 0.35) * 3.2, 0, 1)
sombra = np.asarray(marco.filter(ImageFilter.GaussianBlur(95)), np.float32) / 255
luz = suave * np.clip(sombra * 1.35 - 0.22, 0.05, 1)
img = np.asarray(hoja, np.float32) * luz[..., None] + np.array((3, 4, 4), np.float32) * (1 - luz[..., None])

# Pelusas y rayitas.
sucio = Image.new("L", (W, H), 0)
d = ImageDraw.Draw(sucio)
for _ in range(90):
    px, py, r = azar.integers(60, W - 60), azar.integers(40, H - 60), azar.uniform(0.8, 3.2)
    d.ellipse((px - r, py - r, px + r, py + r * azar.uniform(0.5, 1.6)), fill=int(azar.integers(90, 210)))
img *= 1 - (np.asarray(sucio, np.float32) / 255 * 0.8)[..., None]

final = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).resize((1024, 512), Image.LANCZOS)
final.save(sys.argv[1], pixel_format="DXT1")
if len(sys.argv) > 2:
    Image.open(sys.argv[1]).convert("RGB").resize((1280, 720), Image.LANCZOS).save(sys.argv[2])
