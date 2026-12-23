# MicroPython's os, with os.path and a few more things.
# Copyright (c) 2026 haruka_apps. MIT License.
from collections import namedtuple as _namedtuple

import uos as _uos
from uos import *
from . import path

stat_result = _namedtuple("stat_result", "st_mode st_ino st_dev st_nlink st_uid st_gid st_size st_atime st_mtime st_ctime")


def stat(p):
    return stat_result(*_uos.stat(str(p)))


name = "posix"
environ = {}


def getenv(key, default=None):
    return environ.get(key, default)


def fspath(p):
    return str(p)


def makedirs(name, mode=0o777, exist_ok=False):
    if path.isdir(name):
        if not exist_ok:
            raise OSError(17)
        return
    up = path.dirname(str(name))
    if up and not path.isdir(up):
        makedirs(up)
    mkdir(str(name))


def walk(top):
    folders, files = [], []
    for e in ilistdir(str(top)):
        (folders if e[1] == 0x4000 else files).append(e[0])
    yield str(top), folders, files
    for d in folders:
        yield from walk(path.join(top, d))
