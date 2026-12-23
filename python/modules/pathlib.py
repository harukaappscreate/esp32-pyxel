# A small pathlib for games: finding and reading their files.
# Copyright (c) 2026 haruka_apps. MIT License.
import os


class Path:
    def __init__(self, *parts):
        p = ""
        for q in parts:
            q = str(q)
            p = q if q.startswith("/") or not p else p.rstrip("/") + "/" + q
        out = [q for q in p.split("/") if q not in ("", ".")]
        self._p = ("/" if p.startswith("/") else "") + "/".join(out) or "."

    @staticmethod
    def cwd():
        return Path(os.getcwd())

    def __str__(self):
        return self._p

    __fspath__ = as_posix = __str__

    def __repr__(self):
        return "Path(%r)" % self._p

    def __eq__(self, o):
        return isinstance(o, Path) and o._p == self._p

    def __lt__(self, o):
        return self._p < o._p

    def __hash__(self):
        return hash(self._p)

    def __truediv__(self, q):
        return Path(self, q)

    def __rtruediv__(self, q):
        return Path(q, self)

    def joinpath(self, *q):
        return Path(self, *q)

    @property
    def parts(self):
        p = [q for q in self._p.split("/") if q]
        return tuple(["/"] + p) if self._p.startswith("/") else tuple(p)

    @property
    def name(self):
        return self._p.rsplit("/", 1)[-1] if self._p != "." else ""

    @property
    def suffix(self):
        i = self.name.rfind(".")
        return self.name[i:] if i > 0 else ""

    @property
    def stem(self):
        n = self.name
        return n[: len(n) - len(self.suffix)]

    @property
    def parent(self):
        if "/" not in self._p:
            return Path(".")
        return Path(self._p.rsplit("/", 1)[0] or "/")

    @property
    def parents(self):
        out, p = [], self
        while p.parent != p:
            p = p.parent
            out.append(p)
        return out

    def with_name(self, name):
        return self.parent / name

    def with_suffix(self, suffix):
        return self.parent / (self.stem + suffix)

    def absolute(self):
        p = self if self._p.startswith("/") else Path(os.getcwd(), self)
        out = []
        for q in p._p.split("/"):
            if q == "..":
                out = out[:-1]
            elif q:
                out.append(q)
        return Path("/" + "/".join(out))

    resolve = absolute

    def expanduser(self):
        return self

    def is_absolute(self):
        return self._p.startswith("/")

    def _mode(self):
        try:
            return os.stat(self._p)[0]
        except OSError:
            return 0

    def exists(self):
        return self._mode() != 0

    def is_dir(self):
        return self._mode() & 0x4000 != 0

    def is_file(self):
        return self._mode() & 0x8000 != 0

    def stat(self):
        return os.stat(self._p)

    def open(self, mode="r", *a, **k):
        return open(self._p, mode)

    def read_bytes(self):
        with open(self._p, "rb") as f:
            return f.read()

    def read_text(self, encoding=None, errors=None):
        with open(self._p) as f:
            return f.read()

    def write_bytes(self, data):
        with open(self._p, "wb") as f:
            return f.write(data)

    def write_text(self, data, encoding=None, errors=None):
        with open(self._p, "w") as f:
            return f.write(data)

    def mkdir(self, mode=0o777, parents=False, exist_ok=False):
        if parents and not self.parent.exists():
            self.parent.mkdir(parents=True)
        if not (exist_ok and self.is_dir()):
            os.mkdir(self._p)

    def unlink(self, missing_ok=False):
        if not (missing_ok and not self.exists()):
            os.remove(self._p)

    def iterdir(self):
        return iter([self / n for n in os.listdir(self._p)])

    # Only patterns like "*.glb" and "**/*.glb".
    def glob(self, pattern):
        deep = pattern.startswith("**/")
        if deep:
            pattern = pattern[3:]
        if "/" in pattern:
            first, rest = pattern.split("/", 1)
            for d in self.glob(first):
                if d.is_dir():
                    for p in d.glob(rest):
                        yield p
            return
        parts = pattern.split("*")
        for n in os.listdir(self._p):
            at, ok = 0, n.startswith(parts[0]) and n.endswith(parts[-1]) and len(n) >= len(pattern) - len(parts) + 1
            for q in parts if ok else ():
                i = n.find(q, at)
                if i < 0:
                    ok = False
                    break
                at = i + len(q)
            if ok:
                yield self / n
            if deep and (self / n).is_dir():
                for p in (self / n).glob("**/" + pattern):
                    yield p

    def rglob(self, pattern):
        return self.glob("**/" + pattern)


PurePath = PosixPath = PurePosixPath = Path
