"""Dibuja el logo de Rumbix. Requiere: pip install fonttools brotli
La X son las dos curvas de una mezcla: una canción baja mientras la otra sube."""
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen

AQUI = Path(__file__).parent
TINTA, CREMA, AMBAR, TURQUESA, ROSADO = "#0f1c1e", "#fff1db", "#ffb829", "#19b8a6", "#ff3f7f"
f = TTFont(AQUI.parent / "ventana/ui/anybody.woff2")
f = instantiateVariableFont(f, {"wght": 850, "wdth": 125})
gs, cmap, hmtx, kern = f.getGlyphSet(), f.getBestCmap(), f["hmtx"], -14

def letras(t):
    """Contornos del texto: (trazo svg, ancho). Línea base en y=0, hacia arriba negativo."""
    x, d = 0, ""
    for c in t:
        g = cmap[ord(c)]
        p = SVGPathPen(gs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
        gs[g].draw(TransformPen(p, (1, 0, 0, -1, x, 0)))
        d += p.getCommands()
        x += hmtx[g][0] + kern
    return d, x

b = BoundsPen(gs); gs[cmap[ord("x")]].draw(b); XH = b.bounds[3]

def equis(x, y, w, h, g, baja, sube, corte):
    """Dos curvas de cruce en una caja w × h con trazo g. `corte` separa la que pasa por debajo."""
    a, z, i, j = y + g / 2, y + h - g / 2, x + w * .5, x + w * .5
    abajo = f"M{x:.1f} {a:.1f}H{x+w*.1:.1f}C{i:.1f} {a:.1f} {j:.1f} {z:.1f} {x+w*.9:.1f} {z:.1f}H{x+w:.1f}"
    arriba = f"M{x:.1f} {z:.1f}H{x+w*.1:.1f}C{i:.1f} {z:.1f} {j:.1f} {a:.1f} {x+w*.9:.1f} {a:.1f}H{x+w:.1f}"
    k = f'fill="none" stroke-width="{g:.1f}"'
    m = f"m{int(x)}{int(y)}{int(w)}"
    return (f'<mask id="{m}" maskUnits="userSpaceOnUse" x="{x-g:.0f}" y="{y-g:.0f}" width="{w+2*g:.0f}" height="{h+2*g:.0f}">'
            f'<path d="M{x-g:.0f} {y-g:.0f}h{w+2*g:.0f}v{h+2*g:.0f}h-{w+2*g:.0f}z" fill="#fff"/><path d="{arriba}" fill="none" stroke="#000" stroke-width="{g+2*corte:.1f}"/></mask>'
            f'<g mask="url(#{m})"><path d="{abajo}" {k} stroke="{baja}"/></g><path d="{arriba}" {k} stroke="{sube}"/>')

def svg(w, h, cuerpo, titulo="Rumbix"):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0f} {h:.0f}" role="img" aria-label="{titulo}"><title>{titulo}</title>{cuerpo}</svg>\n'

def nombre(color, baja, sube, x=0, y=0, e=1.0):
    d, w = letras("Rumbi")
    g = XH * .31
    q = XH * 1.28
    s = f'<g transform="translate({x:.1f} {y:.1f}) scale({e:.4f})"><path d="{d}" fill="{color}"/>{equis(w + 78, -XH, q, XH, g, baja, sube, g * .2)}</g>'
    return s, (w + 78 + q) * e

ALTO = f["OS/2"].sCapHeight + 40
def logo(n, *c):
    s, w = nombre(*c, x=0, y=ALTO)
    (AQUI / n).write_text(svg(w, ALTO + 12, s))
logo("logo-sobre-oscuro.svg", CREMA, AMBAR, TURQUESA)
logo("logo-sobre-claro.svg", TINTA, "#e08a00", "#0b8577")
logo("logo-una-tinta-clara.svg", CREMA, CREMA, CREMA)
logo("logo-una-tinta-oscura.svg", TINTA, TINTA, TINTA)

def simbolo(baja, sube, m=0):
    return equis(m, m + 56, 512 - 2 * m, 400 - 2 * m, 112 * (512 - 2 * m) / 512, baja, sube, 20)
(AQUI / "simbolo.svg").write_text(svg(512, 512, simbolo(AMBAR, TURQUESA)))
(AQUI / "simbolo-una-tinta.svg").write_text(svg(512, 512, simbolo(TINTA, TINTA)))
(AQUI / "icono.svg").write_text(svg(512, 512, f'<rect width="512" height="512" rx="112" fill="{TINTA}"/>' + equis(88, 118, 336, 276, 80, AMBAR, TURQUESA, 14)))
(AQUI / "icono-hora-loca.svg").write_text(svg(512, 512, f'<rect width="512" height="512" rx="112" fill="{ROSADO}"/>' + equis(88, 118, 336, 276, 80, AMBAR, TINTA, 14)))

# Portada para GitHub y redes: la X se vuelve tablero.
s, w = nombre(CREMA, AMBAR, TURQUESA, 0, 0, .27)
port = (f'<rect width="1280" height="640" fill="{TINTA}"/>' + equis(690, 80, 760, 480, 140, AMBAR, TURQUESA, 24)
        + nombre(CREMA, AMBAR, TURQUESA, 72, 310, 520 / (w / .27))[0])
for i, t in enumerate(["La fiesta", "se mezcla sola."]):
    d, _ = letras(t); port += f'<path transform="translate(74 {388 + i * 46}) scale({30 / f['head'].unitsPerEm * 1.35:.4f})" d="{d}" fill="{CREMA}"/>'
(AQUI / "portada.svg").write_text(svg(1280, 640, port, "Rumbix: la fiesta se mezcla sola"))
