<p align="center">
  <img src="docs/theia.png" width="202" alt="Theia's watercolor eye">
</p>

<h1 align="center">Theia</h1>

<p align="center"><strong>Show your agent what you mean.</strong></p>

Draw on your screen and describe the changes you want your AI coding agent to make. Theia gives each point a timestamp, an editable note and a numbered screenshot. **Copy feedback** puts the Markdown file and all the PNGs on the clipboard together.

https://github.com/user-attachments/assets/80cfd2d1-3f66-4e58-bd65-216822c27534

Unmute for narration. [Download the 27-second video](docs/theia.mp4) · [View the captioned GIF](docs/demo.gif)

## Record a review

1. Open Theia and switch to the app you want to review. Press **Control + Shift + Command + R** on macOS or **Ctrl + Shift + R** on Windows and Linux. You can also click **Start recording**.
2. Press **F**, draw a box around Invite and say "Rename Invite to Invite people."
3. Press **Space** to save that point. Press **D**, draw an arrow to the schedule and say "Show the time zone here."
4. Press **P** to stop. After transcription, select a point to check its screenshot or edit the note.
5. Click **Copy feedback** and paste into a chat that accepts file attachments. You should see `feedback.md`, `point-001.png` and `point-002.png`. Each image has a red number that matches its note, even if the chat reorders the files.

If a chat drops the Markdown file, paste **Copy notes** as text, then paste **Copy screenshots**. **Export files** saves an independent folder in Downloads.

Paste before starting another recording. Once screen and microphone access succeed, Theia deletes previous temporary sessions. Explicit exports survive. Reviews live in memory until you close the app or record again.

## Shortcuts

| Key | Action |
| --- | --- |
| A | Pass clicks to the app underneath. Press S, D or F to resume drawing. |
| S | Pen |
| D | Arrow |
| F | Rectangle |
| G | Undo the last mark |
| Space | Save a point and clear the marks |
| P | Finish and review |
| Ctrl + Shift + R | Start or stop |
| Ctrl + Shift + N | Save a point |
| Ctrl + Shift + T | Toggle typing mode. It releases the single-key shortcuts. |

On macOS add Command to the three shortcuts with modifiers. In pointer mode, clicks pass through the toolbar too. Use the keyboard to change modes.

## Build

Theia uses Rust and [Rune](https://github.com/anomalyco/rune) for a compact window that expands to cover the display while recording. The signed app has been tested on an Apple silicon Mac. Windows and Linux have capture implementations but still need testing on those systems.

Install Rust through rustup, CMake, Clang and your platform's native build tools. The repository pins Rust in `rust-toolchain`.

### macOS 14 or later on Apple silicon

Install the Xcode command line tools and CMake. In the directory containing Cargo.toml, run

```sh
bash scripts/build-mac.sh
```

Quit any previous copy and move `dist/Theia.app` to `~/Applications`. Keep using that path. The signing script reuses the local identity, checks the previous app's designated requirement and refuses a mismatched update. Keep the signing key private. Grant screen recording and microphone access to Theia when prompted.

### Windows and Linux

Use the MSVC Rust toolchain, Visual Studio C++ build tools, LLVM and CMake on Windows. On Linux use an X11 session. Wayland can restrict capture, click-through and global shortcuts. Install development headers for ALSA, PipeWire, X11, XCB, xkbcommon, Clang and pkg-config.

```sh
cargo build --release --locked
```

Run `target/release/theia.exe` on Windows or `target/release/theia` on Linux. Keep any runtime libraries Cargo places alongside the executable.

## Local speech recognition

The first recording downloads a 574 MB quantized Whisper large-v3 turbo model. Run the executable with `--setup` to fetch and verify it ahead of time. Later recordings work offline.

Silero VAD runs through ONNX Runtime. It filters silence separately for each point before whisper.cpp transcribes speech and automatically detects the language. Whisper uses Metal on Apple silicon and CPU on other builds. Audio and screenshots stay on this computer unless you share them.

## Development

See the [architecture and invariants](architecture/README.md), [OpenPencil design guide](design/README.md) and [speech licenses](speech/NOTICE.md).

Install [AEL](https://ael.sh) 0.3.0 and enable the strict Git hooks in a clone.

```sh
sh scripts/check-ael.sh --install
sh scripts/check-ael.sh
cargo test --workspace --locked
```

The hooks check staged files. CI checks every commit. After intentionally changing a bound signature or test, inspect the change, run `ael --no-daemon pin`, rerun the strict check and include the updated pins.

With FFmpeg installed, run `cargo test -p theia-speech --locked -- --include-ignored` to transcribe the walkthrough. To render a walkthrough frame using the sample workspace, run

```sh
cargo run --features demo -- --scene review2 --snap review.png --scale 1
```

The [demo scenes](src/demo.rs) provide sample data to the same [views](src/ui.rs) as the installed app.

## License

Theia's original code is available under the [MIT License](LICENSE). You can use, modify and distribute it commercially. Include the copyright and license notices in copies or substantial portions of the software.

See [third-party notices](THIRD_PARTY_NOTICES.md) for the licenses covering dependencies, fonts and models.
