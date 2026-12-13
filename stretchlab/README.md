# StretchLab

A true-stretched resolution and refresh-rate manager for VALORANT. One Rust
binary, no installer, no .NET, no Electron, no driver control panel tour.

```
   resolution  ->  any mode the panel reports
   refresh     ->  any rate the panel allows at that resolution
   stretching  ->  Windows' own scaling value, set for you
   safety      ->  every change reverts itself if you do not confirm
```

![layout](docs/layout.png)

---

## What "true stretched" actually is

Setting a 4:3 resolution is only half the job. By default Windows (or the GPU
driver) pillarboxes a 4:3 mode on a 16:9 panel: black bars left and right, same
small player models. True stretched means the scaler is told to fill the panel
instead, so 1280x960 covers all of your 2560x1440 and models get ~33% wider.

StretchLab does three things, in this order:

1. **Scaling.** Sets `Scaling = 2` (stretched) under
   `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\Configuration\<layout>\<index>`
   for every display layout Windows knows about, remembering each previous value
   so it can be put back exactly. This is the only step that needs
   administrator, and only the first time.
2. **Mode.** Switches the display to your chosen resolution and refresh rate
   through `ChangeDisplaySettingsEx`, testing the mode first so a bad pair fails
   instead of blanking the screen.
3. **Game.** Optionally starts VALORANT through the Riot Client and puts your
   desktop back when the game exits. In game, pick the same resolution with
   display mode **Fullscreen**.

Nothing is injected, hooked, or patched. No game file is read or written, no
process is touched except starting the launcher the way a shortcut would. The
tool only talks to the display APIs and to one registry value that Windows owns.

If the image still has black bars after step 1, the GPU driver is overriding
Windows. The sidebar shows the exact setting to change for your vendor
(NVIDIA: *Scaling: Full-screen, performed on GPU, Override*; AMD: *GPU Scaling
on, Full panel*; Intel: *Scale: Stretch*).

---

## Features

| | |
|---|---|
| **Presets** | 1280x960, 1440x1080, 1024x768, 1280x1024, 1680x1050, native - one click each |
| **Custom** | Any width/height in 16 px steps, any refresh rate the panel reports for that resolution, four scaling modes |
| **Live preview** | Draws your panel, the image inside it, and a figure that widens by the real stretch factor as you change settings |
| **Undo timer** | After every change: a countdown card. No confirmation, no change - the old mode comes back by itself |
| **Session-only by default** | The mode is not written to the registry unless you ask, so a reboot always returns your desktop to normal |
| **Profiles** | Save any mode + scaling pair, apply it later with one click |
| **Game watch** | Launch VALORANT from the app, and the desktop mode is restored when it closes |
| **Multi-monitor** | Per-display, primary first, with a picker when there is more than one |
| **Two languages** | English and ไทย, switchable at runtime |
| **Motion** | Spring-driven, frame-rate independent, and fully switchable off |

---

## Run it

`StretchLab.exe` is a single 5.7 MB file. No installer, no runtime, no DLLs
beside it: it imports nothing but Windows' own system libraries. Put it
anywhere and double-click it.

First run, two things to expect:

- **SmartScreen**: the binary is not code-signed, so Windows shows
  "Windows protected your PC". *More info* -> *Run anyway*. (Signing needs a
  certificate; there is none here.)
- **No UAC prompt on startup.** The app runs as you. It asks for administrator
  only when it has to write the scaling value, and only then.

## Build

Needs the Rust toolchain and, on Windows, the MSVC build tools.

```powershell
rustup default stable
cargo build --release
# target\release\StretchLab.exe   (single file, no dependencies)
```

Cross-compiling the Windows binary from Linux (what produced the file above):

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
# target/x86_64-pc-windows-gnu/release/StretchLab.exe
```

`.cargo/config.toml` already points at the mingw linker and asks for a
self-contained link, so the result needs no libgcc or libwinpthread next to it.
Type-checking against MSVC works without any Windows machine:

```bash
rustup target add x86_64-pc-windows-msvc
cargo check --target x86_64-pc-windows-msvc
cargo test        # 14 tests, host toolchain
```

The release profile uses fat LTO, one codegen unit, `panic = abort` and symbol
stripping. The UI is drawn with egui on OpenGL via glow: the window idles at 0%
CPU when nothing is animating, and repaints only while something moves.

Run it as administrator once if you want the scaling step; everything else works
unelevated, and the app asks for elevation only when it needs it (the title bar
badge shows which you are in).

---

## Where things are stored

```
%APPDATA%\StretchLab\config.json    settings, profiles, and the undo state
                                    (desktop baseline mode + previous registry
                                    scaling values)
