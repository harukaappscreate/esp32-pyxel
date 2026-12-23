# MicroPython's random, with more of what Python's has.
# Copyright (c) 2026 haruka_apps. MIT License.
import math as _math
from urandom import *
import urandom as _r

_random = _r.random


def choices(seq, weights=None, *, cum_weights=None, k=1):
    if cum_weights is None:
        if weights is None:
            return [_r.choice(seq) for _ in range(k)]
        cum_weights, s = [], 0
        for w in weights:
            s += w
            cum_weights.append(s)
    out = []
    for _ in range(k):
        x = _random() * cum_weights[-1]
        i = 0
        while i < len(cum_weights) - 1 and x >= cum_weights[i]:
            i += 1
        out.append(seq[i])
    return out


def shuffle(x):
    for i in range(len(x) - 1, 0, -1):
        j = _r.randint(0, i)
        x[i], x[j] = x[j], x[i]


def sample(seq, k):
    pool = list(seq)
    if not 0 <= k <= len(pool):
        raise ValueError("sample larger than population")
    out = []
    for _ in range(k):
        out.append(pool.pop(_r.randint(0, len(pool) - 1)))
    return out


def gauss(mu=0.0, sigma=1.0):
    u = 1.0 - _random()
    return mu + sigma * _math.sqrt(-2.0 * _math.log(u)) * _math.cos(6.2831853 * _random())


normalvariate = gauss


def triangular(low=0.0, high=1.0, mode=None):
    u = _random()
    c = 0.5 if mode is None else (mode - low) / (high - low)
    if u > c:
        u, c, low, high = 1.0 - u, 1.0 - c, high, low
    return low + (high - low) * _math.sqrt(u * c)


def expovariate(lambd=1.0):
    return -_math.log(1.0 - _random()) / lambd


# One with a state of its own (xorshift; other numbers than Python's).
class Random:
    def __init__(self, seed=None):
        self.seed(seed)

    def seed(self, seed=None):
        s = getrandbits(30) if seed is None else (seed if isinstance(seed, int) else hash(seed))
        s = (s ^ (s >> 32)) & 0xFFFFFFFF
        self._s = s * 1103515245 + 12345 & 0x3FFFFFFF or 1
        for _ in range(4):
            self.getrandbits(1)

    def getrandbits(self, k):
        if k > 24:
            return self.getrandbits(k - 24) << 24 | self.getrandbits(24)
        s = self._s
        s = (s ^ s << 11) & 0x3FFFFFFF  # small integers only: no garbage
        s ^= s >> 14
        s = (s ^ s << 5) & 0x3FFFFFFF
        self._s = s or 1
        return s >> (30 - k)

    def random(self):
        return self.getrandbits(22) / 4194304

    def uniform(self, a, b):
        return a + (b - a) * self.random()

    def randrange(self, a, b=None, step=1):
        if b is None:
            a, b = 0, a
        return a + step * int(self.random() * ((b - a + step - 1) // step))

    def randint(self, a, b):
        return a + int(self.random() * (b - a + 1))

    def choice(self, seq):
        return seq[int(self.random() * len(seq))]

    def shuffle(self, x):
        for i in range(len(x) - 1, 0, -1):
            j = self.randint(0, i)
            x[i], x[j] = x[j], x[i]

    def sample(self, seq, k):
        pool = list(seq)
        return [pool.pop(self.randint(0, len(pool) - 1)) for _ in range(k)]

    def gauss(self, mu=0.0, sigma=1.0):
        return mu + sigma * _math.sqrt(-2.0 * _math.log(1.0 - self.random())) * _math.cos(6.2831853 * self.random())

    normalvariate = gauss
