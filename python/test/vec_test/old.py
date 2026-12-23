# pyxel.cube (Pyxel's 3D API) for MicroPython (M5Stack Tab5, ESP32-S3).
#
# Same classes and methods as desktop Pyxel's pyxel.cube. The renderer and
# the Vec3/Quat/Mat4 math are Pyxel's Rust core (C module `_pyxelcube`);
# this file keeps the Node tree, cameras and the Python objects.
#
# GLB models: Mesh.from_glb reads the file with the Rust core; Node.from_mesh
# builds the part nodes here, and motions are sampled by the Rust core.
#
# Not available (raise NotImplementedError): Collider physics and
# on_collide, raycast and overlap queries, text(font=...). Node.outline is
# accepted and ignored.
import math as _math
from array import array as _array

import _pyxelcube as _c
import _pyxelmore as _more
import _pyxeltree as _tree

_o = _array("f", [0.0] * 16)  # scratch output for math results


def _f16():
    return _array("f", [0.0] * 16)


def _nyi(what):
    raise NotImplementedError(what + " is not available on this board")


# ---- Vec3 -------------------------------------------------------------------

class Vec3:
    def __init__(self, x=0.0, y=0.0, z=0.0):
        self.x = float(x)
        self.y = float(y)
        self.z = float(z)

    def __repr__(self):
        return "Vec3(%g, %g, %g)" % (self.x, self.y, self.z)

    def __eq__(self, o):
        return isinstance(o, Vec3) and self.x == o.x and self.y == o.y and self.z == o.z

    def __hash__(self):
        return hash((self.x, self.y, self.z))

    def __getitem__(self, i):
        return (self.x, self.y, self.z)[i]

    def __iter__(self):
        yield self.x
        yield self.y
        yield self.z

    def __len__(self):
        return 3

    def __add__(self, o):
        return Vec3(self.x + o.x, self.y + o.y, self.z + o.z)

    def __sub__(self, o):
        return Vec3(self.x - o.x, self.y - o.y, self.z - o.z)

    def __mul__(self, s):
        return Vec3(self.x * s, self.y * s, self.z * s)

    def __rmul__(self, s):
        return Vec3(self.x * s, self.y * s, self.z * s)

    def __truediv__(self, s):
        return Vec3(self.x / s, self.y / s, self.z / s)

    def __neg__(self):
        return Vec3(-self.x, -self.y, -self.z)

    def dot(self, o):
        return self.x * o.x + self.y * o.y + self.z * o.z

    def cross(self, o):
        return Vec3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)

    def length(self):
        return _math.sqrt(self.x * self.x + self.y * self.y + self.z * self.z)

    def length_squared(self):
        return self.x * self.x + self.y * self.y + self.z * self.z

    def distance_to(self, o):
        return _m1(42, self, o)

    def distance_squared_to(self, o):
        dx, dy, dz = self.x - o.x, self.y - o.y, self.z - o.z
        return dx * dx + dy * dy + dz * dz

    def angle_to(self, o):
        return _m1(33, self, o)

    def normalize(self):
        return _v(32, self)

    def clamp_length(self, max_length):
        return _v(34, self, None, max_length)

    def min(self, o):
        return Vec3(min(self.x, o.x), min(self.y, o.y), min(self.z, o.z))

    def max(self, o):
        return Vec3(max(self.x, o.x), max(self.y, o.y), max(self.z, o.z))

    def lerp(self, o, t):
        return Vec3(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t, self.z + (o.z - self.z) * t)

    def slerp(self, o, t):
        return _v(36, self, o, t)

    def reflect(self, normal):
        return _v(37, self, normal)

    def project(self, o):
        return _v(38, self, o)

    def to_local(self, mat):
        return _v(39, self, mat)

    def to_world(self, mat):
        return _v(2, mat, self)

    def to_local_dir(self, mat):
        return _v(40, self, mat)

    def to_world_dir(self, mat):
        return _v(3, mat, self)


