# Copyright (c) 2026 haruka_apps. MIT License.


def copy(x):
    if isinstance(x, (list, dict, set)):
        return x.copy()
    if isinstance(x, bytearray):
        return bytearray(x)
    if hasattr(x, "__copy__"):
        return x.__copy__()
    if not hasattr(x, "__dict__") or isinstance(x, type):
        return x
    return _object(x, lambda v: v)


def _object(x, f):
    y = object.__new__(type(x))
    for k, v in x.__dict__.items():
        setattr(y, k, f(v))
    return y


def deepcopy(x, memo=None):
    if memo is None:
        memo = {}
    if id(x) in memo:
        return memo[id(x)]
    f = lambda v: deepcopy(v, memo)
    if isinstance(x, list):
        y = memo[id(x)] = []
        y.extend([f(v) for v in x])
    elif isinstance(x, dict):
        y = memo[id(x)] = type(x)()
        for k, v in x.items():
            y[k] = f(v)
    elif isinstance(x, tuple):
        y = tuple([f(v) for v in x])
    elif isinstance(x, (set, bytearray)):
        y = copy(x)
    elif hasattr(x, "__deepcopy__"):
        y = x.__deepcopy__(memo)
    elif hasattr(x, "__dict__") and not isinstance(x, type) and not callable(x):
        y = _object(x, f)
    else:
        return x
    memo[id(x)] = y
    return y
