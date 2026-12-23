# Pyxel API for MicroPython (M5Stack Tab5, ESP32-S3).
#
# Drawing and input go straight to the C module `_pyxel` (Pyxel's Rust core);
# this file adds keyword arguments, the images/tilemaps/sounds/musics/colors
# objects and the math helpers, so desktop Pyxel games run with few changes.
#
# Differences from desktop Pyxel:
# - pyxel.init() again in the same boot starts Pyxel afresh (the launcher and
#   each game call it in turn); all images/sounds/colors are reset.
# - pyxel.run() / pyxel.quit() end the game by raising SystemExit (the
#   launcher catches it). Holding HOME (on-screen pad) also ends the game.
# - No keyboard: the on-screen pad sends arrow keys, Z/X/SPACE/RETURN and
#   GAMEPAD1 buttons; touch is the mouse (MOUSE_BUTTON_LEFT).
# - Not available: screenshots, screencasts and saving of resources, pictures
#   and sounds.
# - A tile is (0-255, 0-255), and audio files play in a little less than their
#   full quality: both take less memory so.
import _pyxel
import _pyxelmore as _more
import gc as _gc
import os as _os

from pyxel_consts import *
from _pyxel import (
    cls, pset, pget, line, rect, rectb, circ, circb, elli, ellib, tri, trib,
    fill, camera, clip, pal, dither, blt, bltm, btn, btnp, btnr,
)
from _pyxelmore import (
    text, btnv, gen_bgm, sin, cos, atan2, sqrt, ceil, floor, sgn, clamp,
    rseed, rndi, rndf, nseed, noise,
)

try:
    from _board import psram_free as _psram_free
except ImportError:
    _psram_free = lambda: 0


# ---- system ---------------------------------------------------------------

def init(width, height, title=None, fps=None, quit_key=None, display_scale=None,
         capture_scale=None, capture_sec=None, headless=None):
    _pyxel.init(int(width), int(height), title, fps)
    for all in (images, tilemaps, channels, tones, sounds, musics):
        all._again()


def run(update, draw):
    _pyxel.run(update, draw)
    raise SystemExit


def show():
    while True:
        flip()


def flip():
    if _pyxel.flip():
        raise SystemExit


def quit():
    _pyxel.quit()
    raise SystemExit


def reset():
    raise SystemExit("again")  # (launcher.py)


def title(s):
    pass


def icon(data, scale, colkey=None):
    pass


def fullscreen(full):
    pass


def screen_mode(scr):
    pass


def perf_monitor(enabled):
    pass


def integer_scale(enabled):
    pass


def mouse(visible):
    pass


def warp_mouse(x, y):
    _more.set_mouse(x, y)


set_mouse_pos = warp_mouse


def set_input_text(text):
    pass


def set_dropped_files(files):
    pass


set_btnv = _more.set_btn


def set_btn(key, state):
    _more.set_btn(key, bool(state))


def screenshot(scale=None):
    pass


def screencast(scale=None):
    pass


def reset_screencast():
    pass


def user_data_dir(vendor_name, app_name):
    # (What a game writes is gone when it ends.)
    import tempfile
    path = tempfile.gettempdir()
    for name in (vendor_name, app_name):
        path += "/" + name
        try:
            _os.mkdir(path)
        except OSError:
            pass
    return path + "/"


_DYN = {
    "width": _pyxel.width,
    "height": _pyxel.height,
    "frame_count": _pyxel.frame_count,
    "mouse_x": _pyxel.mouse_x,
    "mouse_y": _pyxel.mouse_y,
}


def __getattr__(name):
    if name == "cube":
        import pyxel.cube
        return pyxel.cube
    if name in ("screen", "cursor", "font"):  # (their numbers: get_image in lib.rs)
        return Image(0, _idx=0xFFFD + ("screen", "cursor", "font").index(name))
    f = _DYN.get(name)
    if f is not None:
        return f()
    if name in ("mouse_wheel", "input_keys"):
        return 0 if name == "mouse_wheel" else ""
    if name == "input_text":
        return ""
    if name == "dropped_files":
        return []
    raise AttributeError(name)


