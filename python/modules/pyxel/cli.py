# Part of pyxel.cli: what a program can use for Pyxel apps.
# Copyright (c) 2026 haruka_apps. MIT License.
import pyxapp as _pyxapp

get_pyxel_app_metadata = _pyxapp.metadata


def play_pyxel_app(pyxel_app_file):
    path = str(pyxel_app_file)
    if not path.endswith((".pyxapp", ".zip")):
        path += ".pyxapp"
    _pyxapp.run(_pyxapp.mount(path))