def _v(op, a, b=None, s=0.0):
    _c.math(op, _o, a, b, s)
    return Vec3(_o[0], _o[1], _o[2])


def _m1(op, a, b=None, s=0.0):
    _c.math(op, _o, a, b, s)
    return _o[0]


Vec3.ZERO = Vec3(0, 0, 0)
Vec3.ONE = Vec3(1, 1, 1)
Vec3.RIGHT = Vec3(1, 0, 0)
Vec3.LEFT = Vec3(-1, 0, 0)
Vec3.UP = Vec3(0, 1, 0)
Vec3.DOWN = Vec3(0, -1, 0)
Vec3.FORWARD = Vec3(0, 0, -1)
Vec3.BACK = Vec3(0, 0, 1)


# ---- Quat -------------------------------------------------------------------

class Quat:
    def __init__(self, x=0.0, y=0.0, z=0.0, w=1.0):
        self.x = float(x)
        self.y = float(y)
        self.z = float(z)
        self.w = float(w)

    def __repr__(self):
        return "Quat(%g, %g, %g, %g)" % (self.x, self.y, self.z, self.w)

    def __eq__(self, o):
        return isinstance(o, Quat) and self.x == o.x and self.y == o.y and self.z == o.z and self.w == o.w

    def __hash__(self):
        return hash((self.x, self.y, self.z, self.w))

    def __getitem__(self, i):
        return (self.x, self.y, self.z, self.w)[i]

    def __iter__(self):
        yield self.x
        yield self.y
        yield self.z
        yield self.w

    def __len__(self):
        return 4

    def __mul__(self, o):
        if isinstance(o, Quat):
            return _q(50, self, o)
        return _v(51, self, o)

    def __neg__(self):
        return Quat(-self.x, -self.y, -self.z, -self.w)

    @staticmethod
    def from_axis_angle(axis, deg):
        return _q(52, axis, None, deg)

    @staticmethod
    def from_euler(euler):
        return _q(53, euler)

    @staticmethod
    def from_two_vectors(from_vec, to_vec):
        return _q(54, from_vec, to_vec)

    @staticmethod
    def from_matrix(mat):
        return _q(55, mat)

    @staticmethod
    def from_direction(forward, up=None):
        return _q(56, forward, Vec3.UP if up is None else up)

    def conjugate(self):
        return Quat(-self.x, -self.y, -self.z, self.w)

    def inverse(self):
        return _q(58, self)

    def normalize(self):
        return _q(59, self)

    def length(self):
        return _m1(60, self)

    def length_squared(self):
        return self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w

    def dot(self, o):
        return _m1(61, self, o)

    def angle_to(self, o):
        return _m1(62, self, o)

    def to_matrix(self):
        return _mat(63, self)

    def to_euler(self):
        return _v(64, self)

    def to_axis_angle(self):
        _c.math(65, _o, self)
        return Vec3(_o[0], _o[1], _o[2]), _o[3]

    def slerp(self, o, t):
        return _q(66, self, o, t)


def _q(op, a, b=None, s=0.0):
    _c.math(op, _o, a, b, s)
    return Quat(_o[0], _o[1], _o[2], _o[3])


Quat.IDENTITY = Quat()


# ---- Mat4 (row-major: m[row, col]) -----------------------------------------