# ---- paths ----------------------------------------------------------------

def _abspath(path):
    path = str(path)  # may be a pathlib.Path
    if not path.startswith("/"):
        cwd = _os.getcwd()
        path = (cwd.rstrip("/") + "/" + path) if cwd else "/" + path
    out = []
    for part in path.split("/"):
        if part in ("", "."):
            continue
        if part == "..":
            if out:
                out.pop()
        else:
            out.append(part)
    return "/" + "/".join(out)


def _checked(filename):
    if _psram_free() < 3000000:
        _gc.collect()  # the engine will need memory: what Python can give back
    p = _abspath(filename)
    try:
        _os.stat(p)
    except OSError:
        raise OSError("file not found: " + p)
    return p


def load(filename, excl_images=False, excl_tilemaps=False, excl_sounds=False,
         excl_musics=False, exclude_images=None, exclude_tilemaps=None,
         exclude_sounds=None, exclude_musics=None):
    if exclude_images is not None:
        excl_images = exclude_images
    if exclude_tilemaps is not None:
        excl_tilemaps = exclude_tilemaps
    if exclude_sounds is not None:
        excl_sounds = exclude_sounds
    if exclude_musics is not None:
        excl_musics = exclude_musics
    _pyxel.load("/mp" + _checked(filename), excl_images, excl_tilemaps, excl_sounds, excl_musics)
    for all, no in ((images, excl_images), (tilemaps, excl_tilemaps), (sounds, excl_sounds), (musics, excl_musics)):
        if not no:
            all._again()


def load_pal(filename):
    _more.load_pal("/mp" + _checked(filename))


def save(filename, **kw):
    raise NotImplementedError("pyxel.save is not available on this board")


def save_pal(filename):
    raise NotImplementedError("pyxel.save_pal is not available on this board")


# ---- lists of the engine -----------------------------------------------------

# What an object is, for modmore.c.
_IMAGE, _TILEMAP, _SOUND, _MUSIC, _CHANNEL, _TONE, _FONT = 0, 4, 5, 6, 7, 8, 9
_OWN = 0x10000  # from here up: not a place in pyxel.sounds etc.


class _Live:
    """A list that belongs to an object of the engine, such as Tone.wavetable."""

    def __init__(self, kind, obj, which):
        self._k = kind, obj, which

    def to_list(self):
        return _more.nums(*self._k)

    def from_list(self, lst):
        _more.nums(*self._k, list(lst))

    def __len__(self):
        return len(self.to_list())

    def __getitem__(self, i):
        return self.to_list()[i]

    def __setitem__(self, i, v):
        lst = self.to_list()
        lst[i] = list(v) if isinstance(i, slice) else v
        self.from_list(lst)

    def __delitem__(self, i):
        lst = self.to_list()
        del lst[i]
        self.from_list(lst)

    def __iter__(self):
        return iter(self.to_list())

    def __contains__(self, v):
        return v in self.to_list()

    def __eq__(self, o):
        return self.to_list() == list(o)

    def __add__(self, o):
        return self.to_list() + list(o)

    def __iadd__(self, o):
        self.extend(o)
        return self

    def __repr__(self):
        return repr(self.to_list())

    def append(self, v):
        self.from_list(self.to_list() + [v])

    def extend(self, lst):
        self.from_list(self.to_list() + list(lst))

    def insert(self, i, v):
        lst = self.to_list()
        lst.insert(i, v)
        self.from_list(lst)

    def pop(self, i=-1):
        lst = self.to_list()
        v = lst.pop(i)
        self.from_list(lst)
        return v

    def clear(self):
        self.from_list([])


