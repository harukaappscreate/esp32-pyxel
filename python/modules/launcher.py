# Game launcher for Pyxel on the ESP32-S3.
# Copyright (c) 2026 haruka_apps. MIT License. (After the launcher of
# pyxel-tab5, same author.)
#
# Shows the games, runs the chosen one, and comes back when it ends: by
# itself, by an error, or because BACK or the BOOT button was held.
#
#   /usb/<name>/main.py  the user's games, copied there in USB drive mode
#   /usb/<name>/         several programs or apps and no main.py: opens a list
#   /usb/<name>.pyxapp   Pyxel apps, unpacked into the memory as /app
#   /rom/<name>.romfs    games in the firmware: an image with main.py and its
#                        files, mounted as /game while the game runs
import gc
import io
import os
import sys
import vfs

import _board
import _pyxel
import _pyxelmore
import more_builtins
import pyxapp
import ramfs

W, H = 160, 120  # exactly half the panel
ROW_H = 11
LIST_Y = 15
ROWS = 8


def _title(name):
    return name.replace("_", " ").upper()


def _look(path):
    """What a folder is: (kind, path), or None if there is nothing to start."""
    names = [n for n in os.listdir(path) if n[0] not in "._"]
    programs = [n for n in names if n.endswith(".py")]
    if "main.py" in programs:
        return "file", path + "/main.py"
    apps = [n for n in names if n.endswith(".pyxapp")]
    if len(programs) == 1 and not apps:
        return "file", path + "/" + programs[0]
    return ("folder", path) if programs or apps else None


def _files(place):
    """The games of a folder of the USB drive: (title, what it is, kind, path)."""
    games = []
    for e in sorted(os.ilistdir(place)):
        name, path = e[0], place + "/" + e[0]
        if name[0] in "._":
            continue
        if e[1] == 0x4000:
            found = _look(path)
            if found:
                games.append((_title(name), ">" if found[0] == "folder" else "USB") + found)
        elif name.endswith(".py"):
            games.append((_title(name[:-3]), "USB", "file", path))
        elif name.endswith(".pyxapp"):
            games.append((_title(name[:-7]), "APP", "app", path))
    return games


def find_games(place):
    if place != "/usb":
        return [("BACK TO ALL GAMES", "<", "folder", "/usb")] + _files(place)
    games = []
    try:
        games = _files(place)
    except OSError as e:
        print("USB drive:", e)
    games.append(("CUBE DASH", "C", "c", None))
    for n in sorted(os.listdir("/rom")):
        if n.endswith(".romfs"):
            games.append((_title(n[:-6]), "PYTHON", "rom", "/rom/" + n))
    games.append(("PUT IN GAMES (USB DRIVE)", ">", "drive", None))
    return games


def run_game(kind, path):
    """Returns None, or the lines about the error that ended the game."""
    if kind == "drive":
        _board.usb_drive()  # restarts the board
    os.environ.clear()
    while True:
        again, error = _run(kind, path)
        if not again:
            return error


def _run(kind, path):
    again, error = False, None
    mods = set(sys.modules)
    old_path = list(sys.path)
    try:
        if kind == "c":
            _board.cube_dash()
        else:
            print("launcher: running", path, "- memory: Python", gc.mem_free(), "B, SRAM", _board.sram_free(), "B free, largest piece", _pyxelmore.psram_largest(), "B")
            if kind == "rom":
                vfs.mount(vfs.VfsRom(memoryview(open(path, "rb"))), "/game")
                path = "/game/main.py"
            elif kind == "app":
                path = pyxapp.mount(path)
            pyxapp.run(path)
    except SystemExit as e:
        again = e.args == ("again",)  # pyxel.reset()
    except BaseException as e:
        sys.print_exception(e)
        f = io.StringIO()
        sys.print_exception(e, f)
        lines = [l.strip() for l in f.getvalue().split("\n") if l.strip()]
        error = lines[-2:]
    # Forget the game's modules (and pyxel's per-game objects) and memory.
    for name in list(sys.modules):
        if name not in mods or name == "pyxel" or name.startswith("pyxel."):
            del sys.modules[name]
    sys.path[:] = old_path
    os.chdir("/")
    if usb:
        usb.forget()  # files that the game wrote
    for place in ("/game", "/app", "/tmp"):  # (/tmp: tempfile.py)
        try:
            vfs.umount(place)
        except OSError:
            pass
    gc.collect()
    _pyxelmore.release()
    print("launcher: game ended; large stack used:", _board.large_stack_used(), "B")
    return again, error