class Mat4:
    def __init__(self, _m=None):
        if _m is None:
            _m = _array("f", (1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1))
        self._m = _m

    def __repr__(self):
        m = self._m
        return "Mat4(%s)" % ", ".join("[%s]" % ", ".join("%g" % m[r * 4 + c] for c in range(4)) for r in range(4))

    def __eq__(self, o):
        return isinstance(o, Mat4) and list(self._m) == list(o._m)

    def __hash__(self):
        return hash(tuple(self._m))

    def __getitem__(self, key):
        r, c = key
        if not (0 <= r < 4 and 0 <= c < 4):
            raise IndexError("Mat4 index out of range")
        return self._m[r * 4 + c]

    def __mul__(self, o):
        if isinstance(o, Mat4):
            return _mat(1, self, o)
        return _v(2, self, o)

    @property
    def pos(self):
        m = self._m
        return Vec3(m[3], m[7], m[11])

    @property
    def rot(self):
        return _q(12, self)

    @property
    def scale(self):
        return _v(13, self)

    @staticmethod
    def from_translation(pos):
        return _mat(24, pos)

    @staticmethod
    def from_euler(euler):
        return _mat(4, euler)

    @staticmethod
    def from_quat(rot):
        return _mat(6, rot)

    @staticmethod
    def from_scale(scale):
        return _mat(25, scale)

    @staticmethod
    def from_axis_angle(axis, deg):
        return _mat(5, axis, None, deg)

    @staticmethod
    def compose(pos, rot, scale):
        return _mat(7, (pos, rot, scale))

    @staticmethod
    def look_at(eye, target, up=None):
        return _mat(8, (eye, target, Vec3.UP if up is None else up))

    def translate(self, v):
        return _mat(14, self, v)

    def rotate(self, axis, deg):
        return _mat(15, self, axis, deg)

    def rotate_x(self, deg):
        return _mat(16, self, None, deg)

    def rotate_y(self, deg):
        return _mat(17, self, None, deg)

    def rotate_z(self, deg):
        return _mat(18, self, None, deg)

    def scale_by(self, v):
        return _mat(19, self, v)

    def inverse(self):
        return _mat(9, self)

    def transpose(self):
        return _mat(10, self)

    def determinant(self):
        return _m1(11, self)

    def to_local(self, mat):
        return _mat(20, self, mat)

    def to_world(self, mat):
        return _mat(21, self, mat)

    def to_local_dir(self, mat):
        return _mat(22, self, mat)

    def to_world_dir(self, mat):
        return _mat(23, self, mat)


def _mat(op, a, b=None, s=0.0):
    out = _f16()
    _c.math(op, out, a, b, s)
    return Mat4(out)


Mat4.IDENTITY = Mat4()


# ---- Camera / Shading -------------------------------------------------------

class Camera:
    def __init__(self):
        self.transform = Mat4.IDENTITY
        self.fov = 60.0
        self.near = 0.1
        self.far = 1000.0
        self.ortho_size = None
        self.clear_color = None


def _colors_list(colors):
    return [int(c) for c in colors]


class Shading:
    LEVEL_COUNT = 8

    def __init__(self, colors):
        self._h = _c.shading_new(_colors_list(colors))
        self._own = _more.owner(1, self._h, 8192)

    @property
    def direction(self):
        x, y, z = _c.shading_dir(self._h)
        return Vec3(x, y, z)

    @direction.setter
    def direction(self, v):
        _c.shading_dir(self._h, v)

    def __getitem__(self, key):
        col, level = key
        return _c.shading_entry(self._h, col, level)

    def __setitem__(self, key, value):
        col, level = key
        _c.shading_entry(self._h, col, level, value)

    def build(self, colors):
        _c.shading_build(self._h, _colors_list(colors))


# ---- Primitive --------------------------------------------------------------

class _PrimArray:
    """A live view of one Primitive array (like desktop Pyxel's list proxy)."""

    def __init__(self, prim, which):
        self._p = prim
        self._w = which

    def _get(self):
        return _c.prim_array(self._p._h, self._w)

    def __len__(self):
        return len(self._get())

    def __getitem__(self, i):
        return self._get()[i]

    def __setitem__(self, i, v):
        data = self._get()
        data[i] = v
        _c.prim_set_array(self._p._h, self._w, data)

    def __iter__(self):
        return iter(self._get())

    def __repr__(self):
        return repr(self._get())

    def __eq__(self, o):
        return self._get() == list(o)

    def append(self, v):
        data = self._get()
        data.append(v)
        _c.prim_set_array(self._p._h, self._w, data)

    def extend(self, vals):
        data = self._get()
        data.extend(vals)
        _c.prim_set_array(self._p._h, self._w, data)

    def clear(self):
        _c.prim_set_array(self._p._h, self._w, [])


