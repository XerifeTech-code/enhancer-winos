"""Gera os planos de fundo do Enhancer WinOS em PNG (2560x1440)."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image

W, H = 2560, 1440
OUT = Path(__file__).parent


def hexrgb(h):
    h = h.lstrip('#')
    return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], dtype=np.float32) / 255


yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
DIAG = np.hypot(W, H)


def blob(img, cx, cy, raio, cor):
    """Mancha suave como radial-gradient(circle at cx cy, cor 0, transparent raio)."""
    d = np.hypot(xx - cx * W, yy - cy * H) / (raio * DIAG / np.sqrt(2))
    a = np.clip(1 - d, 0, 1) ** 1.6
    return img * (1 - a[..., None]) + hexrgb(cor) * a[..., None]


FUNDOS = {
    'aurora-coral': ('#0b0f2a', [(.30, .78, .28, '#ffb347'), (.50, .95, .40, '#00c6ff'), (.70, .25, .42, '#7b2ff7'), (.15, .25, .36, '#ff5f6d')]),
    'oceano-neon': ('#031026', [(.60, .60, .35, '#7209b7'), (.80, .20, .45, '#0077ff'), (.20, .80, .38, '#00f5d4')]),
    'lima-eletrica': ('#06140f', [(.60, .15, .30, '#1e90ff'), (.78, .72, .40, '#00d4a0'), (.25, .30, .34, '#a8ff3e')]),
    'ametista': ('#10002b', [(.60, .15, .40, '#5a189a'), (.75, .65, .38, '#ff4d9d'), (.30, .30, .35, '#c77dff')]),
    'citrico': ('#2b0a0a', [(.60, .92, .30, '#f72585'), (.20, .70, .40, '#ff6b35'), (.80, .30, .30, '#ffe66d')]),
}


def gerar(nome):
    base, blobs = FUNDOS[nome]
    img = np.ones((H, W, 3), np.float32) * hexrgb(base)
    for cx, cy, r, c in blobs:
        img = blob(img, cx, cy, r, c)
    img += (np.random.default_rng(7).random((H, W, 1)) - .5) / 255 * 3  # leve granulado, evita faixas
    arq = OUT / f'{nome}.png'
    Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).save(arq)
    return arq


if __name__ == '__main__':
    nomes = sys.argv[1:] or list(FUNDOS)
    for n in nomes:
        print(gerar(n))