class _Bank(list):
    """pyxel.images, .tilemaps, .sounds, .musics, .channels or .tones."""

    def __init__(self, kind, cls):
        super().__init__()
        self._kind = kind
        self._cls = cls
        self._again()

    def _again(self):
        # The engine has made the list anew: objects for places in it.
        super().clear()
        super().extend([self._cls(_idx=i) for i in range(_more.bank_len(self._kind))])

    def _store(self, new):
        for o in new:
            if not isinstance(o, self._cls):
                raise TypeError("unexpected " + type(o).__name__)
        # From now on an object is no longer a place in the list.
        for all in (self, new):
            for o in all:
                if o._idx < _OWN:
                    o._idx = _more.obj_pin(self._kind, o._idx)
                    o._own = _more.owner(self._kind, o._idx, 0)
        _more.bank_set(self._kind, new)
        super().clear()
        super().extend(new)

    def __setitem__(self, i, v):
        new = list(self)
        new[i] = list(v) if isinstance(i, slice) else v
        self._store(new)

    def __delitem__(self, i):
        new = list(self)
        del new[i]
        self._store(new)

    def __iadd__(self, lst):
        self.extend(lst)
        return self

    def append(self, v):
        self._store(list(self) + [v])

    def extend(self, lst):
        self._store(list(self) + list(lst))

    def insert(self, i, v):
        new = list(self)
        new.insert(i, v)
        self._store(new)

    def pop(self, i=-1):
        new = list(self)
        v = new.pop(i)
        self._store(new)
        return v

    def clear(self):
        self._store([])

    def to_list(self):
        return list(self)

    def from_list(self, lst):
        self._store(list(lst))


def _num(kind, which):
    # A property: a number of an object.
    def get(self):
        return _more.num(kind, self._idx, which)

    def set(self, v):
        _more.num(kind, self._idx, which, v)

    return property(get, set)


# ---- images / tilemaps ------------------------------------------------------

class Image:
    """pyxel.images[i] (banks) or a standalone image: Image(w, h) / Image.from_image()."""

    def __init__(self, width=0, height=None, _idx=None):
        if _idx is None:
            import _pyxelcube
            if height is None:
                height = width
            _idx = _pyxelcube.image_new(int(width), int(height))
            self.width, self.height = _pyxelcube.image_size(_idx)
            self._own = _more.owner(0, _idx, self.width * self.height)
        else:
            import _pyxelcube
            self.width, self.height = _pyxelcube.image_size(_idx)
        self._idx = _idx

    def set(self, x, y, data):
        _pyxel.image_set(self._idx, int(x), int(y), list(data))

    def pset(self, x, y, col):
        _pyxel.image_pset(self._idx, x, y, col)

    def pget(self, x, y):
        return _pyxel.image_pget(self._idx, x, y)

    # Drawing (the numbers are those of modmore.c's image_draw)

    def cls(self, col):
        _more.image_draw(self._idx, 0, col)

    def line(self, x1, y1, x2, y2, col):
        _more.image_draw(self._idx, 1, col, x1, y1, x2, y2)

    def rect(self, x, y, w, h, col):
        _more.image_draw(self._idx, 2, col, x, y, w, h)

    def rectb(self, x, y, w, h, col):
        _more.image_draw(self._idx, 3, col, x, y, w, h)

    def circ(self, x, y, r, col):
        _more.image_draw(self._idx, 4, col, x, y, r)

    def circb(self, x, y, r, col):
        _more.image_draw(self._idx, 5, col, x, y, r)

    def elli(self, x, y, w, h, col):
        _more.image_draw(self._idx, 6, col, x, y, w, h)

    def ellib(self, x, y, w, h, col):
        _more.image_draw(self._idx, 7, col, x, y, w, h)

    def tri(self, x1, y1, x2, y2, x3, y3, col):
        _more.image_draw(self._idx, 8, col, x1, y1, x2, y2, x3, y3)

    def trib(self, x1, y1, x2, y2, x3, y3, col):
        _more.image_draw(self._idx, 9, col, x1, y1, x2, y2, x3, y3)

    def fill(self, x, y, col):
        _more.image_draw(self._idx, 10, col, x, y)

    def dither(self, alpha):
        _more.image_draw(self._idx, 11, 0, alpha)

    def clip(self, *rect):
        _more.image_draw(self._idx, 12, 0, *rect)

    def camera(self, *pos):
        _more.image_draw(self._idx, 13, 0, *pos)

    def pal(self, *cols):
        if cols:
            _more.image_draw(self._idx, 14, cols[1], cols[0])
        else:
            _more.image_draw(self._idx, 14, 0)

    def text(self, x, y, s, col, font=None):
        _more.image_text(self._idx, x, y, s, col, font)

    def blt(self, x, y, img, u, v, w, h, colkey=None, *, rotate=None, scale=None):
        _more.image_put(self._idx, 0, img, colkey, x, y, u, v, w, h, rotate or 0, 1 if scale is None else scale)

    def bltm(self, x, y, tm, u, v, w, h, colkey=None, *, rotate=None, scale=None):
        _more.image_put(self._idx, 1, tm, colkey, x, y, u, v, w, h, rotate or 0, 1 if scale is None else scale)

    def blt3d(self, x, y, w, h, img, pos, rot, fov=None, colkey=None):
        _more.image_put(self._idx, 2, img, colkey, x, y, w, h, *pos, *rot, 60 if fov is None else fov)

    def bltm3d(self, x, y, w, h, tm, pos, rot, fov=None, colkey=None):
        _more.image_put(self._idx, 3, tm, colkey, x, y, w, h, *pos, *rot, 60 if fov is None else fov)

    def data_ptr(self):
        return _more.data(_IMAGE, self._idx)

    def save(self, filename, scale):
        raise NotImplementedError("Image.save is not available on this board")

    def load(self, x, y, filename, incl_colors=False, include_colors=None):
        if include_colors is not None:
            incl_colors = include_colors
        _pyxel.image_load(self._idx, int(x), int(y), "/mp" + _checked(filename), incl_colors)

    @staticmethod
    def from_image(filename, incl_colors=None, include_colors=None):
        import _pyxelcube
        if include_colors is not None:
            incl_colors = include_colors
        idx = _pyxelcube.image_from_file("/mp" + _checked(filename), bool(incl_colors))
        img = Image(0, _idx=idx)
        img.width, img.height = _pyxelcube.image_size(idx)
        img._own = _more.owner(0, idx, img.width * img.height)
        return img


