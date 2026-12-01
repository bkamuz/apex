"""Tool-type glyphs for the floating type rail, in the Poché language.

Hero (solid) = the geometry the type places; sub (40 %) = its context.
The grip (a square node with a punched centre) is the shared mark:
Point is one grip, Linear is two grips and the segment between them,
Modify is an element whose corner grip has been dragged.

Each glyph: a 24-unit master (24 px, snapped to 32 px) and a 16 px drawing
in native pixels. A native 32 px drawing overrides the snap where the snap
would make a ring or gap uneven.
"""
import math

R = {}
IDS = ('select', 'linear', 'point', 'area', 'grids', 'annotation', 'modify')


def master(name):
    def deco(fn):
        R.setdefault(name, {})['m'] = fn
        return fn
    return deco


def native(name, px):
    def deco(fn):
        R.setdefault(name, {})[px] = fn
        return fn
    return deco


def draw(name):
    entry = R[name]

    def fn(g):
        if g.px in entry:
            with g.native():
                entry[g.px](g)
        else:
            entry['m'](g)
    return fn


def band(L, x0, y0, x1, y1, h):
    """Straight bar between two points, half-width h measured on the normal."""
    dx, dy = x1 - x0, y1 - y0
    n = math.hypot(dx, dy)
    px, py = -dy / n * h, dx / n * h
    L.poly([(x0 + px, y0 + py), (x1 + px, y1 + py), (x1 - px, y1 - py), (x0 - px, y0 - py)])


def stair(L, x, y, n, dx, dy):
    """Pixel-hard 45-degree arm: n steps of 2x1 px, starting at the pixel (x, y)."""
    for i in range(n):
        L.rect(x + i * dx + (0 if dx > 0 else -1), y + i * dy, 2, 1)


def grip(g, x, y, s, hole):
    g.hero.rect(x, y, s, s)
    o = (s - hole) / 2
    g.holes.rect(x + o, y + o, hole, hole)


# ---------------------------------------------------------------- select
@master('select')
def _(g):
    g.sub.rect(10, 10, 11, 11)
    g.hero.poly([(3, 3), (18, 9.5), (11.5, 11.5), (9.5, 18)])


@native('select', 16)
def _(g):
    g.sub.rect(7, 7, 8, 8)
    g.hero.poly([(1, 1), (13, 6), (8, 8), (6, 13)])


# ---------------------------------------------------------------- linear
@master('linear')
def _(g):
    band(g.hero, 6, 18, 18, 6, 1.414)
    grip(g, 2, 15, 7, 3)
    grip(g, 15, 2, 7, 3)


@native('linear', 16)
def _(g):
    g.hero.poly([(4, 10), (10, 4), (12, 6), (6, 12)])
    grip(g, 1, 10, 5, 1)
    grip(g, 10, 1, 5, 1)


@native('linear', 32)
def _(g):
    g.hero.poly([(9, 25), (25, 9), (23, 7), (7, 23)])
    grip(g, 3, 20, 9, 3)
    grip(g, 20, 3, 9, 3)


# ---------------------------------------------------------------- point
@master('point')
def _(g):
    # one grip, alone, on two 40 % construction diagonals that stop short of it
    band(g.sub, 2, 2, 22, 22, 1.414)
    band(g.sub, 2, 22, 22, 2, 1.414)
    grip(g, 7, 7, 10, 6)


@native('point', 16)
def _(g):
    # hard-pixel 45-degree arms; the gap mask stops them 1 px short of the grip
    stair(g.sub, 1, 1, 4, 1, 1)
    stair(g.sub, 14, 1, 4, -1, 1)
    stair(g.sub, 1, 14, 4, 1, -1)
    stair(g.sub, 14, 14, 4, -1, -1)
    grip(g, 5, 5, 6, 2)


@native('point', 32)
def _(g):
    band(g.sub, 3, 3, 29, 29, 1.886)
    band(g.sub, 3, 29, 29, 3, 1.886)
    grip(g, 10, 10, 12, 6)


