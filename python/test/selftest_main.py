import gc, sys, math, random, array, json, re, time
import pyxel
from pyxel.cube import Vec3, Mat4, Node, Mesh

def deep(n, f):
    if n == 0:
        return f()
    a, b, c, d = n, n * 2, n * 3, n * 1.5
    try:
        r = deep(n - 1, f)
    finally:
        assert (a, b, c, d) == (n, n * 2, n * 3, n * 1.5), "registers"
    return r + a

def boom():
    raise KeyError("boom")

def gen(n):
    for i in range(n):
        try:
            yield i
        except ValueError:
            yield -i

def t_exceptions():
    s = 0
    for k in range(400):
        x, y, z = k, k * 0.5, str(k)
        for depth in (0, 1, 2, 3, 5, 8):
            try:
                deep(depth, boom)
                assert False
            except KeyError as e:
                s += depth
                assert e.args[0] == "boom"
        assert (x, y, z) == (k, k * 0.5, str(k))
        try:
            [][k]
        except IndexError:
            s += 1
        try:
            open("/game/none")
        except OSError as e:
            s += e.args[0]
        g = gen(5)
        next(g); next(g)
        assert g.throw(ValueError()) == -1
        assert sum(gen(10)) == 45
        assert deep(6, lambda: 1) == 22
    return s

def t_recursion():
    def f(n):
        return f(n + 1)
    for _ in range(3):
        try:
            f(0)
        except RuntimeError as e:
            r = str(e)
    return r

def t_gc():
    random.seed(1)
    keep = []
    for k in range(20000):
        n = random.randint(1, 60)
        o = [k, bytearray(n), "x%d" % k, (k, k + 1), {k: n}, array.array("f", [k] * (n % 9 + 1)), k * 1e30 if k % 7 == 0 else 10 ** (k % 30)]
        if len(keep) < 500:
            keep.append(o)
        else:
            j = random.randint(0, 499)
            v = keep[j]
            i = v[0]
            assert v[2] == "x%d" % i and v[3] == (i, i + 1) and len(v[1]) == v[4][i] and v[5][0] == i and not any(v[1]), "memory"
            keep[j] = o
        if k % 50 == 0:
            keep[k % len(keep)][1].extend(b"\0" * 0)
    return gc.mem_free() > 1000000

def t_misc():
    assert json.loads('{"a": [1, 2.5, null]}') == {"a": [1, 2.5, None]}
    assert re.match("(a+)b", "aaab").group(1) == "aaa"
    assert abs(math.sin(1) - 0.841471) < 1e-5 and round(2.5) == 2 and 7 // -2 == -4 and 2 ** 100 == 1267650600228229401496703205376
    assert "%.2f %5d %s" % (3.14159, 42, [1]) == "3.14    42 [1]" and f"{255:#x} {1.5}" == "0xff 1.5"
    assert sorted([3, 1, 2], key=lambda v: -v) == [3, 2, 1]
    m = Mat4.from_translation(Vec3(1, 2, 3)) * Mat4.from_euler(Vec3(0, 90, 0))
    p = m.pos
    assert (p.x, p.y, p.z) == (1, 2, 3)
    return True

res = []
for f in (t_exceptions, t_recursion, t_gc, t_misc):
    t = time.time()
    try:
        r = f()
    except Exception as e:
        sys.print_exception(e)
        r = "FAILED"
    print("SELFTEST", f.__name__, r)
print("SELFTEST done")
raise ValueError("this is the end of the test")