class Primitive:
    MODE_POINTS = 0
    MODE_LINES = 1
    MODE_TRIANGLES = 2
    CULL_NONE = 0
    CULL_BACK = 1
    CULL_FRONT = 2

    def __init__(self, mode, positions, indices, normals=(), uvs=(), cull=1, _h=None):
        if _h is None:
            _h = _c.prim_new(int(mode), int(cull), list(positions), [int(i) for i in indices],
                             list(normals), list(uvs))
        self._h = _h
        self._own = _more.owner(2, _h, 8 * len(positions) + 4 * len(indices))

    @property
    def mode(self):
        return _c.prim_attr(self._h, 0)

    @mode.setter
    def mode(self, v):
        _c.prim_attr(self._h, 0, int(v))

    @property
    def cull(self):
        return _c.prim_attr(self._h, 1)

    @cull.setter
    def cull(self, v):
        _c.prim_attr(self._h, 1, int(v))

    @property
    def positions(self):
        return _PrimArray(self, 0)

    @positions.setter
    def positions(self, v):
        _c.prim_set_array(self._h, 0, list(v))

    @property
    def normals(self):
        return _PrimArray(self, 1)

    @normals.setter
    def normals(self, v):
        _c.prim_set_array(self._h, 1, list(v))

    @property
    def uvs(self):
        return _PrimArray(self, 2)

    @uvs.setter
    def uvs(self, v):
        _c.prim_set_array(self._h, 2, list(v))

    @property
    def indices(self):
        return _PrimArray(self, 3)

    @indices.setter
    def indices(self, v):
        _c.prim_set_array(self._h, 3, list(v))

    @staticmethod
    def plane(width=1.0, height=1.0):
        return Primitive(0, (), (), _h=_c.prim_factory(0, width, height, 0.0))

    @staticmethod
    def box(size=None):
        s = Vec3.ONE if size is None else size
        return Primitive(0, (), (), _h=_c.prim_factory(1, s.x, s.y, s.z))

    @staticmethod
    def sphere(radius=0.5):
        return Primitive(0, (), (), _h=_c.prim_factory(2, radius, 0.0, 0.0))

    @staticmethod
    def capsule(height=1.0, radius=0.5):
        return Primitive(0, (), (), _h=_c.prim_factory(3, height, radius, 0.0))

    def compute_normals(self):
        _c.prim_normals(self._h)


# ---- Mesh (GLB) and Motion ----------------------------------------------------

def _image(h):
    import pyxel

    img = pyxel.Image(0, _idx=h)
    img.width, img.height = _c.image_size(h)
    return img


