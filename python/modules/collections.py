# MicroPython's collections, with a deque that can grow and has all methods,
# and defaultdict and Counter.
# Copyright (c) 2026 haruka_apps. MIT License.
from ucollections import OrderedDict, namedtuple


class deque(list):
    def __init__(self, iterable=(), maxlen=None):
        super().__init__(iterable)
        self.maxlen = maxlen
        if maxlen is not None:
            self.append = self._append
            self.extend = self._extend
            self._cut(False)

    def _cut(self, right):
        n = len(self) - self.maxlen
        for _ in range(n):
            super().pop(-1 if right else 0)

    def _append(self, v):
        super().append(v)
        self._cut(False)

    def _extend(self, it):
        super().extend(it)
        self._cut(False)

    def appendleft(self, v):
        super().insert(0, v)
        if self.maxlen is not None:
            self._cut(True)

    def extendleft(self, it):
        for v in it:
            self.appendleft(v)

    def popleft(self):
        if not self:
            raise IndexError("pop from an empty deque")
        return super().pop(0)

    def rotate(self, n=1):
        if self:
            n %= len(self)
            all = list(self)
            super().clear()
            super().extend(all[-n:] + all[:-n] if n else all)

    def copy(self):
        return deque(self, self.maxlen)

    __copy__ = copy

    def __repr__(self):
        s = "deque(" + repr(list(self))
        return s + (")" if self.maxlen is None else ", maxlen=%d)" % self.maxlen)

    __str__ = __repr__


class defaultdict(dict):
    def __init__(self, default_factory=None, *a, **k):
        super().__init__(*a, **k)
        self.default_factory = default_factory

    def __getitem__(self, k):
        v = super().get(k, self)  # (self: is not there)
        if v is self:
            if self.default_factory is None:
                raise KeyError(k)
            v = self.default_factory()
            self[k] = v
        return v


class Counter(dict):
    def __init__(self, it=(), **k):
        super().__init__()
        self.update(it, **k)

    def __getitem__(self, k):
        return super().get(k, 0)

    def update(self, it=(), **k):
        for d in (it, k):
            if isinstance(d, dict):
                for x, n in d.items():
                    self[x] = self[x] + n
            else:
                for x in d:
                    self[x] = self[x] + 1

    def most_common(self, n=None):
        lst = sorted(self.items(), key=lambda t: -t[1])
        return lst if n is None else lst[:n]

    def elements(self):
        for x, n in self.items():
            for _ in range(n):
                yield x
