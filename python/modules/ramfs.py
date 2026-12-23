# A file system in the memory. It can lie over another one: files are read
# from there, and what a game writes stays in the memory until it ends.
# Copyright (c) 2026 haruka_apps. MIT License.
import errno
import io

import _pyxelmore as _more


class _Small:
    # A file that is kept made smaller, because there is little memory left.
    def __init__(self, data, n):
        self.data, self.n = data, n

    def __len__(self):
        return self.n

    def whole(self):
        return _more.inflate(self.data, self.n)


class _Writer(io.IOBase):
    def __init__(self, files, name, data):
        self._f, self._n, self._d = files, name, [data] if data else []

    def write(self, data):
        # What is written at once is not copied: it may be large.
        self._d.append(data.encode() if isinstance(data, str) else data if isinstance(data, bytes) else bytes(data))
        return len(data)

    def close(self):
        if self._d is None:
            return
        d = self._d[0] if len(self._d) == 1 else b"".join(self._d)
        self._d = None
        if len(d) >= 8192 and _more.psram_free() < 3000000:
            z = _more.deflate(d)
            if z:
                d = _Small(z, len(d))
        self._f[self._n] = d

    def __enter__(self):
        return self

    def __exit__(self, *a):
        self.close()


class RamFs:
    def __init__(self, under=None):
        self.under = under
        self.files = {"/": None}  # None: a folder
        self.cwd = "/"

    def _name(self, path):
        if not path.startswith("/"):
            path = self.cwd + "/" + path
        out = []
        for p in path.split("/"):
            if p == "..":
                out = out[:-1]
            elif p and p != ".":
                out.append(p)
        return "/" + "/".join(out)

    def forget(self):
        self.files = {"/": None}
        self.cwd = "/"

    def mount(self, readonly, mkfs):
        if self.under:
            self.under.mount(True, False)

    def umount(self):
        self.forget()

    def open(self, path, mode):
        n = self._name(path)
        text = "b" not in mode
        if "w" in mode or "a" in mode or "x" in mode or "+" in mode:
            data = b""
            if "a" in mode or "r" in mode:
                try:
                    with self.open(path, "rb") as f:
                        data = f.read()
                except OSError:
                    pass
            return _Writer(self.files, n, data)
        if n in self.files:
            d = self.files[n]
            if d is None:
                raise OSError(errno.EISDIR)
            if isinstance(d, _Small):
                d = d.whole()
            return io.StringIO(str(d, "utf-8")) if text else io.BytesIO(d)
        if self.under:
            return self.under.open(n, mode)
        raise OSError(errno.ENOENT)

    def stat(self, path):
        n = self._name(path)
        if n in self.files:
            d = self.files[n]
            return (0x4000 if d is None else 0x8000, 0, 0, 0, 0, 0, 0 if d is None else len(d), 0, 0, 0)
        if self.under:
            return self.under.stat(n)
        raise OSError(errno.ENOENT)

    def ilistdir(self, path):
        n = self._name(path)
        p = n if n == "/" else n + "/"
        out = [
            (f[len(p) :], 0x4000 if d is None else 0x8000, 0, 0 if d is None else len(d))
            for f, d in self.files.items()
            if f != "/" and f.startswith(p) and "/" not in f[len(p) :]
        ]
        if self.under:
            here = set(e[0] for e in out)
            try:
                out.extend([e for e in self.under.ilistdir(n) if e[0] not in here])
            except OSError:
                if n not in self.files:
                    raise
        return iter(out)

    def mkdir(self, path):
        try:
            self.stat(path)
        except OSError:
            self.files[self._name(path)] = None
            return
        raise OSError(errno.EEXIST)

    def remove(self, path):
        if self.files.pop(self._name(path), None) is None:
            raise OSError(errno.EROFS if self.under else errno.ENOENT)

    def rmdir(self, path):
        self.files.pop(self._name(path), None)

    def rename(self, a, b):
        self.files[self._name(b)] = self.files.pop(self._name(a))

    def chdir(self, path):
        if self.stat(path)[0] != 0x4000:
            raise OSError(errno.ENOTDIR)
        self.cwd = self._name(path)

    def getcwd(self):
        return self.cwd
