# A tiny stand-in for numpy, for games that use a little of it: numbers, random
# numbers, and small arrays. Every element is a Python float or int, therefore
# this is slow; games that calculate with large arrays need the real numpy.
# Copyright (c) 2026 haruka_apps. MIT License.
import math as _m
import random as _random

pi = _m.pi
e = _m.e
inf = float("inf")
nan = float("nan")
newaxis = None

# This module has functions with the names of these.
_sum, _abs, _round = sum, abs, round


try:
    from _pyxelmore import arith as _arith
except ImportError:  # on a computer, for the test

    def _arith(op, a, b):
        import operator as o

        f = (o.add, o.sub, o.mul, o.truediv, o.floordiv, o.mod, o.pow, o.lt, o.le, o.gt, o.ge, o.eq, o.ne, o.and_,
             o.or_, o.xor, lambda x, y: x if x > y else y, lambda x, y: y if x > y else x)[op & 31]
        b = b if isinstance(b, list) else [b] * len(a)
        return [f(y, x) if op & 32 else f(x, y) for x, y in zip(a, b)]


def _nyi(what):
    raise NotImplementedError("numpy: %s is not in the small version on this board" % what)


class _Type:
    def __init__(self, name, f):
        self.__name__ = name
        self.f = f

    def __call__(self, x=0):
        return array(x, self) if isinstance(x, (list, tuple, ndarray)) else self.f(x)

    def __repr__(self):
        return self.__name__


def _wrap(bits, signed):
    mask = (1 << bits) - 1

    def f(x):
        x = int(x) & mask
        return x - mask - 1 if signed and x >> (bits - 1) else x

    return f


float16 = _Type("float16", float)
float32 = _Type("float32", float)
float64 = double = _Type("float64", float)
uint8 = _Type("uint8", _wrap(8, False))
int8 = _Type("int8", _wrap(8, True))
uint16 = _Type("uint16", _wrap(16, False))
int16 = _Type("int16", _wrap(16, True))
uint32 = _Type("uint32", _wrap(32, False))
int32 = _Type("int32", int)
int64 = intp = int_ = _Type("int64", int)
bool_ = _Type("bool", bool)
_NAMES = {float: float64, int: int64, bool: bool_}
for _t in (float16, float32, float64, uint8, int8, uint16, int16, uint32, int32, int64, bool_):
    _NAMES[_t.__name__] = _t


def dtype(t):
    if isinstance(t, _Type):
        return t
    return _NAMES[t]


def _size(shape):
    n = 1
    for s in shape:
        n *= s
    return n


