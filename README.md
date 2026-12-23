# esp32-pyxel

> **注記（日本語）**：これは非公式の改造版 Pyxel です。本家の Pyxel とは別物で、Pyxel の作者・プロジェクト、Espressif とは関係がなく、公式に認められたものでもありません。無保証です。本家の Pyxel は https://github.com/kitao/pyxel （Takashi Kitao 氏、MIT ライセンス）です。本家への問い合わせ・不具合報告に、この改造版のことを持ち込まないでください。
>
> **Note (English)**: This is an unofficial, modified version of Pyxel, without any warranty. It is a separate project and is not affiliated with or endorsed by the Pyxel project, its author, or Espressif. The official Pyxel is https://github.com/kitao/pyxel (by Takashi Kitao, MIT License). Please do not report issues with this modified version to the official Pyxel project.

レトロゲームエンジン [Pyxel](https://github.com/kitao/pyxel) を、ESP32-S3 の基板と小さな液晶で動かすファームウェアです。

Pyxel の本物の Rust エンジン（pyxel-core 3.0.6）と MicroPython を、OS なしで動かします。基板はパソコンから USB メモリのように見えるので、Python で書いた Pyxel のゲームを、フォルダごと入れて遊べます。

![ゲームの一覧と、入っているゲーム](docs/images/screens.png)

![Pyxel の公式サンプル](docs/images/samples.png)

（画面の絵は、パソコンの中でまねた基板〔QEMU〕で撮ったものです）

## できること

- Pyxel の 2D・3D（`pyxel.cube`）・音・`.pyxres`・タイルマップ・フォント・GLB モデル・当たり判定と物理。
- Pyxel 3.0.8 の公式サンプル 26 本と、付属のアプリ（`.pyxapp`）7 本が、手を加えずに動きます。重いものもあります（下の「速さ」）。
- ゲームは、USB ドライブになった基板へ、フォルダごと入れます。書き込み直しは要りません。
- 操作は、ブラウザーのページのパッド、ゲームパッド、キーボード、マウス。
- 音は、USB のマイクとしてパソコンに届きます（基板にスピーカーは要りません）。

## 必要なもの

- 基板：ESP32-S3 の **N16R8**（フラッシュ 16 MB、PSRAM 8 MB）。確かめたのは、FREENOVE の ESP32-S3 WROOM（ESP32-S3-WROOM-1 N16R8）です。
- 液晶：2.4 インチ TFT SPI 240×320 V1.3（**ILI9341**）
- ジャンパー線 8 本、USB ケーブル
- パソコンと、Google Chrome か Microsoft Edge（書き込みと操作に使います）

ほかの基板や液晶では確かめていません。PSRAM が 8 MB（オクタル）でない基板では動きません。パソコンは Mac の Chrome で確かめました。

## 配線

基板の端子の名前は、基板に書いてある文字です。

| 液晶の端子 | 基板の端子 | 役目 |
|---|---|---|
| VCC | **5V** | 電源 |
| GND | GND | 電源の 0 V |
| CS | **3**（GPIO3） | 液晶を選ぶ |
| RESET | **1**（GPIO1） | 液晶を初期化する |
| DC | **2**（GPIO2） | 命令と絵のデータを区別する |
| SDI（MOSI） | **42**（GPIO42） | 命令と絵のデータ |
| SCK | **41**（GPIO41） | データを送るタイミング |
| LED | **3V3** | 画面の明かり（いつも点灯） |

液晶のほかの端子（SDO（MISO）、`T_` で始まるタッチ用、`SD_` で始まる SD カード用）は、つなぎません。

- 線をつなぐ・外すときは、**USB ケーブルを抜いてから**にしてください。
- **「3」と「3V3」を取り違えないでください。** 名前が似ていて、基板の同じ側にあります。
- 5V につなぐのは、液晶の VCC だけです。基板の番号の端子（GPIO）は 3.3V 用で、5V をつなぐと壊れることがあります。
- 別の液晶を使うときは、VCC に 5V をつないでよいか、その液晶の説明書で確かめてください。3.3V 専用のものもあります。
- USB ケーブルは、「USB-OTG」（基板によっては「USB」）と書かれた方に挿します。「USB-UART」（または「COM」「UART」）の方ではありません。

## 書き込む

> **注意（無保証・自己責任）**：はじめて書き込むと、基板のフラッシュは先頭（ブートローダーとパーティション表を含む）から書き換わり、前に入っていたプログラムは消えます。残したいものがあるときは、先に控えを取ってください。途中で止まっても、もう一度書き込みモードにして、書き込み直せます。

| ファイル | 書く場所 | 使うとき |
|---|---|---|
| `dist/esp32_pyxel_full.bin` | `0x0` | **はじめて**。ブートローダー・パーティション表・本体をまとめたもの |
| `dist/esp32_pyxel_app.bin` | `0x10000` | 2 回目から（新しい版にするとき）。本体だけ |
| `dist/esp32_pyxel_app_safe.bin` | `0x10000` | 予備。上の版で画面が出ないとき。少し遅くなります |

はじめに、このリポジトリのファイルを全部取っておきます（GitHub のページの緑の「Code」→「Download ZIP」。取ったら開きます）。

1. 基板を書き込みモードにします。BOOT を押したまま RST を押して離し、最後に BOOT を離します。
2. Chrome で https://espressif.github.io/esptool-js/ （Espressif の書き込みページ）を開きます。
3. Connect を押し、「USB JTAG/serial debug unit」を選びます。
4. Flash Address を上の表の値にして、ファイルを選びます。ほかの欄はそのまま。「Erase」と付くボタンは押しません。
5. Program を押し、`Hash of data verified.` が出るまで待ちます。
6. ページを閉じて、RST を押します。液晶に、ゲームの一覧が出ます。

入れたゲームは別の場所にあるので、書き込んでも残ります。

実機で確かめたのは、本体だけを `0x10000` に書く方法です。`esp32_pyxel_full.bin` を `0x0` に書く方法は、まねた基板（QEMU）でだけ確かめました。

[esptool](https://github.com/espressif/esptool) を使うなら、次のとおりです。

```sh
esptool --chip esp32s3 --port /dev/cu.usbmodemXXXX write-flash 0x0 dist/esp32_pyxel_full.bin
```

## 遊ぶ

1. Chrome で `web/pad.html` を開きます（ダウンロードしたファイルのまま開けます。ほかの場所とは通信しません）。
2. 「基板とつなぐ」を押し、「Pyxel ESP32-S3」を選びます。
3. 一覧では、上下で選んで A で始めます。

| | ページのパッド・ゲームパッド | キーボード |
|---|---|---|
| 動く | 十字 | 矢印 |
| A・B・X・Y | A・B・X・Y | Z（スペース）・X・C・V |
| 一覧に戻る | BACK の長押し、ページの「ゲームの一覧に戻る」 | Esc |

- キーボードは、押したキーがそのままゲームに届きます（同時に 6 個まで）。マウスは、ページの枠の中で動かします。
- ページの「画面の切り替え」で、拡大のしかた（なめらか・くっきり・等倍）を、「色の調子」で液晶の色を 3 通りから選べます。
- 音：基板は「Pyxel Audio」というマイクに見えます。Mac なら、QuickTime Player の「新規オーディオ収録」でマイクに選び、画面のつまみで音量を上げると聞こえます。
- 液晶の左下の小さな四角 3 つは、左から「パソコンにつながった」「操作ページがつながった」「音を渡している」。緑なら、そうなっています。

はじめから入っているのは、CUBE DASH（3D、C で書いたもの）、CUBE DODGE（3D、Python）、STAR CATCHER（2D、Python）です。

## ゲームを入れる

1. 一覧のいちばん下の「PUT IN GAMES (USB DRIVE)」を選んで A。基板が起動し直して、液晶に「USB ドライブ」と出ます。
2. パソコンに USB メモリ（名前は `PYXEL`、約 13 MB）が現れます。
3. ゲームを**フォルダごと**入れます。`main.py` と、使う `.pyxres`・`.png`・`.glb` などを、そのまま入れてください。
4. 液晶が「保存しました」になったら、パソコンで「取り出す」をします。基板が一覧に戻り、入れたゲームが出ます。操作ページは、もう一度つなぎます。

- `main.py` が無くても、`.py` が 1 つだけなら、それが始まります。`.py` 1 つだけのゲームは、フォルダに入れなくてもかまいません。
- `.pyxapp` は、そのまま入れられます。
- `.py` や `.pyxapp` が何本も入ったフォルダは、一覧で `>` と出て、A で中が開きます。
- ゲームが書き出したファイルは記憶の中だけに置き、終わると消えます。ドライブの中身は書き換えません。
- 「ドライブの中身を読めません」と出たときは、前に別のものが入っていた基板です。BOOT ボタンを 3 秒押すと、空のドライブにします（入っていたものは消えます）。

GLB モデルを見るサンプル [usb_games/glb_gallery](usb_games/glb_gallery) も、フォルダごと入れて試せます。

### 公式サンプルを遊ぶ

本家の Pyxel を入れたパソコンで `pyxel copy_examples` を実行すると、`pyxel_examples` というフォルダができます（全部で約 7 MB）。それをフォルダごと入れて、一覧の「PYXEL EXAMPLES」を開きます。3D は中の「CUBE」、アプリは「APPS」です。

## 速さ

実機で測った、1 秒あたりの枚数です（ゲームの決まりは、ほとんどが 1 秒 30 枚）。

| ゲーム | 1 秒あたり |
|---|---|
| CUBE DASH（3D） | 30 枚 |
| 公式サンプルの 2D とアプリの多く | 26〜31 枚 |
| 公式サンプル 12（ノイズの模様）・99（`flip` のアニメーション） | 13〜14 枚 |
| 公式サンプル 15（タイルマップのファイル） | 18〜19 枚 |
| c01・c02（3D の基本） | 27〜29 枚 |
| c03（自作の形）・c04（動物のモデル） | 14〜19 枚 |
| c05（3D の当たり判定） | 約 5 枚 |
| c06（3D の物理、箱の山） | 約 2 枚。動きはスローモーション |
| 自作の、部品の多い 3D ゲーム 3 本 | 約 6〜17 枚 |

枚数が少ないときも、ゲームの中の時間はなるべく遅れないようにしています（c06 のように、計算そのものが重いと遅れます）。大きな音楽ファイルや GLB モデルは、始まるまで 10 秒以上かかることがあります。

## できないこと

- **`numpy` は、ごく一部の機能だけ**です（小さな代わりのもので、遅い）。大きな配列を計算するゲームには向きません。Pillow など、ほかのライブラリは使えません。
- `pyxel.save`・`screenshot`・`screencast`（書き出し）、`resize` はありません。
- 縁取り（`Node.outline`）は、1 画面に 3 色まで。
- 記憶に入る大きさのゲームだけです。Python が使えるのは 5 MB ほどで、1.9 MB の GLB モデルを使うゲームは、記憶が足りずに始まりませんでした。
- 言葉は MicroPython なので、Python の標準ライブラリのうち、使えるのはよく使うものだけです（`math`、`random`、`json`、`re`、`pathlib`、`collections`、`itertools`、`enum` など）。
- 時計はありません。`datetime` は、起動した時刻をいつも同じ日時とします。
- 間違いで止まったとき、記憶が足りないときは、一覧に戻って理由が出ます。

## 組み立てる

Linux で確かめた手順です（はじめは 10 分ほど、MicroPython などの取得に通信が要ります）。

1. [espup](https://github.com/esp-rs/espup) で、ESP32 用の Rust（`esp`）を入れます。確かめた版は rustc 1.99.0-nightly（1.99.0.0）、GCC 15.3.0 です。
2. [espflash](https://github.com/esp-rs/espflash)（確かめた版は 4.7.0）を入れます。ほかに git・make・gcc・Python 3 が要ります。
3. この版の Rust の標準ライブラリは、ESP32 向けに 1 か所だけ組み立てられません。`build.sh` が、直し方（`tools/rust_std_esp.patch`）を出して止まるので、出たとおりに実行します。
4. `./build.sh` を実行すると、`dist/` に 3 つのファイルができます。

配線の番号を変えたいときは、`firmware/src/main.rs` の `GPIO` の番号を直します。

## 構成

```
engine/        Pyxel の Rust エンジン（pyxel-core 3.0.6）に、手を加えたもの
rust/          エンジンを C と Python から呼ぶ窓口
vendor/        少し直した image・fontdue（Rust の部品）
python/        MicroPython の土台、Pyxel の窓口、一覧の画面、足した標準ライブラリ
firmware/      ESP32-S3 の本体（Rust、esp-hal）：液晶、USB、音、記憶
crates/        USB ドライブと FAT16 の部品
games/         はじめから入っているゲーム
usb_games/     USB ドライブに入れて試すサンプル
web/           操作のページ
tools/         組み立てに使う道具
dist/          書き込むファイル
docs/          しくみの説明、画像
licenses/      使っているもののライセンス文
```

もとになったのは、M5Stack Tab5 用の [pyxel-tab5](https://github.com/harukaappscreate/pyxel-tab5) です。どう動かしているか、何を変えたかは [docs/how_it_works.md](docs/how_it_works.md) に書きました。

プログラムと文書は AI（Claude）に作ってもらい、実機での確認は haruka_apps が行いました。

## ライセンス

MIT ライセンスです（[LICENSE](LICENSE)）。Pyxel は Copyright (c) Takashi Kitao、この移植と追加した部分は Copyright (c) haruka_apps。使っているほかのもののライセンスは [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にあります。