class Mesh:
    def __init__(self, primitives=(), transforms=(), parents=(), names=None, col_img=7, colkey=None):
        self.primitives = list(primitives)
        self.transforms = list(transforms)
        self.parents = list(parents)
        self.names = [""] * len(self.primitives) if names is None else list(names)
        self.col_img = col_img
        self.colkey = colkey
        self._h = -1  # Rust mesh (GLB) for motions
        self._mats = None  # per part: (col_img, colkey), or None for the mesh's own
        self._motions = ()

    @property
    def motions(self):
        return list(self._motions)

    @staticmethod
    def from_glb(filename, colkey=None, fps=30.0):
        import pyxel

        h = _c.mesh_load("/mp" + pyxel._checked(filename), colkey, float(fps))
        n = _c.mesh_count(h, 0)
        imgs = {}

        def col_img(col, img):
            if img is None:
                return col
            if img not in imgs:
                imgs[img] = _image(img)
            return imgs[img]

        m = Mesh()
        m._h = h
        m._own = _more.owner(3, h, 16384)
        m._mats = []
        for i in range(n):
            out = _f16()
            ph, parent = _c.mesh_part(h, i, out)
            m.primitives.append(None if ph is None else Primitive(0, (), (), _h=ph))
            m.transforms.append(Mat4(out))
            m.parents.append(parent)
            m.names.append(_c.mesh_str(h, 0, i))
            mat = _c.mesh_material(h, i)
            m._mats.append(None if mat is None else (col_img(mat[0], mat[1]), mat[2]))
        col, img, m.colkey = _c.mesh_material(h, -1)
        m.col_img = col_img(col, img)
        m._motions = tuple(Motion(_src=m, _i=k) for k in range(_c.mesh_count(h, 1)))
        # Sample buffers: at most one transform per part.
        m._ib = _array("i", [0] * max(1, n))
        m._mb = _array("f", [0.0] * (16 * max(1, n)))
        return m

    def descendants(self, i):
        n = len(self.parents)
        if i < 0 or i >= n:
            return []
        sub = [False] * n
        sub[i] = True
        out = []
        for j in range(i + 1, n):
            p = self.parents[j]
            if p >= 0 and sub[p]:
                sub[j] = True
                out.append(j)
        return out

    def _validate(self):
        n = len(self.primitives)
        nm = len(self._mats) if self._mats is not None else 0
        if len(self.transforms) != n or len(self.parents) != n or (self.names and len(self.names) != n) or (nm and nm != n):
            raise ValueError(
                "Mesh parallel arrays length mismatch: primitives=%d, transforms=%d, parents=%d, names=%d, material_indices=%d"
                % (n, len(self.transforms), len(self.parents), len(self.names), nm)
            )
        for i, p in enumerate(self.parents):
            if p < -1:
                raise ValueError("Mesh.parents[%d] = %d < -1" % (i, p))
            if p >= i:
                raise ValueError("Mesh.parents[%d] = %d violates topological order (must be < %d)" % (i, p, i))

    # (index, Mat4) pairs of motion k at frame; k < 0: the rest pose of animated parts.
    def _sample(self, k, frame, loop):
        n = _c.motion_sample(self._h, k, frame, loop, self._ib, self._mb)
        mb = self._mb
        return [(self._ib[j], Mat4(mb[j * 16 : j * 16 + 16])) for j in range(min(n, len(self._ib)))]


class Motion:
    def __init__(self, _src=None, _i=0):
        if _src is None:
            raise TypeError("Motion is created by Mesh.from_glb")
        self._mesh = _src
        self._i = _i
        self._name = _c.mesh_str(_src._h, 1, _i)
        self._length = _c.motion_value(_src._h, _i, 0, 0.0, True)

    def __repr__(self):
        return "Motion(%r)" % self._name

    @property
    def name(self):
        return self._name

    @property
    def length(self):
        return self._length

    def _resolve(self, frame, loop):
        return _c.motion_value(self._mesh._h, self._i, 1, frame, loop)


class _MeshInstance:
    def __init__(self, mesh):
        self.mesh = mesh
        self.parts = {}  # Node -> (_changes, nodes by part)
        self.rest = dict(mesh._sample(-1, 0.0, True)) if mesh._h >= 0 else {}


def _changed():
    global _changes
    _changes += 1


def _finite(x):
    return x == x and x not in (_INF, -_INF)


_INF = float("inf")


class Collider:
    def __init__(self, *a, **k):
        _nyi("pyxel.cube.Collider (physics)")


def _finished(p):
    length = p[0]._length
    return not p[2] and (length <= 0.0 or (p[3] >= 0.0 and p[1] >= length) or (p[3] < 0.0 and p[1] <= 0.0))


# ---- Node -------------------------------------------------------------------

def _col_img(col_img):
    if col_img is None:
        return 7, None
    if isinstance(col_img, int):
        return col_img, None
    return 7, col_img  # a pyxel.Image (has _idx)


def _axis(m, c, fallback, sign):
    x, y, z = m[c], m[4 + c], m[8 + c]
    n = x * x + y * y + z * z
    if n < 1e-24:
        return fallback
    k = sign / _math.sqrt(n)
    return Vec3(x * k, y * k, z * k)


_IDENTITY = Mat4.IDENTITY

# Changes of any tree, and nodes that were destroyed but not yet taken away:
# as long as these stay the same, work done for the last picture is still good.
_changes = 0
_dying = 0


