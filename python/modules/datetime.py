# A little of datetime. The board has no clock that runs without power: the
# time starts at a fixed moment when the board starts.
# Copyright (c) 2026 haruka_apps. MIT License.
import time as _time

_DAYS = (0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334)
_START = 1798718400  # 2026-12-31 12:00 UTC


def _ordinal(y, m, d):
    leap = m > 2 and (y % 4 == 0 and (y % 100 != 0 or y % 400 == 0))
    p = y - 1
    return p * 365 + p // 4 - p // 100 + p // 400 + _DAYS[m - 1] + leap + d


class timedelta:
    def __init__(self, days=0, seconds=0, microseconds=0, milliseconds=0, minutes=0, hours=0, weeks=0):
        us = int(microseconds + milliseconds * 1000)
        s = days * 86400 + weeks * 604800 + hours * 3600 + minutes * 60 + seconds
        whole = int(s)
        us += int((s - whole) * 1000000)
        self._s, self._us = whole + us // 1000000, us % 1000000
        self.days, self.seconds, self.microseconds = self._s // 86400, self._s % 86400, self._us

    def total_seconds(self):
        return self._s + self._us / 1000000

    def __add__(self, o):
        if isinstance(o, datetime):
            return o + self
        return timedelta(seconds=self._s + o._s, microseconds=self._us + o._us)

    def __sub__(self, o):
        return timedelta(seconds=self._s - o._s, microseconds=self._us - o._us)

    def __neg__(self):
        return timedelta(seconds=-self._s, microseconds=-self._us)

    def __mul__(self, k):
        return timedelta(seconds=self._s * k, microseconds=self._us * k)

    __rmul__ = __mul__

    def __truediv__(self, o):
        return self.total_seconds() / (o.total_seconds() if isinstance(o, timedelta) else o)

    def __eq__(self, o):
        return (self._s, self._us) == (o._s, o._us)

    def __lt__(self, o):
        return (self._s, self._us) < (o._s, o._us)

    def __repr__(self):
        return "timedelta(seconds=%d, microseconds=%d)" % (self._s, self._us)


class timezone:
    def __init__(self, offset, name=None):
        self._offset = offset

    def utcoffset(self, dt):
        return self._offset


timezone.utc = timezone(timedelta(0))


class datetime:
    def __init__(self, year, month=1, day=1, hour=0, minute=0, second=0, microsecond=0, tzinfo=None):
        self.year, self.month, self.day = year, month, day
        self.hour, self.minute, self.second, self.microsecond, self.tzinfo = hour, minute, second, microsecond, tzinfo

    @staticmethod
    def now(tz=None):
        ms = _time.ticks_ms()
        d = datetime.fromtimestamp(_START + ms // 1000, tz)
        d.microsecond = ms % 1000 * 1000
        return d

    @staticmethod
    def utcnow():
        return datetime.now()

    @staticmethod
    def fromtimestamp(t, tz=None):
        s = int(t)
        us = int((t - s) * 1000000)
        if tz:
            s += tz._offset._s
        days, s = s // 86400 + 719163, s % 86400
        y = days * 400 // 146097 + 1
        while _ordinal(y, 1, 1) > days:
            y -= 1
        m = 12
        while _ordinal(y, m, 1) > days:
            m -= 1
        return datetime(y, m, days - _ordinal(y, m, 1) + 1, s // 3600, s // 60 % 60, s % 60, us, tz)

    def _seconds(self):
        s = _ordinal(self.year, self.month, self.day) * 86400 + self.hour * 3600 + self.minute * 60 + self.second
        return s - (self.tzinfo._offset._s if self.tzinfo else 0)

    def timestamp(self):
        return self._seconds() - 719163 * 86400

    def toordinal(self):
        return _ordinal(self.year, self.month, self.day)

    def weekday(self):
        return (self.toordinal() + 6) % 7

    def timetuple(self):
        yday = self.toordinal() - _ordinal(self.year, 1, 1) + 1
        return _Tuple((self.year, self.month, self.day, self.hour, self.minute, self.second, self.weekday(), yday, -1))

    utctimetuple = timetuple

    def date(self):
        return datetime(self.year, self.month, self.day)

    def astimezone(self, tz=None):
        return datetime.fromtimestamp(self.timestamp(), tz or timezone.utc)

    def replace(self, **k):
        d = dict(year=self.year, month=self.month, day=self.day, hour=self.hour, minute=self.minute,
                 second=self.second, microsecond=self.microsecond, tzinfo=self.tzinfo)
        d.update(k)
        return datetime(**d)

    def __add__(self, o):
        us = self.microsecond + o._us
        d = datetime.fromtimestamp(self.timestamp() + o._s + us // 1000000, self.tzinfo)
        d.microsecond = us % 1000000
        return d

    __radd__ = __add__

    def __sub__(self, o):
        if isinstance(o, timedelta):
            return self + -o
        return timedelta(seconds=self._seconds() - o._seconds(), microseconds=self.microsecond - o.microsecond)

    def __eq__(self, o):
        return (self._seconds(), self.microsecond) == (o._seconds(), o.microsecond)

    def __lt__(self, o):
        return (self._seconds(), self.microsecond) < (o._seconds(), o.microsecond)

    def strftime(self, f):
        t = self.timetuple()
        for k, v in (("%Y", "%04d" % t[0]), ("%m", "%02d" % t[1]), ("%d", "%02d" % t[2]), ("%H", "%02d" % t[3]),
                     ("%M", "%02d" % t[4]), ("%S", "%02d" % t[5]), ("%y", "%02d" % (t[0] % 100)), ("%j", "%03d" % t[7])):
            f = f.replace(k, v)
        return f

    def isoformat(self, sep="T"):
        return self.strftime("%Y-%m-%d" + sep + "%H:%M:%S")

    __str__ = __repr__ = isoformat


class _Tuple(tuple):
    @property
    def tm_yday(self):
        return self[7]

    @property
    def tm_hour(self):
        return self[3]

    @property
    def tm_wday(self):
        return self[6]


date = datetime
UTC = timezone.utc
