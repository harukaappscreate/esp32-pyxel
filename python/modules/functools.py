# Copyright (c) 2026 haruka_apps. MIT License.


def partial(f, *args, **kw):
    def call(*a, **k):
        if kw:
            k = dict(kw, **k)
        return f(*(args + a), **k)

    return call


def reduce(f, it, *start):
    it = iter(it)
    v = start[0] if start else next(it)
    for x in it:
        v = f(v, x)
    return v


def wraps(f, *a, **k):
    return lambda g: g


def update_wrapper(g, f, *a, **k):
    return g


def lru_cache(maxsize=128, typed=False):
    def deco(f):
        kept = {}

        def call(*a, **k):
            key = (a, tuple(sorted(k.items()))) if k else a
            if key in kept:
                return kept[key]
            v = f(*a, **k)
            if maxsize is not None and not callable(maxsize) and len(kept) >= maxsize:
                kept.clear()
            kept[key] = v
            return v

        call_clear = kept.clear
        return call

    return deco(maxsize) if callable(maxsize) else deco


def cache(f):
    return lru_cache(None)(f)


def cmp_to_key(f):
    class Key:
        def __init__(self, v):
            self.v = v

        def __lt__(self, o):
            return f(self.v, o.v) < 0

    return Key


def total_ordering(cls):
    if hasattr(cls, "__lt__"):
        cls.__gt__ = lambda a, b: not (a < b or a == b)
        cls.__le__ = lambda a, b: a < b or a == b
        cls.__ge__ = lambda a, b: not a < b
    return cls