class Node:
    # From Node.from_mesh: the mesh instance, part index, attached primitive
    # (primitive, col_img, colkey) and motion player [motion, frame, loop, speed].
    _mi = None
    _pi = -1
    _dp = None
    _player = None

    def __init__(self):
        self.name = ""
        self.transform = Mat4.IDENTITY
        self.active = True
        self.visible = True
        self._opacity = 1.0
        self.outline = None
        self.camera = None
        self.shading = None
        self._collider = None
        self.tags = set()
        self._parent = None
        self._children = []
        self._destroyed = False
        self._notified = False
        self._processed = False
        self._wm = None
        self._wt = None

    def __repr__(self):
        return "Node(%r)" % self.name

    # -- attributes --
    @property
    def opacity(self):
        return self._opacity

    @opacity.setter
    def opacity(self, v):
        self._opacity = min(1.0, max(0.0, float(v)))

    @property
    def collider(self):
        return self._collider

    @collider.setter
    def collider(self, v):
        if v is not None:
            _nyi("Node.collider (physics)")
        self._collider = None

    @property
    def parent(self):
        return self._parent

    @property
    def children(self):
        return tuple(self._children)

    @property
    def destroyed(self):
        return self._destroyed

    @property
    def forward(self):
        return _axis(self.transform._m, 2, Vec3.FORWARD, -1.0)

    @property
    def right(self):
        return _axis(self.transform._m, 0, Vec3.RIGHT, 1.0)

    @property
    def up(self):
        return _axis(self.transform._m, 1, Vec3.UP, 1.0)

    @property
    def effective_camera(self):
        n = self
        while n is not None:
            if n.camera is not None:
                return n.camera
            n = n._parent
        return None

    @property
    def effective_shading(self):
        n = self
        while n is not None:
            if n.shading is not None:
                return n.shading
            n = n._parent
        return None

    @property
    def world_transform(self):
        return Mat4(self._world())

    def _world(self):
        chain = []
        n = self
        while n is not None:
            chain.append(n.transform)
            n = n._parent
        m = chain.pop()._m
        while chain:
            t = chain.pop()
            if t is not Mat4.IDENTITY:
                out = _f16()
                _c.math(1, out, m, t)
                m = out
        return m

    @staticmethod
    def from_mesh(mesh):
        mesh._validate()
        inst = _MeshInstance(mesh)
        mats = mesh._mats
        nodes = []
        for i in range(len(mesh.primitives)):
            n = Node()
            n.name = mesh.names[i] if mesh.names else ""
            n.transform = mesh.transforms[i]
            n._mi = inst
            n._pi = i
            prim = mesh.primitives[i]
            if prim is not None:
                mat = mats[i] if mats is not None and i < len(mats) else None
                if mat is None:
                    mat = (mesh.col_img, mesh.colkey)
                n._dp = (prim, mat[0], mat[1])
            nodes.append(n)
        root = Node()
        root._mi = inst
        roots = []
        for i, p in enumerate(mesh.parents):
            if p == -1:
                roots.append(nodes[i])
            else:
                nodes[p].add_child(nodes[i])
        for n in roots:
            root.add_child(n)
        return root

    # -- hierarchy --
    def find_by_name(self, name):
        return [n for n in _tree.walk(self) if n.name == name]

    def find_by_tags(self, tags):
        tags = set(tags)
        return [n for n in _tree.walk(self) if n.tags & tags]

    def add_child(self, node):
        if self._destroyed or node._destroyed:
            raise ValueError("add_child requires nodes that are not destroyed")
        p = self
        while p is not None:
            if p is node:
                raise ValueError("add_child would create a cycle")
            p = p._parent
        if node._parent is not None:
            node._parent._children.remove(node)
        node._parent = self
        self._children.append(node)
        _changed()

    def remove_child(self, node):
        if node._parent is not self:
            raise ValueError("remove_child requires a direct child")
        self._children.remove(node)
        node._parent = None
        _changed()

    def destroy(self):
        global _dying
        if not self._destroyed and not self._processed:
            _dying += 1
        self._destroyed = True
        for c in self._children:
            c.destroy()

    def _in_subtree(self, root):
        n = self
        while n is not None:
            if n is root:
                return True
            n = n._parent
        return False

    def _eff(self, attr):
        n = self
        while n is not None:
            if not getattr(n, attr):
                return False
            n = n._parent
        return True

    # -- motion (GLB) --
    def _motion_inst(self, motion):
        inst = self._mi
        if inst is None:
            raise ValueError("Node motion methods require a tree created by Node.from_mesh")
        if not isinstance(motion, Motion) or motion._mesh is not inst.mesh:
            raise ValueError("motion must come from the same Mesh as the Node.from_mesh tree")
        return inst

    def _parts(self, inst):
        kept = inst.parts.get(id(self))
        if kept is not None and kept[0] == _changes:
            return kept[1]
        by = {}
        for n in _tree.walk(self):
            if n._mi is inst and n._pi >= 0:
                if n._pi in by:
                    by[n._pi].append(n)
                else:
                    by[n._pi] = [n]
        inst.parts = {id(self): (_changes, by)}
        return by

    def _apply_motion(self, inst, motion, frame, loop):
        pairs = inst.mesh._sample(motion._i, frame, loop)
        if pairs:
            by = self._parts(inst)
            for i, m in pairs:
                for n in by.get(i, ()):
                    n.transform = m

    def apply_motion(self, motion, frame, loop=True):
        inst = self._motion_inst(motion)
        self._apply_motion(inst, motion, float(frame), bool(loop))

    def play_motion(self, motion, loop=True, speed=1.0, start_frame=0.0):
        speed = float(speed)
        start_frame = float(start_frame)
        if not _finite(speed):
            raise ValueError("speed must be finite")
        if not _finite(start_frame):
            raise ValueError("start_frame must be finite")
        inst = self._motion_inst(motion)
        loop = bool(loop)
        if loop:
            start_frame = motion._resolve(start_frame, True)
        if inst.rest:
            by = self._parts(inst)
            for i, m in inst.rest.items():
                for n in by.get(i, ()):
                    n.transform = m
        self._apply_motion(inst, motion, start_frame, loop)
        p = [motion, start_frame, loop, speed]
        self._player = None if _finished(p) else p

    def stop_motion(self):
        self._player = None

    # Advance motion players: pre-order, skipping inactive subtrees.
    def _play_motions(self):
        p = self._parent
        if p is not None and not p._eff("active"):
            return
        for n in _tree.players(self):
            pl = n._player
            if n._mi is not None:
                motion = pl[0]
                pl[1] = motion._resolve(pl[1] + pl[3], pl[2])
                n._apply_motion(n._mi, motion, pl[1], pl[2])
                if _finished(pl):
                    n._player = None

    # -- hooks --
    def on_update(self):
        pass

    def on_draw(self):
        pass

    def on_collide(self, other, contact):
        pass

    def on_destroy(self):
        pass

    # -- update / draw --
    def update(self):
        global _dying
        # A plain Node (a part of a model) has nothing to do.
        for n in _tree.own(self, Node):
            if n._in_subtree(self) and n._eff("active"):
                n.on_update()
        self._play_motions()
        if not _dying:
            return
        dead = []
        self._collect_dead(dead)
        for n in dead:
            if not n._notified:
                n._notified = True
                n.on_destroy()
        for n in dead:
            if n._parent is not None:
                n._parent._children.remove(n)
                n._parent = None
                _changed()
            n._processed = True
            _dying -= 1

    def _collect_dead(self, out):
        for c in self._children:
            c._collect_dead(out)
        if self._destroyed and not self._processed:
            out.append(self)

    def draw(self, x, y, w, h, target=None):
        cam = self.effective_camera
        if cam is None:
            raise ValueError("draw requires a camera on this node or an ancestor")
        if not _c.begin(cam.transform, cam.fov, cam.near, cam.far, cam.ortho_size, cam.clear_color,
                        int(x), int(y), int(w), int(h), target):
            raise ValueError("draw cannot be called from inside on_draw")
        try:
            _tree.draw(self, Node, _IDENTITY)
        finally:
            _c.end()

    # The world matrix for a draw call (recomputed if on_draw moved the node).
    def _w(self):
        if self._wm is None or self._wt is not self.transform:
            return self._world()
        return self._wm

    def _wc(self, mat):
        if mat is Mat4.IDENTITY:
            return self._w()
        out = _f16()
        _c.math(1, out, self._w(), mat)
        return out

    # -- draw state (reset before each on_draw) --
    def dither(self, alpha):
        _c.state(0, alpha)

    def depth_test(self, on):
        _c.state(1, 1 if on else 0)

    def depth_write(self, on):
        _c.state(2, 1 if on else 0)

    def depth_offset(self, offset):
        _c.state(3, offset)

    def decal(self, distance=None):
        _c.state(4, distance)

    def shaded(self, on):
        _c.state(5, 1 if on else 0)

    # -- draw commands --
    def pset(self, pos, col):
        _c.cmd(0, self._w(), col, None, None, None, pos)

    def line(self, p1, p2, col):
        _c.cmd(1, self._w(), col, None, None, None, p1, p2)

    def tri(self, p1, p2, p3, col):
        _c.cmd(2, self._w(), col, None, None, None, p1, p2, p3)

    def trib(self, p1, p2, p3, col):
        _c.cmd(3, self._w(), col, None, None, None, p1, p2, p3)

    def rect(self, mat, w, h, col):
        _c.cmd(4, self._wc(mat), col, None, None, None, w, h)

    def rectb(self, mat, w, h, col):
        _c.cmd(5, self._wc(mat), col, None, None, None, w, h)

    def elli(self, mat, w, h, col):
        _c.cmd(6, self._wc(mat), col, None, None, None, w, h)

    def ellib(self, mat, w, h, col):
        _c.cmd(7, self._wc(mat), col, None, None, None, w, h)

    def circ(self, pos, r, col):
        _c.cmd(8, self._w(), col, None, None, None, pos, r)

    def circb(self, pos, r, col):
        _c.cmd(9, self._w(), col, None, None, None, pos, r)

    def box(self, mat, size, col_img=7, colkey=None):
        col, img = _col_img(col_img)
        _c.cmd(10, self._wc(mat), col, img, colkey, None, size)

    def boxb(self, mat, size, col):
        _c.cmd(11, self._wc(mat), col, None, None, None, size)

    def sphere(self, pos, r, col_img=7, colkey=None):
        col, img = _col_img(col_img)
        _c.cmd(12, self._w(), col, img, colkey, None, pos, r)

    def sphereb(self, pos, r, col):
        _c.cmd(13, self._w(), col, None, None, None, pos, r)

    def plane(self, mat, img, uvs, w, h, colkey=None):
        _c.cmd(14, self._wc(mat), 0, img, colkey, None, uvs, w, h)

    def sprite(self, pos, img, uvs, w, h, colkey=None, rotate=0.0):
        _c.cmd(15, self._w(), 0, img, colkey, None, pos, uvs, w, h, rotate)

    def prim(self, mat, primitive, col_img=7, colkey=None):
        col, img = _col_img(col_img)
        _c.prim(self._wc(mat), primitive._h, col, img, colkey)

    def text(self, pos, s, col, font=None):
        if font is not None:
            _nyi("text(font=...)")
        _c.cmd(16, self._w(), col, None, None, str(s), pos)

    # -- spatial queries (physics) --
    def raycast(self, *a, **k):
        _nyi("Node.raycast")

    def raycast_all(self, *a, **k):
        _nyi("Node.raycast_all")

    def overlap_sphere(self, *a, **k):
        _nyi("Node.overlap_sphere")

    def overlap_box(self, *a, **k):
        _nyi("Node.overlap_box")
