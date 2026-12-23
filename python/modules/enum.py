# Enum for MicroPython. The members of IntEnum, IntFlag, Flag and StrEnum are
# plain numbers and texts here: no name, but everything else works.
# Copyright (c) 2026 haruka_apps. MIT License.
_n = 0


class auto:
    def __init__(self):
        global _n
        _n += 1
        self.at = _n


def _values(cls, flag):
    # What is a member, in the order of the class (as far as it is known: of
    # the autos) or of the values.
    all = []
    for k, v in cls.__dict__.items():
        if k[0] != "_" and (isinstance(v, (auto, int, float, str, tuple, list, dict, bytes)) or v is None):
            all.append((k, v))
    autos = [m for m in all if isinstance(m[1], auto)]
    autos.sort(key=lambda m: m[1].at)
    all = [m for m in all if not isinstance(m[1], auto)]
    try:
        all.sort(key=lambda m: m[1])
    except TypeError:
        pass
    last = max([v for k, v in all if isinstance(v, int)], default=0)
    for k, v in autos:
        if flag:
            last = last * 2 if last else 1
            while last & (last - 1):
                last &= last - 1
        else:
            last += 1
        all.append((k, last))
    return all


class Enum:
    def __init_subclass__(cls):
        all = _values(cls, False)
        if not all:
            return
        cls._names_ = names = {}
        cls._values_ = values = []
        for k, v in all:
            for m in values:
                if m.value == v:
                    break  # another name for the same
            else:
                m = object.__new__(cls)
                m.name = m._name_ = k
                m.value = m._value_ = v
                values.append(m)
                own = getattr(cls, "__init__", None)
                if own is not None and isinstance(v, tuple):
                    m.__init__(*v)
            names[k] = m
            setattr(cls, k, m)

    def __new__(cls, value):
        for m in cls._values_:
            if m is value or m.value == value:
                return m
        raise ValueError("%r is not a valid %s" % (value, cls.__name__))

    def __init__(self, *a):
        pass

    def __class_iter__(cls):
        return cls._values_

    def __class_getitem__(cls, name):
        return cls._names_[name]

    def __repr__(self):
        return "<%s.%s: %r>" % (type(self).__name__, self.name, self.value)

    def __str__(self):
        return "%s.%s" % (type(self).__name__, self.name)

    def __hash__(self):
        return hash(self.name)


class _Plain:
    _flag_ = False

    def __init_subclass__(cls):
        cls._names_ = names = {}
        for k, v in _values(cls, cls._flag_):
            names[k] = v
            setattr(cls, k, v)

    def __new__(cls, value):
        if not cls._flag_ and value not in cls._names_.values():
            raise ValueError("%r is not a valid %s" % (value, cls.__name__))
        return value

    def __class_iter__(cls):
        return sorted(set(cls._names_.values()))

    def __class_getitem__(cls, name):
        return cls._names_[name]


class IntEnum(_Plain):
    pass


class StrEnum(_Plain):
    pass


class Flag(_Plain):
    _flag_ = True


class IntFlag(_Plain):
    _flag_ = True


def unique(cls):
    return cls