class Tilemap:
    def __init__(self, width=0, height=0, img=0, _idx=None):
        if _idx is None:
            _idx = _more.obj_new(_TILEMAP, int(width), int(height), img)
            self._own = _more.owner(_TILEMAP, _idx, 2 * int(width) * int(height))
        self._idx = _idx
        self._img = img

    width = _num(_TILEMAP, 0)
    height = _num(_TILEMAP, 1)

    @property
    def imgsrc(self):
        i = _more.num(_TILEMAP, self._idx, 2)
        return self._img if i is None else i

    @imgsrc.setter
    def imgsrc(self, img):
        _more.num(_TILEMAP, self._idx, 2, img if isinstance(img, int) else img._idx)
        self._img = img

    refimg = imgsrc

    @staticmethod
    def from_tmx(filename, layer):
        idx = _more.obj_open(_TILEMAP, "/mp" + _checked(filename), layer)
        tm = Tilemap(_idx=idx)
        tm._own = _more.owner(_TILEMAP, idx, 2 * tm.width * tm.height)
        return tm

    def load(self, x, y, filename, layer):
        _more.tilemap_load(self._idx, int(x), int(y), "/mp" + _checked(filename), layer)

    def set(self, x, y, data):
        _more.tilemap_set(self._idx, int(x), int(y), list(data))

    def data_ptr(self):
        return _more.data(_TILEMAP, self._idx)

    def pset(self, x, y, tile):
        _pyxel.tilemap_pset(self._idx, x, y, int(tile[0]), int(tile[1]))

    def pget(self, x, y):
        return _pyxel.tilemap_pget(self._idx, x, y)

    def collide(self, x, y, w, h, dx, dy, walls):
        return _more.collide(self._idx, x, y, w, h, dx, dy, walls)

    def blt(self, x, y, tm, u, v, w, h, tilekey=None, rotate=None, scale=None):
        _more.tilemap_blt(self._idx, tm, tilekey, x, y, u, v, w, h, rotate or 0, 1 if scale is None else scale)

    def cls(self, tile):
        _more.tilemap_draw(self._idx, 0, tile)

    def clip(self, *rect):
        _more.tilemap_draw(self._idx, 12, None, *rect)

    def camera(self, *pos):
        _more.tilemap_draw(self._idx, 13, None, *pos)

    def line(self, x1, y1, x2, y2, tile):
        _more.tilemap_draw(self._idx, 1, tile, x1, y1, x2, y2)

    def rect(self, x, y, w, h, tile):
        _more.tilemap_draw(self._idx, 2, tile, x, y, w, h)

    def rectb(self, x, y, w, h, tile):
        _more.tilemap_draw(self._idx, 3, tile, x, y, w, h)

    def circ(self, x, y, r, tile):
        _more.tilemap_draw(self._idx, 4, tile, x, y, r)

    def circb(self, x, y, r, tile):
        _more.tilemap_draw(self._idx, 5, tile, x, y, r)

    def elli(self, x, y, w, h, tile):
        _more.tilemap_draw(self._idx, 6, tile, x, y, w, h)

    def ellib(self, x, y, w, h, tile):
        _more.tilemap_draw(self._idx, 7, tile, x, y, w, h)

    def tri(self, x1, y1, x2, y2, x3, y3, tile):
        _more.tilemap_draw(self._idx, 8, tile, x1, y1, x2, y2, x3, y3)

    def trib(self, x1, y1, x2, y2, x3, y3, tile):
        _more.tilemap_draw(self._idx, 9, tile, x1, y1, x2, y2, x3, y3)

    def fill(self, x, y, tile):
        _more.tilemap_draw(self._idx, 10, tile, x, y)


