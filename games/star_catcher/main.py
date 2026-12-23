# STAR CATCHER - a small Pyxel game (runs on desktop Pyxel and on Tab5).
# Move: LEFT/RIGHT (or drag on the screen). Catch stars, dodge rocks.
import pyxel

W, H = 160, 120


class App:
    def __init__(self):
        pyxel.init(W, H, title="Star Catcher", fps=30)
        pyxel.load("assets.pyxres")
        self.best = 0
        self.reset()
        pyxel.playm(0, loop=True)
        pyxel.run(self.update, self.draw)

    def reset(self):
        self.x = W / 2 - 8
        self.items = []
        self.score = 0
        self.lives = 3
        self.over = False
        self.t = 0
        self.hit = 0

    def update(self):
        if self.over:
            if pyxel.btnp(pyxel.KEY_Z) or pyxel.btnp(pyxel.KEY_SPACE) or pyxel.btnp(pyxel.MOUSE_BUTTON_LEFT):
                self.reset()
            return
        self.t += 1
        if pyxel.btn(pyxel.KEY_LEFT) or pyxel.btn(pyxel.GAMEPAD1_BUTTON_DPAD_LEFT):
            self.x -= 3
        if pyxel.btn(pyxel.KEY_RIGHT) or pyxel.btn(pyxel.GAMEPAD1_BUTTON_DPAD_RIGHT):
            self.x += 3
        if pyxel.btn(pyxel.MOUSE_BUTTON_LEFT):
            self.x += (pyxel.mouse_x - 8 - self.x) * 0.3
        self.x = max(0, min(W - 16, self.x))

        level = 1 + self.score // 10
        if self.t % max(8, 24 - level * 2) == 0:
            rock = pyxel.rndi(0, 9) < 2 + level // 2
            self.items.append([pyxel.rndf(0, W - 8), -8, pyxel.rndf(0.8, 1.2) + level * 0.15, rock])
        for it in self.items:
            it[1] += it[2]
        keep = []
        for it in self.items:
            if it[1] > 96 and it[1] < 104 and abs(it[0] - self.x - 4) < 10:
                if it[3]:
                    self.lives -= 1
                    self.hit = 10
                    pyxel.play(3, 1)
                    if self.lives <= 0:
                        self.over = True
                        self.best = max(self.best, self.score)
                else:
                    self.score += 1
                    pyxel.play(3, 0)
            elif it[1] < H:
                keep.append(it)
        self.items = keep
        if self.hit:
            self.hit -= 1

    def draw(self):
        pyxel.bltm(0, 0, 0, 0, 0, W, H)
        for it in self.items:
            pyxel.blt(it[0], it[1], 0, 24 if it[3] else 16, 0, 8, 8, 0)
        if not (self.hit and self.hit % 2):
            pyxel.blt(self.x, 98, 0, 0, 0, 16, 8, 0)
        pyxel.text(4, 4, "SCORE %d" % self.score, 7)
        pyxel.text(W - 44, 4, "BEST %d" % self.best, 10)
        for i in range(self.lives):
            pyxel.blt(4 + i * 9, 12, 0, 32, 0, 8, 8, 0)
        if self.over:
            pyxel.rect(30, 44, 100, 30, 0)
            pyxel.rectb(30, 44, 100, 30, 7)
            pyxel.text(62, 50, "GAME OVER", 8)
            pyxel.text(42, 62, "tap / A to try again", 7)


App()
