# Type hints mean nothing to MicroPython; the names must be there.
# Copyright (c) 2026 haruka_apps. MIT License.


class _Any:
    def __getitem__(self, k):
        return self

    def __call__(self, *a, **k):
        return self

    def __or__(self, o):
        return self

    __ror__ = __or__


Any = _Any()
TYPE_CHECKING = False


def cast(to, v):
    return v


def overload(f):
    return f


final = no_type_check = overload


def NewType(name, to):
    return to


def TypeVar(name, *a, **k):
    return Any


class Generic:
    def __class_getitem__(cls, k):
        return cls


Protocol = Generic


NamedTuple = TypedDict = object


def __getattr__(name):  # List, Dict, Optional, Callable, ...
    if name[0] == "_":
        raise AttributeError(name)
    return Any