class Font:
    def __init__(self, filename, font_size=10.0):
        path = _checked(filename)
        self._idx = _more.obj_open(_FONT, "/mp" + path, 10.0 if font_size is None else font_size)
        self._own = _more.owner(_FONT, self._idx, _os.stat(path)[6] // 2)

    def text_width(self, s):
        return _more.text_width(self._idx, s)


images = _Bank(_IMAGE, Image)
tilemaps = _Bank(_TILEMAP, Tilemap)


def blt3d(x, y, w, h, img, pos, rot, fov=None, colkey=None):
    _more.image_put(0xFFFD, 2, img, colkey, x, y, w, h, *pos, *rot, 60 if fov is None else fov)


def bltm3d(x, y, w, h, tm, pos, rot, fov=None, colkey=None):
    _more.image_put(0xFFFD, 3, tm, colkey, x, y, w, h, *pos, *rot, 60 if fov is None else fov)


def image(img):
    return images[img]


def tilemap(tm):
    return tilemaps[tm]


# ---- colors ---------------------------------------------------------------

class _Colors(_Live):
    def __init__(self):
        pass

    def __len__(self):
        return _pyxel.num_colors()

    def __getitem__(self, i):
        if isinstance(i, slice):
            return self.to_list()[i]
        n = _pyxel.num_colors()
        if i < 0:
            i += n
        if not 0 <= i < n:
            raise IndexError("color index out of range")
        return _pyxel.get_color(i)

    def __setitem__(self, i, rgb):
        if isinstance(i, slice):
            all = self.to_list()
            all[i] = [int(c) for c in rgb]
            self.from_list(all)
            return
        n = _pyxel.num_colors()
        if i < 0:
            i += n
        if not 0 <= i < n:
            raise IndexError("color index out of range")
        _pyxel.set_color(i, rgb)

    def to_list(self):
        return [_pyxel.get_color(i) for i in range(_pyxel.num_colors())]

    def from_list(self, lst):
        lst = list(lst)
        if not 1 <= len(lst) <= 256:
            raise ValueError("colors must have 1 to 256 entries")
        if len(lst) != _pyxel.num_colors():
            _more.set_num_colors(len(lst))
        for i, c in enumerate(lst):
            _pyxel.set_color(i, int(c))

colors = _Colors()


# ---- sound ----------------------------------------------------------------

class Sound:
    def __init__(self, _idx=None):
        if _idx is None:
            _idx = _more.obj_new(_SOUND)
            self._own = _more.owner(_SOUND, _idx, 256)
        self._idx = _idx

    speed = _num(_SOUND, 0)

    @property
    def notes(self):
        return _Live(_SOUND, self, 0)

    @property
    def tones(self):
        return _Live(_SOUND, self, 1)

    @property
    def volumes(self):
        return _Live(_SOUND, self, 2)

    @property
    def effects(self):
        return _Live(_SOUND, self, 3)

    def set(self, notes, tones, volumes, effects, speed):
        _pyxel.sound_set(self._idx, notes, tones, volumes, effects, int(speed))

    def set_notes(self, notes):
        _more.sound_put(self._idx, 0, notes)

    def set_tones(self, tones):
        _more.sound_put(self._idx, 1, tones)

    def set_volumes(self, volumes):
        _more.sound_put(self._idx, 2, volumes)

    def set_effects(self, effects):
        _more.sound_put(self._idx, 3, effects)

    def mml(self, code=None):
        _more.sound_put(self._idx, 4, code)

    def pcm(self, filename=None):
        _more.sound_put(self._idx, 5, None if filename is None else "/mp" + _checked(filename))
        self._size = _more.owner(99, 0, _more.num(_SOUND, self._idx, 1))  # (Python should know of that memory)

    def total_sec(self):
        return _more.num(_SOUND, self._idx, 2)

    def save(self, filename, sec, ffmpeg=None):
        raise NotImplementedError("Sound.save is not available on this board")


class _Seqs(_Live):
    def __init__(self, music):
        self._m = music

    def __len__(self):
        return _more.num(_MUSIC, self._m, 0)

    def to_list(self):
        return [_Live(_MUSIC, self._m, i) for i in range(len(self))]

    def from_list(self, lst):
        lst = [list(seq) for seq in lst]
        _more.music_clear(self._m)
        for i, seq in enumerate(lst):
            _more.nums(_MUSIC, self._m, i, seq)


class Music:
    def __init__(self, _idx=None):
        if _idx is None:
            _idx = _more.obj_new(_MUSIC)
            self._own = _more.owner(_MUSIC, _idx, 64)
        self._idx = _idx

    @property
    def seqs(self):
        return _Seqs(self)

    def set(self, *seqs):
        _Seqs(self).from_list(seqs)

    def save(self, filename, sec, ffmpeg=None):
        raise NotImplementedError("Music.save is not available on this board")


class Tone:
    def __init__(self, _idx=None):
        if _idx is None:
            _idx = _more.obj_new(_TONE)
            self._own = _more.owner(_TONE, _idx, 256)
        self._idx = _idx

    mode = noise = _num(_TONE, 0)
    sample_bits = _num(_TONE, 1)
    gain = _num(_TONE, 2)

    @property
    def wavetable(self):
        return _Live(_TONE, self, 0)

    waveform = wavetable


class Channel:
    def __init__(self, _idx=None):
        if _idx is None:
            _idx = _more.obj_new(_CHANNEL)
            self._own = _more.owner(_CHANNEL, _idx, 256)
        self._idx = _idx

    gain = _num(_CHANNEL, 0)
    detune = _num(_CHANNEL, 1)

    def play(self, snd, sec=None, loop=None, resume=None):
        _more.play(self._idx, snd, sec, loop, resume)

    def stop(self):
        _more.stop(self._idx)

    def play_pos(self):
        return _more.play_pos(self._idx)


sounds = _Bank(_SOUND, Sound)
musics = _Bank(_MUSIC, Music)
channels = _Bank(_CHANNEL, Channel)
tones = _Bank(_TONE, Tone)


def channel(ch):
    return channels[ch]


def sound(snd):
    return sounds[snd]


def music(msc):
    return musics[msc]


def play(ch, snd, sec=None, loop=None, resume=None, tick=None):
    _more.play(ch, snd, sec if tick is None else tick / 120, loop, resume)


def playm(msc, sec=None, loop=False, tick=None):
    _more.playm(msc, sec if tick is None else tick / 120, loop)


def stop(ch=None):
    if ch is None:
        _pyxel.stop(None)
    else:
        _more.stop(ch)


play_pos = _more.play_pos
