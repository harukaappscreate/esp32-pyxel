# Copyright (c) 2026 haruka_apps. MIT License.


def count(start=0, step=1):
    while True:
        yield start
        start += step


def cycle(it):
    all = list(it)
    while all:
        yield from all


def repeat(v, times=None):
    if times is None:
        while True:
            yield v
    for _ in range(times):
        yield v


def _chain(its):
    for it in its:
        yield from it


class chain:
    def __new__(cls, *its):
        return _chain(its)

    from_iterable = staticmethod(_chain)


def islice(it, *a):
    start, stop, step = (0, a[0], 1) if len(a) == 1 else (a + (None,))[:3]
    i, step = start or 0, step or 1
    if stop is not None and stop <= 0:
        return
    for n, v in enumerate(it):
        if stop is not None and n >= stop:
            return
        if n == i:
            yield v
            i += step
            if stop is not None and i >= stop:
                return


def takewhile(f, it):
    for v in it:
        if not f(v):
            return
        yield v


def dropwhile(f, it):
    it = iter(it)
    for v in it:
        if not f(v):
            yield v
            break
    yield from it


def filterfalse(f, it):
    for v in it:
        if not (v if f is None else f(v)):
            yield v


def starmap(f, it):
    for a in it:
        yield f(*a)


def accumulate(it, f=None, *, initial=None):
    v = initial
    for x in it:
        if v is None:
            v = x
        else:
            if v is initial:
                yield v
            v = v + x if f is None else f(v, x)
        yield v


def zip_longest(*its, fillvalue=None):
    its = [iter(it) for it in its]
    left = len(its)
    while True:
        row = []
        for i, it in enumerate(its):
            try:
                row.append(next(it))
            except StopIteration:
                row.append(fillvalue)
                if it is not _none:
                    its[i] = _none
                    left -= 1
        if not left:
            return
        yield tuple(row)


class _None:
    def __next__(self):
        raise StopIteration

    def __iter__(self):
        return self


_none = _None()


def pairwise(it):
    it = iter(it)
    for a in it:
        for b in it:
            yield a, b
            a = b


def groupby(it, key=None):
    all, last, first = [], None, True
    for v in it:
        k = v if key is None else key(v)
        if not first and k != last:
            yield last, iter(all)
            all = []
        all.append(v)
        last, first = k, False
    if not first:
        yield last, iter(all)


def product(*its, repeat=1):
    its = [list(it) for it in its] * repeat
    n = len(its)
    at = [0] * n
    if not all(its):
        return
    while True:
        yield tuple([its[i][at[i]] for i in range(n)])
        for i in range(n - 1, -1, -1):
            at[i] += 1
            if at[i] < len(its[i]):
                break
            at[i] = 0
        else:
            return


def permutations(it, r=None):
    all = tuple(it)
    r = len(all) if r is None else r
    for at in product(range(len(all)), repeat=r):
        if len(set(at)) == r:
            yield tuple([all[i] for i in at])


def combinations(it, r):
    all = tuple(it)
    for at in product(range(len(all)), repeat=r):
        if sorted(set(at)) == list(at):
            yield tuple([all[i] for i in at])


def tee(it, n=2):
    all = list(it)
    return tuple([iter(all) for _ in range(n)])