def _clip(s, n):
    return s if len(s) <= n else s[: n - 1] + "~"


class Launcher:
    def __init__(self, place, sel, error):
        import pyxel

        self.px = pyxel
        pyxel.init(W, H, title="Launcher", fps=30)
        self.place = place
        self.games = find_games(place)
        self.sel = min(sel, len(self.games) - 1)
        self.error = error
        self.flash = 0
        self.t = 0
        self.chosen = None

    def update(self):
        px = self.px
        self.t += 1
        if self.flash:
            self.flash -= 1
            if self.flash == 1:  # the last picture says LOADING
                self.chosen = self.games[self.sel]
                _pyxel.quit()  # ends run(); boot() starts the game
            return
        n = len(self.games)
        if px.btnp(px.KEY_DOWN, 12, 4):
            self.sel = (self.sel + 1) % n
            self.error = None
        if px.btnp(px.KEY_UP, 12, 4):
            self.sel = (self.sel - 1) % n
            self.error = None
        if self.t > 5 and (px.btnp(px.KEY_RETURN) or px.btnp(px.KEY_Z) or px.btnp(px.KEY_SPACE)):
            kind, path = self.games[self.sel][2:]
            if kind != "folder":
                self.flash = 6
                return
            old, self.place = self.place, path
            self.games = find_games(path)
            # Back: to the folder; into one: to its first program
            self.sel = 1
            for k, g in enumerate(self.games):
                if g[3] == old and path == "/usb":
                    self.sel = k

    def draw(self):
        px = self.px
        px.cls(1)
        px.rect(0, 0, W, 11, 5)
        px.text(4, 3, "PYXEL ON ESP32-S3", 7)
        px.text(W - 44, 3, "UNOFFICIAL", 6)
        y0 = LIST_Y
        rows = ROWS
        if self.error:
            px.rect(2, y0, W - 4, 30, 2)
            px.rectb(2, y0, W - 4, 30, 8)
            text = " / ".join(self.error)
            for k in range(4):
                px.text(5, y0 + 2 + k * 7, text[k * 37 : k * 37 + 37], 7)
            y0 += 33
            rows -= 3
        n = len(self.games)
        top = max(0, min(self.sel - rows // 2, n - rows))
        for k in range(min(rows, n)):
            name, info = self.games[top + k][:2]
            y = y0 + k * ROW_H
            hi = top + k == self.sel
            if hi:
                px.rect(2, y, W - 4, ROW_H - 1, 10 if self.flash % 2 else 12)
            px.text(6, y + 2, _clip(name, 26), 0 if hi else 7)
            px.text(W - 6 - len(info) * 4, y + 2, info, 1 if hi else 13)
        px.rect(0, H - 17, W, 17, 5)
        kind = self.games[self.sel][2]
        px.text(4, H - 15, {"drive": "COPY FOLDERS FROM YOUR COMPUTER", "folder": "UP/DOWN: SELECT   A: OPEN"}.get(kind, "UP/DOWN: SELECT   A: START"), 7)
        px.text(4, H - 8, "IN A GAME, HOLD BACK: THIS LIST", 6)
        if self.flash:
            px.rect(50, 48, 60, 17, 0)
            px.rectb(50, 48, 60, 17, 7)
            px.text(60, 54, "LOADING...", 7)


usb = None
try:
    usb = ramfs.RamFs(vfs.VfsFat(_board.files))
    vfs.mount(usb, "/usb")
except OSError as e:
    print("USB drive: not readable:", e)


def boot():
    error = (None, ["NOT ENOUGH MEMORY FOR THAT GAME"], ["THAT GAME STOPPED INSIDE PYXEL"])[_board.last_word()]
    place, sel = "/usb", 0
    while True:
        app = Launcher(place, sel, error)
        _pyxel.run(app.update, app.draw)
        chosen = app.chosen
        place, sel, error = app.place, app.sel, None
        del app
        gc.collect()
        if chosen:  # else BACK was held here: draw the list again
            _board.in_game(True)
            error = run_game(chosen[2], chosen[3])
            _board.in_game(False)


boot()
