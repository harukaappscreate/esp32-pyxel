# MicroPython's re, with more of what Python's has: findall, finditer,
# fullmatch, and re.IGNORECASE for letters from a to z.
# Copyright (c) 2026 haruka_apps. MIT License.
import ure as _re

I = IGNORECASE = 2
M = MULTILINE = 8  # accepted, without effect
S = DOTALL = 16  # "." matches every character anyway
U = UNICODE = 32
A = ASCII = 256
error = ValueError


class Match:
    # raw: what was searched (the text, or its UTF-8 bytes if it is not ASCII,
    # because ure counts bytes)
    def __init__(self, m, text, raw):
        self._m = m
        self.string = text
        self._raw = raw

    def _one(self, k, default=None):
        a, b = self._m.span(k)
        if a < 0:
            return default
        t = self._raw[a:b]
        return t if self._raw is self.string else t.decode()

    def group(self, *n):
        if len(n) < 2:
            return self._one(n[0] if n else 0)
        return tuple([self._one(k) for k in n])

    def __getitem__(self, n):
        return self._one(n)

    def groups(self, default=None):
        return tuple([self._one(k + 1, default) for k in range(len(self._m.groups()))])

    def span(self, n=0):
        a, b = self._m.span(n)
        if self._raw is self.string or a < 0:
            return a, b
        a = len(self._raw[:a].decode())
        return a, a + len(self._one(n))

    def start(self, n=0):
        return self.span(n)[0]

    def end(self, n=0):
        return self.span(n)[1]

    def expand(self, t):
        out, i = [], 0
        while i < len(t):
            c = t[i]
            if c == "\\" and i + 1 < len(t):
                i += 1
                c = t[i]
                if c == "g" and t[i + 1 : i + 2] == "<":
                    j = t.index(">", i)
                    c, i = self._one(int(t[i + 2 : j]), ""), j
                elif c.isdigit():
                    c = self._one(int(c), "")
                else:
                    c = {"n": "\n", "t": "\t"}.get(c, c)
            out.append(c)
            i += 1
        return "".join(out)


def _raw(s):
    if isinstance(s, str):
        b = s.encode()
        if len(b) != len(s):
            return b
    return s


class Pattern:
    def __init__(self, pattern, flags=0):
        self.pattern = pattern
        self.flags = flags
        self._r = _re.compile(_lower(pattern) if flags & I else pattern)

    def _find(self, f, s, pos=0, end=None):
        raw = _raw(s)
        if raw is not s and (pos or end is not None):  # characters to bytes
            end = None if end is None else len(s[:end].encode())
            pos = len(s[:pos].encode())
        t = raw.lower() if self.flags & I else raw
        m = f(t, pos) if end is None else f(t, pos, end)
        return Match(m, s, raw) if m else None

    def match(self, s, *pos):
        return self._find(self._r.match, s, *pos)

    def search(self, s, *pos):
        return self._find(self._r.search, s, *pos)

    def fullmatch(self, s, *pos):
        m = self.match(s, *pos)
        return m if m and m.end() == (pos[1] if len(pos) > 1 else len(s)) else None

    def finditer(self, s):
        raw = _raw(s)
        t = raw.lower() if self.flags & I else raw
        f = self._r.search
        at = 0
        while at <= len(t):
            m = f(t, at)
            if not m:
                return
            a, b = m.span(0)
            yield Match(m, s, raw)
            at = b if b > a else b + 1

    def findall(self, s):
        out = []
        for m in self.finditer(s):
            g = m.groups("")
            out.append(g if len(g) > 1 else g[0] if g else m._one(0))
        return out

    def split(self, s, maxsplit=0):
        out, at = [], 0
        for m in self.finditer(s):
            a, b = m.span()
            if a == b:
                continue
            out.append(s[at:a])
            out.extend(m.groups())
            at = b
            maxsplit -= 1
            if maxsplit == 0:
                break
        out.append(s[at:])
        return out

    def sub(self, repl, s, count=0):
        if not self.flags & I and not callable(repl):
            return self._r.sub(repl, s, count)
        out, at = [], 0
        for m in self.finditer(s):
            a, b = m.span()
            out.append(s[at:a])
            out.append(repl(m) if callable(repl) else m.expand(repl))
            at = b
            count -= 1
            if count == 0:
                break
        out.append(s[at:])
        return "".join(out)


def _lower(p):  # but not the letter after a backslash: \S is not \s
    out, i = [], 0
    while i < len(p):
        if p[i] == "\\":
            out.append(p[i : i + 2])
            i += 2
        else:
            out.append(p[i].lower())
            i += 1
    return "".join(out)


_cache = {}


def compile(pattern, flags=0):
    if isinstance(pattern, Pattern):
        return pattern
    p = _cache.get((pattern, flags))
    if p is None:
        if len(_cache) > 20:
            _cache.clear()
        p = _cache[pattern, flags] = Pattern(pattern, flags)
    return p


def match(pattern, s, flags=0):
    return compile(pattern, flags).match(s)


def search(pattern, s, flags=0):
    return compile(pattern, flags).search(s)


def fullmatch(pattern, s, flags=0):
    return compile(pattern, flags).fullmatch(s)


def findall(pattern, s, flags=0):
    return compile(pattern, flags).findall(s)


def finditer(pattern, s, flags=0):
    return compile(pattern, flags).finditer(s)


def split(pattern, s, maxsplit=0, flags=0):
    return compile(pattern, flags).split(s, maxsplit)


def sub(pattern, repl, s, count=0, flags=0):
    return compile(pattern, flags).sub(repl, s, count)


def escape(s):
    return "".join([c if c.isalpha() or c.isdigit() or c == "_" or ord(c) > 127 else "\\" + c for c in s])
