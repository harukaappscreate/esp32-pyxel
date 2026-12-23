# しくみと、変えた所

ESP32-S3（240 MHz の CPU が 2 つ、内蔵の速い記憶 SRAM 512 KB、外付けの記憶 PSRAM 8 MB、フラッシュ 16 MB）で、Pyxel の本物のエンジンを動かすためにしたことの記録です。

## 全体

```
 Python のゲーム（MicroPython）        games/cube_dash（C）
        │ import pyxel / pyxel.cube          │
        ▼                                    ▼
 python/（_pyxel、_pyxelcube …） ──▶ rust/（C から呼ぶ窓口）
                                         ▼
                              engine/pyxel-core（Pyxel の Rust エンジン）
                                         │ pyxel_port_…（画面・音・時計・入力）
                                         ▼
 firmware/：コア 0 ＝ Pyxel とゲーム、コア 1 ＝ 液晶・音・USB
```

- ESP-IDF も OS も使いません。Pyxel の部品（ESP-IDF 用の Rust 標準ライブラリで組み立てたもの）が OS に求める約 60 個の関数（記憶、鍵、時計など）は、`firmware/src/sys.c`・`memory.rs`・`main.rs` が用意します。
- 液晶へは、コア 1 が 1 行ずつ色を直しながら送ります。ゲームの画面は 320×240 に合わせて拡大します（なめらか・くっきり・等倍）。
- USB は、シリアル（操作と記録）とマイク（音）の 2 つの顔を持ちます。ゲームを入れるときは、起動し直して USB ドライブになります。

## 記憶の置き場所

- プログラムは、起動のときにフラッシュから PSRAM へ写して、そこから動かします（`fetch.rs`、約 0.3 秒）。フラッシュは 1 秒に約 10 MB、PSRAM は約 80 MB 読めるためです（計算）。めったに使わない部品（`tools/cold.txt`）はフラッシュに残し、そのぶんゲームの記憶を増やします。`tools/warm.txt` は、その中でもよく使う所の例外です。
- よく使う関数（`tools/hot.txt`、`python/hot.txt`、`firmware/build.rs` の一覧。合わせて約 87 KB）は SRAM に置きます。USB の部品は SRAM に置きません（置いた版では、USB がパソコンに現れませんでした。理由は分かっていません）。
- 画面と奥行きの表は、入るなら SRAM に置きます（320×180 のゲームまで両方、320×240 は画面だけ）。奥行きは 1 点 4 バイトを 2 バイトにしました（細かさは、距離の 0.03〜0.15 % ほど）。
- PSRAM の上では、数を安全に数える命令（S32C1I）が使えません。`tools/trap-atomics.py` が、Pyxel の中のその命令を「存在しない命令」に置き換え、CPU がつまずいたときに `main.rs` の `__exception` が代わりに計算します。
- GLB の読み込みは約 40 KB のスタックを使うので、そのときだけ PSRAM のスタックに切り替えます（`python/port.c`）。

## エンジン（`engine/`）に加えた変更

小さな基板のための変更は、`platform_esp`・`small_depth`・`small_memory` という切り替えの中に置いています。

| ファイル | 中身 |
|---|---|
| `cube/fast.rs`・`cube/tri.c` | 3D の三角形の塗り方（小数の計算が 32 ビットの CPU 向け）。40 万個の三角形で元の塗り方と比べ、塗る場所の違いは 4 億 8 千万の画素のうち 1〜2 画素、色の違いは約 0.01 % |
| `cube/depth.rs` | 奥行きの表を半分の大きさに |
| `cube/contour.rs` | 縁取り。1 点に 16 バイト以上使うかわりに、色の番号の空いた桁に印を付ける（1 画面に 3 色まで） |
| `cube/solve.c`・`cube/scene.rs` | 物理の計算を、山ごとに早く収束させる（共役勾配を使う方法）。箱の山の場面を本家の 3.0.8 と並べて動かし、箱のずれの大きさが同じになるまで直した |
| `voice.rs`・`channel.rs` | 音の時計を整数で数える。効果音のあと、曲の続きへ戻る所の近道 |
| `system.rs` | コマ数が少ないときも、ゲームの中の時間が遅れないようにする |
| `resource.rs`・`resource_data.rs` | `.pyxres` を、全部広げずに少しずつ読む |
| `pcm_decoder.rs`・`sound.rs` | 音のファイルを、4 分の 1 の大きさ（ADPCM）で持つ |
| `font.rs`・`tilemap.rs`・`tmx_parser.rs`・`glb_parser.rs` | 小さく持つ、使い終わった記憶を早く返す |
| `pyxel.rs` ほか | 録画のためのためこみ（直近 10 秒の画面）を止める |

本家に付いている試験 754 個のうち、750 個が通ります。通らない 4 個は、わざと省いた所によるものです（位置が 20 億も離れた作り物のフォント 2 個、極端な数字の物理 2 個）。

## Python（`python/`）

- MicroPython を、OS なしの部品 1 個にまとめて、ファームウェアにつなぎます。
- `modtree.c`（3D の部品をたどる）、`modphys.c`（当たり判定と物理）、`modvec.c`（`Vec3`・`Quat`・`Mat4`）、`modmore.c`（タイルマップ・音・小さな `numpy` など）は、Python で書くと遅い所を C にしたものです。
- `micropython.patch`：空いている記憶の探し方、記憶の片付け、辞書の空き、`re` のスタック、`[*a, *b]` の書き方、足りない文字列の機能など。
- `modules/`：足した標準ライブラリ（`re`・`pathlib`・`collections`・`enum`・`itertools` など）と、小さな `numpy`、一覧の画面（`launcher.py`）。

## 確かめ方

- 実機（FREENOVE の ESP32-S3 WROOM、N16R8 ＋ ILI9341）で、公式サンプル 26 本とアプリ 7 本、自作のゲームを動かしました。
- QEMU でまねた ESP32-S3 で、同じものを自動で順番に動かし、エラーが出ないこと、続けて遊んでも記憶が細切れにならないことを見ています。QEMU には USB が無いので、USB と本当の速さは実機でしか分かりません。

## 確かめていないこと

- ほかの基板・ほかの液晶。
- Windows・Linux のパソコンでの操作ページ、USB ドライブ、音。
- PSRAM を今の 2 倍の速さ（80 MHz）で使うこと。
