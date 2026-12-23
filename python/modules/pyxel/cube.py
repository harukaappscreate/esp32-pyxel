# pyxel.cube (Pyxel's 3D API) for MicroPython (M5Stack Tab5, ESP32-S3).
#
# Same classes and methods as desktop Pyxel's pyxel.cube. The renderer and
# the Vec3/Quat/Mat4 math are Pyxel's Rust core (C modules `_pyxelcube`, `_pyxelvec`);
# this file keeps the Node tree, cameras and the Python objects.
#
# GLB models: Mesh.from_glb reads the file with the Rust core; Node.from_mesh
# builds the part nodes here, and motions are sampled by the Rust core.
#
# Collisions, physics and searches are the engine's too (`_pyxelphys`).
#
# Node.outline: nodes with the same colour are one shape; at most 3 colours.
import gc as _gc
import math as _math
from array import array as _array

import _pyxelcube as _c
import _pyxelmore as _more
import _pyxelphys as _phys
import _pyxeltree as _tree
import _pyxelvec as _vec
from _pyxelphys import Contact, RaycastHit
from _pyxelvec import Mat4, Quat, Vec3


def _f16():
    return _array("f", [0.0] * 16)


def _low_memory(size):
    # Before something large: is there memory that only waits to be collected?
    if size > 100000 and _more.psram_free() < size + 2000000:
        _gc.collect()


def _list(x):
    return x if isinstance(x, (list, tuple)) else list(x)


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
            _low_memory(len(positions) * 40)
            _h = _c.prim_new(int(mode), int(cull), _list(positions), _list(indices), _list(normals), _list(uvs))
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
        self._ch = None
        self._mats = None  # per part: (col_img, colkey), or None for the mesh's own
        self._motions = ()

    @property
    def motions(self):
        return list(self._motions)

    @staticmethod
    def from_glb(filename, colkey=None, fps=30.0):
        import pyxel

        _low_memory(500000)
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
        return _vec.poses(self._ib, self._mb, min(n, len(self._ib)))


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


# The nodes below some of the nodes, until the next change of the tree: [node,
# _changes, all, those of the game's classes, the ways to those with a collider]
_seen = []


def _below(node):
    for s in _seen:
        if s[0] is node:
            break
    else:
        s = [node, -1, None, None, None]
        _seen.insert(0, s)
        if len(_seen) > 4:
            _seen.pop()
    if s[1] != _changes:
        # New lists: somebody may be going through the old ones.
        s[1] = _changes
        s[2] = _tree.walk(node)
        s[3] = _tree.own(s[2], Node)
        s[4] = _phys.ways(node) if _physics else None
    return s


def _changed():
    global _changes
    _changes += 1


def _finite(x):
    return x == x and x not in (_INF, -_INF)


_INF = float("inf")


class Collider:
    def __init__(self, size=None, radius=0.0, mesh=None, trigger=False, rolls=False, mass=1.0, restitution=0.0,
                 friction=0.5, velocity=None, angular_velocity=None, gravity=9.8, gravity_direction=None,
                 linear_damp=0.1, angular_damp=0.1):
        if not (_finite(mass) and mass >= 0):
            raise ValueError("mass must be finite and greater than or equal to 0")
        self.size = Vec3.ZERO if size is None else size
        self.radius = radius
        self.mesh = mesh
        self.trigger = trigger
        self.rolls = rolls
        self.mass = mass
        self.restitution = restitution
        self.friction = friction
        self.velocity = Vec3.ZERO if velocity is None else velocity
        self.angular_velocity = Vec3.ZERO if angular_velocity is None else angular_velocity
        self.gravity = gravity
        self.gravity_direction = Vec3.DOWN if gravity_direction is None else gravity_direction
        self.linear_damp = linear_damp
        self.angular_damp = angular_damp


def _mesh_handle(m):
    # The engine's mesh; one made in Python gets one for its collisions.
    if m._h >= 0:
        return m._h
    if m._ch is None:
        m._validate()
        m._ch = _phys.mesh([-1 if p is None else p._h for p in m.primitives], m.parents, m.transforms)
        m._ch_own = _more.owner(3, m._ch, 1024)
    return m._ch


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
    x, y, z = m[0, c], m[1, c], m[2, c]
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
_physics = False  # is there any collider?
_played = False  # did any node play a motion?


