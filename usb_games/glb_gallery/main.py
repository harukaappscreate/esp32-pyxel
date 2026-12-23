# GLB GALLERY - GLB models and their motions with pyxel.cube
# (runs on desktop Pyxel and on the Tab5 MicroPython launcher).
# The models are hakobench examples (MIT, haruka_apps).
# LEFT/RIGHT (or tap the left/right edge): model.  UP/DOWN (or tap the
# top/bottom middle): motion.  Z / tap the center: shading on/off.
import pyxel
from pyxel.cube import Camera, Mat4, Mesh, Node, Shading, Vec3

W, H = 160, 120
# file, title, scale, look-at height
MODELS = [
    ("clockwork_owl.glb", "CLOCKWORK OWL", 16.0, 11.0),
    ("kuroneko.glb", "KURONEKO", 22.0, 9.0),
    ("teapot_airship.glb", "TEAPOT AIRSHIP", 12.0, 10.0),
    ("xmas_tree_lantern.glb", "XMAS LANTERN", 16.0, 9.0),
]


class Ground(Node):
    def on_draw(self):
        self.shaded(False)
        rot = Mat4.from_euler(Vec3(-90, 0, 0))
        self.elli(rot, 64, 64, 5)
        self.elli(Mat4.from_translation(Vec3(0, 0.2, 0)) * rot, 58, 58, 1)


class App:
    def __init__(self):
        pyxel.init(W, H, title="GLB Gallery", fps=30)
        pyxel.cls(0)
        pyxel.text(52, 56, "LOADING...", 7)
        pyxel.flip()
        self.meshes = [Mesh.from_glb("models/" + m[0]) for m in MODELS]

        self.scene = Node()
        self.scene.camera = Camera()
        self.scene.camera.clear_color = 1
        self.shading = Shading(pyxel.colors)
        self.shading.direction = Vec3(-0.5, -1.0, -0.6)
        self.scene.shading = self.shading
        self.scene.add_child(Ground())
        self.actor = None
        self.yaw = 30.0
        self.index = 0
        self.show(0)
        pyxel.run(self.update, self.draw)

    def show(self, index):
        self.index = index % len(MODELS)
        if self.actor is not None:
            self.scene.remove_child(self.actor)
        mesh = self.meshes[self.index]
        s = MODELS[self.index][2]
        self.actor = Node.from_mesh(mesh)
        self.actor.transform = Mat4.from_scale(Vec3(s, s, s))
        self.scene.add_child(self.actor)
        self.motion = 0
        self.play()

    def play(self):
        motions = self.meshes[self.index].motions
        if motions:
            self.motion %= len(motions)
            self.actor.play_motion(motions[self.motion])

    def update(self):
        if pyxel.btnp(pyxel.KEY_Q):
            pyxel.quit()
        step = 0
        mstep = 0
        if pyxel.btnp(pyxel.KEY_RIGHT):
            step = 1
        if pyxel.btnp(pyxel.KEY_LEFT):
            step = -1
        if pyxel.btnp(pyxel.KEY_DOWN):
            mstep = 1
        if pyxel.btnp(pyxel.KEY_UP):
            mstep = -1
        toggle = pyxel.btnp(pyxel.KEY_Z)
        if pyxel.btnp(pyxel.MOUSE_BUTTON_LEFT):
            x, y = pyxel.mouse_x, pyxel.mouse_y
            if x < W // 4:
                step = -1
            elif x >= W * 3 // 4:
                step = 1
            elif y < H // 3:
                mstep = -1
            elif y >= H * 2 // 3:
                mstep = 1
            else:
                toggle = True
        if step:
            self.show(self.index + step)
        if mstep:
            self.motion += mstep
            self.play()
        if toggle:
            self.scene.shading = None if self.scene.shading else self.shading

        self.yaw += 0.8
        ty = MODELS[self.index][3]
        rot = Mat4.from_euler(Vec3(0, self.yaw, 0))
        eye = rot * Vec3(0, 26 + ty, 62)
        self.scene.camera.transform = Mat4.look_at(eye, Vec3(0, ty, 0))
        self.scene.update()

    def draw(self):
        self.scene.draw(0, 0, W, H)
        title = MODELS[self.index][1]
        pyxel.text(4, 4, title, 7)
        motions = self.meshes[self.index].motions
        if motions:
            pyxel.text(4, 12, "MOTION: " + motions[self.motion].name.upper(), 10)
        pyxel.text(4, H - 8, "<  MODEL  >", 13)
        pyxel.text(W - 60, H - 8, "Z: SHADING", 13)


App()