```

Deleting that file resets the app. It does not undo anything: use
**Back to native** in the app first if a stretched mode is still active.

---

## ภาษาไทย

**StretchLab** คือโปรแกรมจัดการความละเอียดและรีเฟรชเรตสำหรับ VALORANT แบบ true
stretched ไฟล์เดียว ไม่ต้องติดตั้ง ไม่ต้องแก้รีจิสทรีเอง

สิ่งที่โปรแกรมทำ เรียงตามลำดับ:

1. **ตั้งค่าการยืดของวินโดวส์** เขียนค่า `Scaling = 2` ให้ทุกการจัดเรียงจอ และจำค่าเดิมไว้เพื่อย้อนกลับได้
   ขั้นตอนนี้ต้องใช้สิทธิ์แอดมินครั้งแรกครั้งเดียว ถ้าไม่ทำ ภาพ 4:3 จะมีแถบดำซ้ายขวา
2. **เปลี่ยนโหมดจอ** ผ่าน `ChangeDisplaySettingsEx` โดยทดสอบโหมดก่อนใช้จริง ถ้าจอไม่รองรับจะแจ้งเตือน
   แทนที่จะปล่อยให้จอดับ
3. **เปิดเกม** (ถ้าต้องการ) แล้วคืนค่าเดสก์ท็อปให้เองเมื่อออกจากเกม ในเกมให้เลือกความละเอียดเดียวกัน
   และโหมด Fullscreen

ไม่มีการแก้ไขไฟล์เกม ไม่มีการอ่านหรือเขียนหน่วยความจำของเกม ไม่มีการ inject อะไรทั้งนั้น
โปรแกรมคุยกับ API ของจอภาพและค่าเดียวในรีจิสทรีของวินโดวส์เท่านั้น

จุดที่ออกแบบมาเพื่อคนไม่เคยตั้งค่าแบบนี้:

- **พรีเซ็ตกดครั้งเดียว** - 1280x960 คือค่าที่โปรใช้มากที่สุด กดปุ่มเดียวจบ
- **ภาพตัวอย่าง** - เห็นเลยว่าตัวละครจะกว้างขึ้นเท่าไร ก่อนกดใช้
- **นับถอยหลังย้อนกลับ** - ถ้าจอมืดหรืออ่านไม่ออก ไม่ต้องทำอะไร เดี๋ยวค่าเดิมกลับมาเอง
- **ค่าไม่ติดถาวร** - ค่าเริ่มต้นจะไม่เขียนลงรีจิสทรี เปิดเครื่องใหม่ก็กลับเป็นปกติ
- **สลับภาษาไทย/อังกฤษ** ได้ในหน้าตั้งค่า

**การใช้งาน:** ไฟล์ `StretchLab.exe` เป็นไฟล์เดียวจบ ขนาด 5.7 MB ไม่ต้องติดตั้ง ไม่ต้องมี DLL อะไรวางข้าง ๆ
วางไว้ที่ไหนก็ได้แล้วดับเบิลคลิกเลย

ครั้งแรกที่เปิด: วินโดวส์จะขึ้น SmartScreen ว่า "Windows protected your PC" เพราะไฟล์ยังไม่ได้เซ็นใบรับรอง
ให้กด *More info* แล้วกด *Run anyway* ส่วน UAC จะไม่เด้งตอนเปิดโปรแกรม จะเด้งเฉพาะตอนที่ต้องเขียนค่าการยืดเท่านั้น

การคอมไพล์เอง: `cargo build --release` แล้วได้ไฟล์ `target\release\StretchLab.exe` ไฟล์เดียว

---

## Licence

MIT for the code. Bundled fonts are under the SIL Open Font License 1.1:
Inter (The Inter Project Authors) and Noto Sans Thai (The Noto Project Authors),
subset to the glyphs this UI uses. See `assets/FONTS-LICENSE.md`.