class Node:
    # From Node.from_mesh: the mesh instance, part index, attached primitive
    # (primitive, col_img, colkey) and motion player [motion, frame, loop, speed].
    _mi = None
    _pi = -1
    _dp = None
    _player = None
    # The engine's numbers of this node as a body and as the top of a scene.
    _ph = None
    _pt = None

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
        global _physics
        if v is not None:
            _physics = True
            if self._ph is None:
                self._ph = _phys.new()
                self._ph_own = _more.owner(10, self._ph, 512)
        if (v is None) is not (self._collider is None):
            _changed()
        self._collider = v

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
        return _axis(self.transform, 2, Vec3.FORWARD, -1.0)

    @property
    def right(self):
        return _axis(self.transform, 0, Vec3.RIGHT, 1.0)

    @property
    def up(self):
        return _axis(self.transform, 1, Vec3.UP, 1.0)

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
        return self._world()

    def _world(self):
        chain = []
        n = self
        while n is not None:
            chain.append(n.transform)
            n = n._parent
        m = chain.pop()
        while chain:
            t = chain.pop()
            if t is not Mat4.IDENTITY:
                m = m * t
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
        global _played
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
        _played = True

    def stop_motion(self):
        self._player = None

    # Advance motion players: pre-order, skipping inactive subtrees.
    def _play_motions(self):
        p = self._parent
        if p is not None and not p._eff("active"):
            return
        for n in _tree.players(_below(self)[2]):
            if not n._eff("active"):
                continue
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
        for n in _below(self)[3]:
            if n._in_subtree(self) and n._eff("active"):
                n.on_update()
        if _played:
            self._play_motions()
        if _physics:
            self._top()
            _phys.step(self, _mesh_handle, _on_collide, _below(self)[4])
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
            _tree.draw(self, Node, _IDENTITY, _below(self)[2])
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
        return self._w() * mat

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
        _c.cmd(16, self._w(), col, None, None if font is None else font._idx, str(s), pos)

    # The frequent ones without running Python (modtree.c)
    pset = _tree.cmd(0, False, 1, pset)
    line = _tree.cmd(1, False, 2, line)
    tri = _tree.cmd(2, False, 3, tri)
    trib = _tree.cmd(3, False, 3, trib)
    rect = _tree.cmd(4, True, 2, rect)
    rectb = _tree.cmd(5, True, 2, rectb)
    elli = _tree.cmd(6, True, 2, elli)
    ellib = _tree.cmd(7, True, 2, ellib)
    circ = _tree.cmd(8, False, 2, circ)
    circb = _tree.cmd(9, False, 2, circb)
    box = _tree.cmd(10, True, 1, box)
    boxb = _tree.cmd(11, True, 1, boxb)
    sphere = _tree.cmd(12, False, 2, sphere)
    sphereb = _tree.cmd(13, False, 2, sphereb)

    # -- spatial queries (physics) --
    def _top(self):
        if self._pt is None:
            self._pt = _phys.new()
            self._pt_own = _more.owner(10, self._pt, 512)

    def _find(self, what, triggers, tags, a, b, c=None):
        self._top()
        if tags is not None:
            tags = {tags} if isinstance(tags, str) else set(tags)
        return _phys.find(self, _mesh_handle, what, triggers, tags, a, b, c, _below(self)[4])

    def raycast(self, origin, direction, max_distance=None, *, hit_triggers=False, tags=None):
        found = self._find(0, hit_triggers, tags, origin, direction, max_distance)
        return found[0] if found else None

    def raycast_all(self, origin, direction, max_distance=None, *, hit_triggers=False, tags=None):
        return self._find(1, hit_triggers, tags, origin, direction, max_distance)

    def overlap_sphere(self, center, radius, *, hit_triggers=False, tags=None):
        return self._find(2, hit_triggers, tags, center, radius)

    def overlap_box(self, mat, size, *, hit_triggers=False, tags=None):
        return self._find(3, hit_triggers, tags, mat, size)


_on_collide = Node.on_collide
