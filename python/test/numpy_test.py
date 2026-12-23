"""Compare modules/numpy.py with the real numpy: python3 test/numpy_test.py"""
import importlib.util
import os
import numpy as R

spec = importlib.util.spec_from_file_location("small", os.path.join(os.path.dirname(os.path.abspath(__file__)), "../modules/numpy.py"))
S = importlib.util.module_from_spec(spec)
spec.loader.exec_module(S)


def plain(x):
    return x.tolist() if hasattr(x, "tolist") else x


def same(a, b):
    if isinstance(a, list):
        return isinstance(b, list) and len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    return type(a) == type(b) and (a == b or abs(a - b) < 1e-5 * (1 + abs(a)))


M = "np.arange(12).reshape(3, 4)"
CASES = f"""
np.clip(5, 0, 3)
np.clip(-1.5, 0.0, 1.0)
np.clip(np.array([1, 5, 9]), 2, 6)
{M} * 2.5
np.array([1, 2, 3]) + np.array([0.5, 1.5, 2.5])
{M}.T
{M}[:, 1]
{M}[1]
{M}[0, 2]
{M}[:, ::-1]
{M}[..., 0]
{M}[1:, 1:3]
{M}.sum(axis=0)
{M}.mean(axis=1)
{M}[{M} > 5]
np.arange(24).reshape(2, -1, 4).max(axis=1)
np.arange(5) > 2
np.linspace(0, 1, 5)
np.arange(0, 1, 0.25)
np.where(np.arange(5) > 2, 1.0, 0.0)
np.sin(np.linspace(0, 3, 4))
np.sqrt(16.0)
np.dot([1, 2, 3], [4, 5, 6])
np.array([[1., 2.], [3., 4.]]) @ np.array([[0., 1.], [1., 0.]])
np.array([[1., 2.], [3., 4.]]) @ np.array([1., 1.])
np.cross([1, 0, 0], [0, 1, 0])
np.linalg.norm(np.array([[3., 4.], [6., 8.]]), axis=1)
np.linalg.norm([3.0, 4.0])
np.zeros((2, 3), dtype=np.float32) + 1
np.ones(3, dtype=np.int32) * 2
np.full((2, 2), 7)
np.array([300, -1, 5]).astype(np.uint8)
np.array([1.9, -1.9]).astype(int)
np.maximum([1, 5, 3], 2)
np.minimum(3, np.array([1, 5]))
np.stack([np.array([1, 2]), np.array([3, 4])], axis=1)
np.concatenate([[1, 2], [3]])
-np.array([1.0, -2.0])
10 - np.array([1, 2])
1.0 / np.array([2.0, 4.0])
np.array([5, -7]) % 3
np.array([5, 7]) // 2
abs(np.array([-1.5, 2.0]))
np.argmax([1, 9, 3])
np.array([[1], [2]]) + np.array([10, 20, 30])
np.radians(180.0)
np.arctan2(1.0, 1.0)
np.sum([1, 2, 3])
np.round(np.array([1.26, 2.74]), 1)
np.eye(3)
(np.array([0, 1]) > 0).any()
np.array([1, 2, 3])[-1]
{M}.flatten()
np.array([1, 2, 3])[[0, 2]]
""".strip().splitlines()
bad = 0
for c in CASES:
    r = s = None
    try:
        r, s = plain(eval(c, {"np": R})), plain(eval(c, {"np": S}))
        ok = same(r, s)
    except Exception as e:
        ok, s = False, repr(e)
    if not ok:
        bad += 1
        print("DIFFERENT", c, r, s)
out = []
for np in (R, S):
    a = np.arange(12).reshape(3, 4)
    a[1] = 0
    a[:, 2] = [7, 8, 9]
    a[a > 8] = -1
    b = np.zeros(4)
    b[1:3] += 2
    out.append((a.tolist(), b.tolist()))
bad += out[0] != out[1]
g = S.random.default_rng(3)
u = g.uniform(-1.0, 1.0, (100, 3)).astype(S.float32)
assert u.shape == (100, 3) and -1 <= u.min() and u.max() <= 1 and abs(u.mean()) < 0.2
assert {int(g.integers(0, 3)) for _ in range(100)} == {0, 1, 2} and g.choice([5, 6]) in (5, 6)
print(len(CASES) + 1, "cases,", bad, "different")
