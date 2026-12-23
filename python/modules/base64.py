# Copyright (c) 2026 haruka_apps. MIT License.
from binascii import a2b_base64, b2a_base64


def b64decode(s, altchars=None, validate=False):
    return a2b_base64(s)


def b64encode(s, altchars=None):
    return b2a_base64(s)[:-1]
