# The C types Vec3, Quat and Mat4 against the classes in Python that they replaced
# (old.py): put this folder on the USB drive and read the log.
import time, random
import old
import pyxel.cube as new
random.seed(5)
r = lambda: random.uniform(-3, 3)
bad = n = 0
def flat(x):
    if isinstance(x, (int, float)): return [x]
    if x is None or isinstance(x, (str, bool)): return [x]
    if type(x).__name__ == "Mat4": return [x[i, j] for i in range(4) for j in range(4)]
    out = []
    for v in x: out += flat(v)
    return out
def check(what, f):
    global bad, n
    n += 1
    res = []
    for m in (old, new):
        try: res.append(flat(f(m)))
        except Exception as e: res.append([type(e).__name__])
    a, b = res
    if len(a) != len(b) or not all(p == q if isinstance(p, (str, bool)) or p is None else abs(p - q) <= 1e-4 * (1 + abs(p)) for p, q in zip(a, b)):
        bad += 1
        print("DIFFERENT", what, a, b)
for k in range(6):
    a, b, c, s, t = (r(), r(), r()), (r(), r(), r()), (r(), r(), r(), r()), r() * 40, random.random()
    e = (r() * 50, r() * 50, r() * 50)
    def V(m, x): return m.Vec3(*x)
    def Q(m, x=c): return m.Quat(*x).normalize()
    def M(m): return m.Mat4.compose(m.Vec3(*a), m.Quat(*c).normalize(), m.Vec3(1.5, 1.5, 1.5))
    for w in ("dot", "cross", "distance_to", "distance_squared_to", "angle_to", "min", "max", "reflect", "project"):
        check("Vec3." + w, lambda m: getattr(V(m, a), w)(V(m, b)))
    for w in ("length", "length_squared", "normalize"):
        check("Vec3." + w, lambda m: getattr(V(m, a), w)())
        check("Quat." + w, lambda m: getattr(m.Quat(*c), w)())
    for w in ("lerp", "slerp"): check("Vec3." + w, lambda m: getattr(V(m, a), w)(V(m, b), t))
    check("clamp_length", lambda m: V(m, a).clamp_length(1.2))
    for w in ("to_local", "to_world", "to_local_dir", "to_world_dir"):
        check("Vec3." + w, lambda m: getattr(V(m, b), w)(M(m)))
        check("Mat4." + w, lambda m: getattr(m.Mat4.from_euler(V(m, e)), w)(M(m)))
    for what, f in (("+", lambda m: V(m, a) + V(m, b)), ("-", lambda m: V(m, a) - V(m, b)), ("*", lambda m: V(m, a) * s),
                    ("r*", lambda m: 2 * V(m, a)), ("/", lambda m: V(m, a) / s), ("neg", lambda m: -V(m, a)),
                    ("==", lambda m: V(m, a) == V(m, a)), ("!=", lambda m: V(m, a) != V(m, b)), ("== tuple", lambda m: V(m, a) == a),
                    ("[]", lambda m: [V(m, a)[0], V(m, a)[-1]]), ("list", lambda m: list(V(m, a))), ("len", lambda m: len(V(m, a))),
                    ("in dict", lambda m: {V(m, a): 5}[V(m, a)]), ("quat *", lambda m: Q(m) * Q(m, c[1:] + c[:1])),
                    ("quat * vec", lambda m: Q(m) * V(m, a)), ("-quat", lambda m: -Q(m)), ("mat * mat", lambda m: M(m) * m.Mat4.from_euler(V(m, e))),
                    ("mat * vec", lambda m: M(m) * V(m, b)), ("mat ==", lambda m: M(m) == M(m)), ("pos", lambda m: M(m).pos),
                    ("rot", lambda m: M(m).rot), ("scale", lambda m: M(m).scale), ("mat[]", lambda m: M(m)[1, 2]),
                    ("bad index", lambda m: M(m)[4, 0]), ("too many", lambda m: m.Vec3(1, 2, 3, 4)),
                    ("no x", lambda m: V(m, a).q), ("identity", lambda m: m.Mat4()), ("IDENTITY", lambda m: m.Mat4.IDENTITY),
                    ("constants", lambda m: [m.Vec3.ZERO, m.Vec3.ONE, m.Vec3.UP, m.Vec3.DOWN, m.Vec3.LEFT, m.Vec3.RIGHT, m.Vec3.FORWARD, m.Vec3.BACK]),
                    ("Quat()", lambda m: m.Quat()), ("Quat.IDENTITY", lambda m: m.Quat.IDENTITY)): check(what, f)
    for w in ("conjugate", "inverse", "to_matrix", "to_euler", "to_axis_angle"): check("Quat." + w, lambda m: getattr(Q(m), w)())
    for w in ("dot", "angle_to"): check("Quat." + w, lambda m: getattr(Q(m), w)(Q(m, c[1:] + c[:1])))
    check("Quat.slerp", lambda m: Q(m).slerp(Q(m, c[1:] + c[:1]), t))
    check("Quat.from_axis_angle", lambda m: m.Quat.from_axis_angle(V(m, a), s))
    check("Quat.from_euler", lambda m: m.Quat.from_euler(V(m, e)))
    check("Quat.from_two_vectors", lambda m: m.Quat.from_two_vectors(V(m, a), V(m, b)))
    check("Quat.from_matrix", lambda m: m.Quat.from_matrix(m.Mat4.from_euler(V(m, e))))
    check("Quat.from_direction", lambda m: m.Quat.from_direction(V(m, a)))
    check("Quat.from_direction up", lambda m: m.Quat.from_direction(V(m, a), up=V(m, b)))
    for w in ("from_translation", "from_euler", "from_scale"): check("Mat4." + w, lambda m: getattr(m.Mat4, w)(V(m, a)))
    check("Mat4.from_quat", lambda m: m.Mat4.from_quat(Q(m)))
    check("Mat4.from_axis_angle", lambda m: m.Mat4.from_axis_angle(V(m, a), s))
    check("look_at", lambda m: m.Mat4.look_at(V(m, a), V(m, b)))
    check("look_at up", lambda m: m.Mat4.look_at(V(m, a), V(m, b), up=m.Vec3(1, 0, 0)))
    for w in ("translate", "scale_by"): check("Mat4." + w, lambda m: getattr(M(m), w)(V(m, b)))
    for w in ("rotate_x", "rotate_y", "rotate_z"): check("Mat4." + w, lambda m: getattr(M(m), w)(s))
    check("rotate", lambda m: M(m).rotate(V(m, b), s))
    for w in ("inverse", "transpose", "determinant"): check("Mat4." + w, lambda m: getattr(M(m), w)())
v = new.Vec3(1, 2, 3); v.x = 5; v.z += 1; v += new.Vec3(1, 1, 1); v *= 2
assert tuple(v) == (12, 6, 10) and repr(v) == "Vec3(12, 6, 10)", v
try: new.Vec3.UP.x = 3; print("DIFFERENT constant changed")
except AttributeError: pass
x, y, z = v
class Sub(new.Vec3): pass
print("VEC TEST:", n, "checks,", bad, "different")
for m in (old, new):
    a, b, M = m.Vec3(1, 2, 3), m.Vec3(2, 3, 4), m.Mat4.from_euler(m.Vec3(10, 20, 30))
    def go():
        t = time.ticks_us()
        for i in range(500): c = m.Vec3(i, 2, 3)
        t1 = time.ticks_us()
        for i in range(500): c = a + b
        t2 = time.ticks_us()
        for i in range(500): c = M * M
        t3 = time.ticks_us()
        for i in range(500): c = a.x
        t4 = time.ticks_us()
        print(m.__name__, "us each: Vec3() %.1f  + %.1f  Mat4 * %.1f  .x %.1f" % ((t1 - t) / 500, (t2 - t1) / 500, (t3 - t2) / 500, (t4 - t3) / 500))
    go()
