# Files in the memory, under /tmp. The launcher takes them away after the game.
# Copyright (c) 2026 haruka_apps. MIT License.
import ramfs as _ramfs
import vfs as _vfs

tempdir = "/tmp"
_n = 0
_vfs.mount(_ramfs.RamFs(), "/tmp")


def gettempdir():
    return tempdir


def mktemp(suffix="", prefix="tmp", dir=None):
    global _n
    _n += 1
    return "%s/%s%d%s" % (dir or tempdir, prefix, _n, suffix)


def mkdtemp(suffix="", prefix="tmp", dir=None):
    import os

    d = mktemp(suffix, prefix, dir)
    os.mkdir(d)
    return d


class TemporaryDirectory:
    def __init__(self, *a, **k):
        self.name = mkdtemp()

    def __enter__(self):
        return self.name

    def __exit__(self, *a):
        self.cleanup()

    def cleanup(self):
        pass


class NamedTemporaryFile:
    def __init__(self, mode="w+b", suffix="", prefix="tmp", dir=None, delete=True):
        self.name = mktemp(suffix, prefix, dir)
        self._f = open(self.name, "wb")
        self._delete = delete
        self.flush()

    def write(self, data):
        return self._f.write(data)

    def flush(self):
        # The file has to be there for others while it is still open.
        self._f.close()

    def close(self):
        import os

        self._f.close()
        if self._delete:
            os.remove(self.name)

    def __enter__(self):
        return self

    def __exit__(self, *a):
        self.close()
