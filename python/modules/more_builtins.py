# Names that CPython has built in and MicroPython has not. (Imported by the
# launcher, for all games.)
# Copyright (c) 2026 haruka_apps. MIT License.
import builtins as _b

_b.FileNotFoundError = _b.PermissionError = _b.FileExistsError = _b.IsADirectoryError = OSError
_b.NotADirectoryError = _b.TimeoutError = _b.ConnectionError = _b.IOError = _b.EnvironmentError = OSError
_b.ModuleNotFoundError = ImportError
_b.RecursionError = _b.SystemError = RuntimeError
_b.FloatingPointError = ArithmeticError
_b.UnicodeDecodeError = _b.UnicodeEncodeError = UnicodeError


class Warning(Exception):
    pass


_b.Warning = _b.UserWarning = _b.DeprecationWarning = _b.RuntimeWarning = Warning


def format(value, spec=""):
    return ("{:" + spec + "}").format(value)


def vars(o):
    return o.__dict__


_b.format = format
_b.vars = vars
