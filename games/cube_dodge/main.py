# CUBE DODGE - a small 3D Pyxel game with pyxel.cube
# (runs on desktop Pyxel and on the Tab5 MicroPython launcher).
# Move: LEFT/RIGHT (or touch the left/right half of the screen).
# Dodge the red cubes, grab the yellow gems. Z / tap: restart.
import pyxel
from pyxel.cube import Camera, Mat4, Node, Shading, Vec3

W, H = 160, 120
LANE_X = 34.0  # half width of the road
FAR_Z = -260.0
NEAR_Z = 40.0


class Floor(Node):
    def __init__(self):
        super().__init__()
        self.scroll = 0.0

    def on_draw(self):
        self.shaded(False)
        for x in (-LANE_X - 6, LANE_X + 6):
            self.line(Vec3(x, 0, FAR_Z), Vec3(x, 0, NEAR_Z), 13)
        z = FAR_Z + self.scroll % 20.0
        while z < NEAR_Z:
            self.line(Vec3(-LANE_X - 6, 0, z), Vec3(LANE_X + 6, 0, z), 1)
            z += 20.0


class Player(Node):
    def __init__(self):
        super().__init__()
        self.x = 0.0
        self.roll = 0.0
        self.flash = 0

    def place(self):
        self.transform = Mat4.from_translation(Vec3(self.x, 5, 0)) * Mat4.from_euler(Vec3(0, 0, self.roll))

    def on_draw(self):
        if self.flash and self.flash % 4 < 2:
            self.opacity = 0.3
        else:
            self.opacity = 1.0
        self.box(Mat4.IDENTITY, Vec3(12, 4, 14), 12)
        self.box(Mat4.from_translation(Vec3(0, 3, 2)), Vec3(5, 3, 6), 6)


class Rock(Node):
    def __init__(self, x, z, size, speed):
        super().__init__()
        self.x, self.z, self.size, self.speed = x, z, size, speed
        self.spin = pyxel.rndf(0, 360)

    def on_update(self):
        self.z += self.speed
        self.spin += 4
        self.transform = Mat4.from_translation(Vec3(self.x, self.size / 2, self.z)) * Mat4.from_euler(
            Vec3(self.spin, self.spin * 0.7, 0))
        if self.z > NEAR_Z:
            self.destroy()

    def on_draw(self):
        self.box(Mat4.IDENTITY, Vec3(self.size, self.size, self.size), 8)


class Gem(Rock):
    def on_draw(self):
        self.sphere(Vec3.ZERO, 4, 10)
        self.circb(Vec3.ZERO, 6 + pyxel.frame_count % 6, 10)


class Burst(Node):
    def __init__(self, pos, col):
        super().__init__()
        self.age = 0
        self.col = col
        self.transform = Mat4.from_translation(pos)
        self.dirs = [Vec3(pyxel.rndf(-1, 1), pyxel.rndf(0.2, 1.5), pyxel.rndf(-1, 1)) for _ in range(10)]

    def on_update(self):
        self.age += 1
        if self.age > 18:
            self.destroy()

    def on_draw(self):
        self.shaded(False)
        self.dither(1.0 - self.age / 20)
        for d in self.dirs:
            self.circ(d * (self.age * 2.0), 2, self.col)


class Game(Node):
    def __init__(self):
        super().__init__()
        self.shading = Shading(pyxel.colors)
        self.camera = Camera()
        self.camera.clear_color = 0
        self.camera.fov = 55
        self.camera.transform = Mat4.look_at(Vec3(0, 34, 70), Vec3(0, 4, -40))
        self.floor = Floor()
        self.add_child(self.floor)
        self.best = 0
        self.reset()

    def reset(self):
        for c in self.children:
            if c is not self.floor:
                c.destroy()
        self.player = Player()
        self.add_child(self.player)
        self.score = 0
        self.lives = 3
        self.over = False
        self.t = 0

    def move_input(self):
        left = pyxel.btn(pyxel.KEY_LEFT) or pyxel.btn(pyxel.GAMEPAD1_BUTTON_DPAD_LEFT)
        right = pyxel.btn(pyxel.KEY_RIGHT) or pyxel.btn(pyxel.GAMEPAD1_BUTTON_DPAD_RIGHT)
        if pyxel.btn(pyxel.MOUSE_BUTTON_LEFT):
            left = left or pyxel.mouse_x < W / 2
            right = right or pyxel.mouse_x >= W / 2
        return right - left

    def on_update(self):
        if self.over:
            if pyxel.btnp(pyxel.KEY_Z) or pyxel.btnp(pyxel.KEY_SPACE) or pyxel.btnp(pyxel.MOUSE_BUTTON_LEFT):
                self.reset()
            return
        self.t += 1
        p = self.player
        d = self.move_input()
        p.x = max(-LANE_X, min(LANE_X, p.x + d * 2.6))
        p.roll += (-d * 20 - p.roll) * 0.3
        p.place()
        p.flash = max(0, p.flash - 1)
        self.floor.scroll += 3.0 + self.score * 0.05

        level = 1 + self.score // 10
        if self.t % max(8, 26 - level * 2) == 0:
            speed = 2.5 + level * 0.4 + pyxel.rndf(0, 1)
            if pyxel.rndi(0, 3) == 0:
                self.add_child(Gem(pyxel.rndf(-LANE_X, LANE_X), FAR_Z, 8, speed))
            else:
                self.add_child(Rock(pyxel.rndf(-LANE_X, LANE_X), FAR_Z, pyxel.rndf(8, 14), speed))

        for c in self.children:
            if isinstance(c, Rock) and not c.destroyed and abs(c.z) < 9 and abs(c.x - p.x) < 6 + c.size / 2:
                c.destroy()
                pos = Vec3(c.x, 5, c.z)
                if isinstance(c, Gem):
                    self.score += 1
                    self.best = max(self.best, self.score)
                    self.add_child(Burst(pos, 10))
                    pyxel.play(0, 0)
                elif p.flash == 0:
                    self.lives -= 1
                    p.flash = 30
                    self.add_child(Burst(pos, 8))
                    pyxel.play(0, 1)
                    if self.lives <= 0:
                        self.over = True
                        p.visible = False


class App:
    def __init__(self):
        pyxel.init(W, H, title="Cube Dodge", fps=30)
        pyxel.sounds[0].set("c3e3g3c4", "p", "6", "n", 4)
        pyxel.sounds[1].set("f2c2", "n", "7", "f", 8)
        self.game = Game()
        pyxel.run(self.update, self.draw)

    def update(self):
        self.game.update()

    def draw(self):
        g = self.game
        g.draw(0, 0, W, H)
        pyxel.text(4, 4, "GEMS %d" % g.score, 10)
        pyxel.text(W - 44, 4, "BEST %d" % g.best, 7)
        for i in range(g.lives):
            pyxel.rect(4 + i * 7, 12, 5, 5, 8)
        if g.over:
            pyxel.rect(W // 2 - 42, H // 2 - 12, 84, 24, 0)
            pyxel.text(W // 2 - 18, H // 2 - 7, "GAME OVER", 8)
            pyxel.text(W // 2 - 38, H // 2 + 3, "Z / TAP: RESTART", 7)


App()