# ---------------------------------------------------------------- area
def hatch(g, cs, w):
    """Hatch holes along x + y = c, w px across horizontally."""
    for c in cs:
        g.holes.poly([(0, c), (w, c), (c + w, 0), (c, 0)])


@master('area')
def _(g):
    # a hatched (poched) plot in plan with one angled side;
    # the neighbouring plot (40 %) wraps that side
    g.sub.poly([(13, 3), (21, 3), (21, 20), (17, 20), (17, 11), (13, 7)])
    g.hero.poly([(3, 5), (11, 5), (17, 11), (17, 20), (3, 20)])
    hatch(g, (15, 22, 29), 2)


@native('area', 16)
def _(g):
    g.sub.poly([(8, 1), (15, 1), (15, 15), (12, 15), (12, 8), (8, 4)])
    g.hero.poly([(1, 3), (7, 3), (12, 8), (12, 15), (1, 15)])
    for c in (9, 14, 19):  # hard-pixel hatch: the pixels with x + y = c
        for x in range(16):
            if 0 <= c - x < 16:
                g.holes.rect(x, c - x, 1, 1)


@native('area', 32)
def _(g):
    g.sub.poly([(17, 4), (28, 4), (28, 27), (23, 27), (23, 15), (17, 9)])
    g.hero.poly([(4, 7), (15, 7), (23, 15), (23, 27), (4, 27)])
    hatch(g, (20, 29, 38), 3)


# ---------------------------------------------------------------- grids
@master('grids')
def _(g):
    # grid axis (bubble on its stem) standing on a level datum; a second datum in 40 %
    g.sub.rect(9, 19, 13, 2)
    g.hero.ring(7, 6, 4, 2)
    g.hero.rect(6, 10, 2, 12)
    g.hero.rect(8, 13, 14, 2)
    g.hero.poly([(13, 7), (21, 7), (17, 11)])


@native('grids', 16)
def _(g):
    g.sub.rect(6, 13, 9, 2)
    # bubble drawn as a pixel octagon so it stays crisp
    g.hero.poly([(2, 1), (6, 1), (7, 2), (7, 6), (6, 7), (2, 7), (1, 6), (1, 2)])
    g.holes.rect(3, 3, 2, 2)
    g.hero.rect(3, 7, 2, 8)
    g.hero.rect(5, 9, 10, 2)
    g.hero.poly([(9, 5), (15, 5), (12, 8)])


# ---------------------------------------------------------------- annotation
@master('annotation')
def _(g):
    g.sub.rect(11, 18, 11, 2)
    g.sub.rect(11, 15, 2, 7)
    g.sub.rect(20, 15, 2, 7)
    g.hero.rect(9, 2, 13, 8)
    g.holes.rect(12, 5, 7, 2)
    band(g.hero, 11, 9, 5, 15, 1.414)
    g.hero.poly([(2, 18), (2, 11), (9, 18)])


@native('annotation', 16)
def _(g):
    g.sub.rect(8, 12, 7, 2)
    g.sub.rect(8, 10, 1, 5)
    g.sub.rect(14, 10, 1, 5)
    g.hero.rect(6, 1, 9, 6)
    g.holes.rect(8, 3, 5, 2)
    g.hero.poly([(7, 6), (8, 7), (4, 11), (3, 10)])
    g.hero.poly([(1, 13), (1, 8), (6, 13)])


# ---------------------------------------------------------------- modify
@master('modify')
def _(g):
    # the selected element (40 % = before) with its corner grip dragged up and out
    g.sub.rect(3, 9, 10, 12)
    g.hero.poly([(8, 21), (8, 12), (16, 8), (18, 8), (18, 21)])
    grip(g, 16, 3, 6, 2)


@native('modify', 16)
def _(g):
    g.sub.rect(1, 6, 7, 9)
    g.hero.poly([(5, 15), (5, 8), (11, 5), (13, 5), (13, 15)])
    grip(g, 10, 1, 5, 1)


@native('modify', 32)
def _(g):
    g.sub.rect(4, 12, 13, 16)
    g.hero.poly([(11, 28), (11, 16), (21, 11), (24, 11), (24, 28)])
    grip(g, 21, 4, 8, 2)
