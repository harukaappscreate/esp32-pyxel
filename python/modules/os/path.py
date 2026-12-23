# Copyright (c) 2026 haruka_apps. MIT License.
import uos as _os

sep = "/"


def join(*parts):
    p = ""
    for q in parts:
        q = str(q)
        p = q if q.startswith("/") or not p else p + q if p.endswith("/") else p + "/" + q
    return p


def normpath(p):
    p = str(p)
    out = []
    for q in p.split("/"):
        if q == ".." and out and out[-1] != "..":
            out.pop()
        elif q not in ("", ".") and not (q == ".." and p.startswith("/")):
            out.append(q)
    return ("/" if p.startswith("/") else "") + "/".join(out) or "."


def abspath(p):
    return normpath(join(_os.getcwd(), p))


realpath = abspath


def split(p):
    h, _, t = str(p).rpartition("/")
    return (h or ("/" if str(p).startswith("/") else "")), t


def dirname(p):
    return split(p)[0]


def basename(p):
    return split(p)[1]


def splitext(p):
    p = str(p)
    i = p.rfind(".")
    return (p[:i], p[i:]) if i > p.rfind("/") + 1 else (p, "")


def _mode(p):
    try:
        return _os.stat(str(p))[0]
    except OSError:
        return 0


def exists(p):
    return _mode(p) != 0


def isdir(p):
    return _mode(p) & 0x4000 != 0


def isfile(p):
    return _mode(p) & 0x8000 != 0


def isabs(p):
    return str(p).startswith("/")


def getsize(p):
    return _os.stat(str(p))[6]


def expanduser(p):
    return str(p)