class ndarray:
    # Elements in one list, row by row.
    def __init__(self, data, shape, dtype):
        self._d = data
        self.shape = shape
        self.dtype = dtype

    @property
    def ndim(self):
        return len(self.shape)

    @property
    def size(self):
        return len(self._d)

    @property
    def T(self):
        if len(self.shape) < 2:
            return self
        h, w = self.shape
        return ndarray([self._d[y * w + x] for x in range(w) for y in range(h)], (w, h), self.dtype)

    def __len__(self):
        return self.shape[0]

    def __repr__(self):
        return "array(%r)" % (self.tolist(),)

    def tolist(self):
        if len(self.shape) == 1:
            return list(self._d)
        n = _size(self.shape[1:])
        return [ndarray(self._d[i * n : i * n + n], self.shape[1:], self.dtype).tolist() for i in range(self.shape[0])]

    def __iter__(self):
        if len(self.shape) == 1:
            return iter(self._d)
        return iter([self[i] for i in range(self.shape[0])])

    def __float__(self):
        return float(self.item())

    def __int__(self):
        return int(self.item())

    def __bool__(self):
        return bool(self.item())

    def item(self):
        if len(self._d) != 1:
            raise ValueError("only arrays with one element can be converted")
        return self._d[0]

    def copy(self):
        return ndarray(list(self._d), self.shape, self.dtype)

    def astype(self, t):
        t = dtype(t)
        return ndarray([t.f(x) for x in self._d], self.shape, t)

    def reshape(self, *shape):
        if len(shape) == 1 and isinstance(shape[0], (tuple, list)):
            shape = tuple(shape[0])
        if -1 in shape:
            rest = -_size(shape)
            shape = tuple([len(self._d) // rest if s == -1 else s for s in shape])
        if _size(shape) != len(self._d):
            raise ValueError("cannot reshape array")
        return ndarray(self._d, shape, self.dtype)

    def ravel(self):
        return ndarray(self._d, (len(self._d),), self.dtype)

    def flatten(self):
        return self.copy().ravel()

    # Which elements a[key] means: (list of positions, shape)
    def _find(self, key):
        if isinstance(key, ndarray):
            if key.dtype is bool_:
                if key.shape == self.shape:
                    at = [i for i, x in enumerate(key._d) if x]
                    return at, (len(at),)
                key = [i for i, x in enumerate(key._d) if x]
            else:
                key = list(key._d)
        if not isinstance(key, tuple):
            key = (key,)
        if Ellipsis in key:
            i = key.index(Ellipsis)
            key = key[:i] + (slice(None),) * (len(self.shape) - len(key) + 1) + key[i + 1 :]
        at, shape, step = [0], [], len(self._d)
        for axis, n in enumerate(self.shape):
            step //= n or 1
            k = key[axis] if axis < len(key) else slice(None)
            if isinstance(k, slice):
                r = range(n)[k]
                shape.append(len(r))
            elif isinstance(k, (list, ndarray)):
                r = [int(i) for i in k]
                shape.append(len(r))
            else:
                k = int(k)
                if not -n <= k < n:
                    raise IndexError("index %d is out of bounds for axis %d with size %d" % (k, axis, n))
                r = (k % n,)
            at = [a + i * step for a in at for i in r]
        return at, tuple(shape)

    def __getitem__(self, key):
        if isinstance(key, int) and len(self.shape) == 1:
            return self._d[key]
        at, shape = self._find(key)
        d = self._d
        if not shape:
            return d[at[0]]
        return ndarray([d[i] for i in at], shape, self.dtype)

    def __setitem__(self, key, v):
        f, d = self.dtype.f, self._d
        if isinstance(key, int) and len(self.shape) == 1:
            d[key] = f(v)
            return
        at, shape = self._find(key)
        if isinstance(v, (list, tuple, ndarray)):
            v = broadcast_to(v, shape)._d
            for i, x in zip(at, v):
                d[i] = f(x)
        else:
            v = f(v)
            for i in at:
                d[i] = v

    # op: a number of _arith (below); t: the type of the result
    def _op(self, o, op, t=None):
        if isinstance(o, (ndarray, list, tuple)):
            o = asarray(o)
            t = t or (self.dtype if o.dtype.f is not float else o.dtype)
            if o.shape == self.shape:
                return ndarray(_arith(op, self._d, o._d), self.shape, t)
            s = _broadcast(self.shape, o.shape)
            return ndarray(_arith(op, broadcast_to(self, s)._d, broadcast_to(o, s)._d), s, t)
        t = t or (float64 if isinstance(o, float) and self.dtype.f is not float else self.dtype)
        return ndarray(_arith(op, self._d, o), self.shape, t)

    def __add__(self, o):
        return self._op(o, 0)

    __radd__ = __add__

    def __sub__(self, o):
        return self._op(o, 1)

    def __rsub__(self, o):
        return self._op(o, 33)

    def __mul__(self, o):
        return self._op(o, 2)

    __rmul__ = __mul__

    def __truediv__(self, o):
        return self._op(o, 3, float64)

    def __rtruediv__(self, o):
        return self._op(o, 35, float64)

    def __floordiv__(self, o):
        return self._op(o, 4)

    def __mod__(self, o):
        return self._op(o, 5)

    def __pow__(self, o):
        return self._op(o, 6)

    def __neg__(self):
        return ndarray([-a for a in self._d], self.shape, self.dtype)

    def __abs__(self):
        return ndarray([_abs(a) for a in self._d], self.shape, self.dtype)

    def __and__(self, o):
        return self._op(o, 13)

    def __or__(self, o):
        return self._op(o, 14)

    def __xor__(self, o):
        return self._op(o, 15)

    def __invert__(self):
        if self.dtype is bool_:
            return ndarray([not a for a in self._d], self.shape, bool_)
        return ndarray([~a for a in self._d], self.shape, self.dtype)

    def __lt__(self, o):
        return self._op(o, 7, bool_)

    def __le__(self, o):
        return self._op(o, 8, bool_)

    def __gt__(self, o):
        return self._op(o, 9, bool_)

    def __ge__(self, o):
        return self._op(o, 10, bool_)

    def __eq__(self, o):
        return self._op(o, 11, bool_)

    def __ne__(self, o):
        return self._op(o, 12, bool_)

    def __matmul__(self, o):
        return dot(self, o)

    def _along(self, f, axis):
        if axis is None:
            return f(self._d)
        axis %= len(self.shape)
        n = self.shape[axis]
        rest = self.shape[:axis] + self.shape[axis + 1 :]
        step = _size(self.shape[axis + 1 :])
        out = []
        for i in range(_size(self.shape[:axis])):
            for j in range(step):
                a = i * n * step + j
                out.append(f(self._d[a : a + n * step : step]))
        return ndarray(out, rest, self.dtype) if rest else out[0]

    def sum(self, axis=None):
        return self._along(_sum, axis)

    def min(self, axis=None):
        return self._along(min, axis)

    def max(self, axis=None):
        return self._along(max, axis)

    def mean(self, axis=None):
        return self._along(lambda d: _sum(d) / len(d), axis)

    def argmin(self, axis=None):
        return self._along(lambda d: d.index(min(d)), axis)

    def argmax(self, axis=None):
        return self._along(lambda d: d.index(max(d)), axis)

    def any(self, axis=None):
        return self._along(any, axis)

    def all(self, axis=None):
        return self._along(all, axis)

    def clip(self, lo, hi):
        return clip(self, lo, hi)

    def fill(self, v):
        self[:] = v

    def dot(self, o):
        return dot(self, o)

    def tobytes(self):
        from array import array as a

        c = {"uint8": "B", "int8": "b", "uint16": "H", "int16": "h", "uint32": "I", "int32": "i", "float32": "f"}
        return bytes(a(c.get(self.dtype.__name__, "f"), self._d))


def _broadcast(a, b):
    n = max(len(a), len(b))
    a, b = (1,) * (n - len(a)) + a, (1,) * (n - len(b)) + b
    for x, y in zip(a, b):
        if x != y and 1 not in (x, y):
            raise ValueError("shapes do not fit together")
    return tuple([max(x, y) for x, y in zip(a, b)])


def broadcast_to(a, shape):
    a = asarray(a)
    if a.shape == shape:
        return a
    s = (1,) * (len(shape) - len(a.shape)) + a.shape
    at, step = [0], len(a._d)
    for have, want in zip(s, shape):
        step //= have
        if have != want and have != 1:
            raise ValueError("shapes do not fit together")
        r = [i * step if have > 1 else 0 for i in range(want)]
        at = [p + i for p in at for i in r]
    return ndarray([a._d[i] for i in at], shape, a.dtype)


def array(x, dtype=None, copy=True):
    if isinstance(x, ndarray):
        return x.astype(dtype) if dtype is not None else x.copy()
    if isinstance(x, (int, float)):
        data, shape = [x], ()
    else:
        x = list(x)
        if x and isinstance(x[0], (list, tuple, ndarray)):
            rows = [array(r) for r in x]
            data = []
            for r in rows:
                if r.shape != rows[0].shape:
                    raise ValueError("rows differ in length")
                data.extend(r._d)
            shape = (len(rows),) + rows[0].shape
        else:
            data, shape = x, (len(x),)
    if dtype is None:
        if any(isinstance(v, float) for v in data):
            t = float64
        elif data and all(isinstance(v, bool) for v in data):
            t = bool_
        else:
            t = int64 if data else float64
    else:
        t = _NAMES.get(dtype, dtype)
    f = t.f
    return ndarray([f(v) for v in data], shape, t)


def asarray(x, dtype=None):
    if isinstance(x, ndarray) and (dtype is None or x.dtype is _NAMES.get(dtype, dtype)):
        return x
    return array(x, dtype)


def _shape(s):
    return (s,) if isinstance(s, int) else tuple(s)


def full(shape, v, dtype=None):
    shape = _shape(shape)
    t = _NAMES.get(dtype, dtype) or (float64 if isinstance(v, float) else int64)
    return ndarray([t.f(v)] * _size(shape), shape, t)


def zeros(shape, dtype=None):
    return full(shape, 0, dtype or float64)


def ones(shape, dtype=None):
    return full(shape, 1, dtype or float64)


empty = zeros


def zeros_like(a, dtype=None):
    a = asarray(a)
    return full(a.shape, 0, dtype or a.dtype)


def ones_like(a, dtype=None):
    a = asarray(a)
    return full(a.shape, 1, dtype or a.dtype)


def eye(n, dtype=None):
    a = zeros((n, n), dtype)
    for i in range(n):
        a[i, i] = 1
    return a


identity = eye


def arange(a, b=None, step=1, dtype=None):
    if b is None:
        a, b = 0, a
    if isinstance(a, int) and isinstance(b, int) and isinstance(step, int):
        return array(list(range(a, b, step)), dtype or int64)
    return array([a + i * step for i in range(max(0, _m.ceil((b - a) / step)))], dtype or float64)


def linspace(a, b, n=50, endpoint=True, dtype=None):
    d = (n - 1 if endpoint else n) or 1
    return array([a + (b - a) * i / d for i in range(n)], dtype or float64)


def _each(f):
    def g(x, *rest):
        if isinstance(x, (ndarray, list, tuple)):
            x = asarray(x)
            return ndarray([f(v) for v in x._d], x.shape, x.dtype if x.dtype.f is float else float64)
        return f(x)

    return g


sin, cos, tan = _each(_m.sin), _each(_m.cos), _each(_m.tan)
arcsin, arccos, arctan = _each(_m.asin), _each(_m.acos), _each(_m.atan)
sqrt, exp, log = _each(_m.sqrt), _each(_m.exp), _each(_m.log)
floor, ceil, trunc = _each(lambda x: float(_m.floor(x))), _each(lambda x: float(_m.ceil(x))), _each(lambda x: float(int(x)))
rint = _each(lambda x: float(_round(x)))
radians = deg2rad = _each(_m.radians)
degrees = rad2deg = _each(_m.degrees)
sign = _each(lambda x: (x > 0) - (x < 0))
square = _each(lambda x: x * x)
fabs = _each(lambda x: float(_abs(x)))


def absolute(x):
    return _abs(asarray(x) if isinstance(x, (list, tuple)) else x)


abs = absolute


def round(x, n=0):
    if isinstance(x, ndarray):
        return ndarray([_round(v, n) for v in x._d], x.shape, x.dtype)
    return _round(x, n)


around = round


# A function of two numbers or arrays; op: its number in _arith if it has one.
def _two(f, op=None):
    def g(a, b):
        swap = 0
        if not isinstance(a, (ndarray, list, tuple)):
            if not isinstance(b, (ndarray, list, tuple)):
                return f(a, b)
            a, b, swap = b, a, 32
        a = asarray(a)
        if op is not None:
            return a._op(b, op + swap)
        if isinstance(b, (ndarray, list, tuple)):
            b = asarray(b)
            s = _broadcast(a.shape, b.shape)
            return ndarray([f(x, y) for x, y in zip(broadcast_to(a, s)._d, broadcast_to(b, s)._d)], s, float64)
        return ndarray([f(b, x) if swap else f(x, b) for x in a._d], a.shape, float64)

    return g


maximum = _two(lambda a, b: a if a > b else b, 16)
minimum = _two(lambda a, b: b if a > b else a, 17)
arctan2 = _two(_m.atan2)
hypot = _two(lambda a, b: _m.sqrt(a * a + b * b))
mod = _two(lambda a, b: a % b, 5)
power = _two(lambda a, b: a**b, 6)


def clip(x, lo, hi):
    if isinstance(x, (ndarray, list, tuple)):
        return minimum(maximum(x, lo), hi)
    return lo if x < lo else hi if x > hi else x


def where(c, a=None, b=None):
    c = asarray(c)
    if a is None:
        return (array([i for i, x in enumerate(c._d) if x], int64),)
    s = c.shape
    for x in (a, b):
        if isinstance(x, (ndarray, list, tuple)):
            s = _broadcast(s, asarray(x).shape)
    a, b, c = broadcast_to(a, s), broadcast_to(b, s), broadcast_to(c, s)
    t = float64 if float in (a.dtype.f, b.dtype.f) else a.dtype
    return ndarray([x if k else y for k, x, y in zip(c._d, a._d, b._d)], s, t)


def dot(a, b):
    a, b = asarray(a), asarray(b)
    if len(a.shape) == 1 and len(b.shape) == 1:
        return _sum([x * y for x, y in zip(a._d, b._d)])
    if len(b.shape) == 1:
        w = a.shape[1]
        return array([_sum([a._d[i * w + k] * b._d[k] for k in range(w)]) for i in range(a.shape[0])])
    if len(a.shape) == 1:
        return dot(b.T, a)
    (h, n), (_, w) = a.shape, b.shape
    return ndarray([_sum([a._d[y * n + k] * b._d[k * w + x] for k in range(n)]) for y in range(h) for x in range(w)], (h, w), float64)


matmul = dot


def cross(a, b):
    a, b = asarray(a)._d, asarray(b)._d
    return array([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]])




def sum(a, axis=None):
    return asarray(a).sum(axis)


def mean(a, axis=None):
    return asarray(a).mean(axis)


def amax(a, axis=None):
    return asarray(a).max(axis)


def amin(a, axis=None):
    return asarray(a).min(axis)


def argmin(a, axis=None):
    return asarray(a).argmin(axis)


def argmax(a, axis=None):
    return asarray(a).argmax(axis)


def concatenate(arrays, axis=0):
    a = [asarray(x) for x in arrays]
    if axis == 0:
        d = []
        for x in a:
            d.extend(x._d)
        return ndarray(d, (_sum([x.shape[0] for x in a]),) + a[0].shape[1:], a[0].dtype)
    if axis in (1, -1) and len(a[0].shape) == 2:
        return concatenate([x.T for x in a]).T
    _nyi("concatenate(axis=%d)" % axis)


def stack(arrays, axis=0):
    a = array([asarray(x) for x in arrays])
    if axis == 0:
        return a
    if axis in (1, -1) and len(a.shape) == 2:
        return a.T
    _nyi("stack(axis=%d)" % axis)


column_stack = lambda arrays: stack(arrays, 1)
vstack = lambda arrays: concatenate([asarray(a).reshape(-1, asarray(a).shape[-1]) for a in arrays])


def isfinite(x):
    return x == x and x not in (inf, -inf)


def isnan(x):
    return x != x


class _Linalg:
    @staticmethod
    def norm(a, axis=None):
        a = asarray(a)
        return sqrt((a * a).sum(axis))


linalg = _Linalg


# numpy.random: other numbers than the real one, also with the same seed.
class _Generator:
    def __init__(self, seed=None):
        self._r = _random.Random(seed)

    def _make(self, f, size, t):
        if size is None:
            return f()
        shape = _shape(size)
        return ndarray([f() for _ in range(_size(shape))], shape, t)

    def random(self, size=None):
        return self._make(self._r.random, size, float64)

    def uniform(self, low=0.0, high=1.0, size=None):
        d, r = high - low, self._r.random
        return self._make(lambda: low + d * r(), size, float64)

    def integers(self, low, high=None, size=None, dtype=None, endpoint=False):
        if high is None:
            low, high = 0, low
        d, r = high - low + (1 if endpoint else 0), self._r.random
        return self._make(lambda: low + int(r() * d), size, int64)

    def normal(self, loc=0.0, scale=1.0, size=None):
        return self._make(lambda: self._r.gauss(loc, scale), size, float64)

    def standard_normal(self, size=None):
        return self.normal(0.0, 1.0, size)

    def choice(self, a, size=None, replace=True, p=None):
        a = list(range(a)) if isinstance(a, int) else list(a)
        if p is not None:
            f = lambda: _random.choices(a, list(p))[0]
        elif not replace and size is not None:
            return array(self._r.sample(a, _size(_shape(size)))).reshape(_shape(size))
        else:
            f = lambda: self._r.choice(a)
        if size is None:
            return f()
        return array([f() for _ in range(_size(_shape(size)))]).reshape(_shape(size))

    def shuffle(self, x):
        self._r.shuffle(x)

    def permutation(self, x):
        x = list(range(x)) if isinstance(x, int) else list(x)
        self._r.shuffle(x)
        return array(x)


class _RandomModule(_Generator):
    Generator = _Generator
    RandomState = _Generator
    default_rng = staticmethod(_Generator)

    def seed(self, seed=None):
        self._r.seed(seed)

    def rand(self, *shape):
        return self.random(shape or None)

    def randn(self, *shape):
        return self.normal(0.0, 1.0, shape or None)

    def randint(self, low, high=None, size=None, dtype=None):
        return self.integers(low, high, size)


random = _RandomModule()


def __getattr__(name):
    _nyi(name)
