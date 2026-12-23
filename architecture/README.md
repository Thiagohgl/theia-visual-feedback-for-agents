# How Theia works

Pressing **Space** closes the current point. Theia keeps the screenshot, start and end times, and microphone samples together. **P** closes the last point and opens the review. Each note stays editable, including when a point contains no speech.

```mermaid
flowchart TD
    Design["OpenPencil · Theia.fig"] -->|generate theme.rs| UI["Rune controls and review"]
    UI <-->|actions and state| App["Rust app · main.rs"]
    App -->|display and microphone| Capture["theia-capture"]
    Capture -->|pixels| Marks["Marks · paint and undo"]
    Capture -->|one point of mono audio| VAD["Silero ONNX"]
    VAD -->|speech with context| Whisper["Local Whisper"]
    Marks -->|annotated image| App
    Whisper -->|note for that point| App
    App -->|reviewed points| Share["theia-share"]
    Share -->|Copy feedback| Clipboard["File list on the clipboard"]
    Share -->|Export files| Downloads["Independent copy in Downloads"]
```

[The app](../src/main.rs) owns the recording lifecycle. [Rune views](../src/ui.rs) present the controls and review. Edit the [OpenPencil document](../design/Theia.fig) and [regenerate the theme](../design/README.md) to change shared colors, sizes or labels.

## Follow one point

Suppose you press Space at 3 seconds, stay silent until 6 seconds and stop at 8 seconds. The second point starts at 3 seconds. Its screenshot belongs to the end of that interval. Voice activity detection can discard the initial pause without changing the note's point number or the times shown in the review.

[Capture](../capture/src/lib.rs) swaps out the current sample buffer before resampling it. New microphone samples can arrive while the previous point converts to 16 kHz mono. [ScreenCaptureKit](../capture/src/macos.rs) excludes Theia's process on macOS. [Windows and Linux](../capture/src/desktop.rs) use xcap.

[Speech](../speech/src/lib.rs) runs Silero ONNX first. Silent points skip Whisper. Speech recognition uses whisper.cpp through Rust bindings, with Metal enabled on Apple silicon. Setup downloads Whisper weights and checks their size and SHA-256 digest. Recorded samples stay local.

[Sharing](../share/src/lib.rs) converts the reviewed points to files. **Copy feedback** puts `feedback.md`, `point-001.png`, `point-002.png` and any subsequent screenshots on the clipboard in one file list. The Markdown uses relative links and records each point's times. The receiving app decides which attachments it accepts. **Copy notes** puts plain text on the clipboard, including the matching filenames.

Finish pasting before starting the next recording. A new recording removes older managed sessions. **Export files** writes a separate folder in Downloads that survives cleanup.

## Find a rule to change

[Components](../.ael/system.k) define file ownership and forbidden imports. [Workflow](../.ael/workflow.k) describes the path from recording to export and the decisions behind it. [Invariants](../.ael/invariants.k) link each guarantee to its regression tests.

| Invariant | What the tests check |
| --- | --- |
| `one_point` | [Capture](../capture/src/lib.rs) drains samples once, mixes channels and preserves duration when resampling. |
| `point_boundary` | [App](../src/main.rs) pairs the samples and marks with the correct screenshot and retains edits across selection changes. |
| `annotation_undo` | [Drawing](../src/marks.rs) removes the last mark and keeps the previous image intact. |
| `speech_gate` | [Transcription](../speech/src/lib.rs) skips silence. The optional demo test checks voiced audio. |
| `verified_model` | [Model setup](../speech/src/lib.rs) rejects partial downloads. |
| `point_identity` | [Feedback tests](../share/src/tests.rs) compare filenames, timestamps, text and pixels for two points. |
| `file_order` | [Clipboard tests](../share/src/tests.rs) inspect the complete payload and reject invalid batches before copying. |
| `cleanup_scope` | [Storage tests](../share/src/tests.rs) protect explicit exports, unmarked folders and symlink targets. |

The three backend crates can each be tested without opening a window. An import of Rune in the speech crate violates the boundary. The AEL map also names the public Rust import paths, such as `theia_share`, so the same check catches cross-crate dependencies.

## Run the architecture checks

Install [AEL 0.3.0](https://github.com/0xff-ai/ael/releases/tag/v0.3.0). Run the following in a Git clone to enable the hooks and inspect the system.

```sh
sh scripts/check-ael.sh --install
ael map
ael inspect flow.record_to_export
ael inspect invariant.cleanup_scope
ael contract share/src/lib.rs
```

Run `ael serve` to open the local Workbench or `ael inspect --mermaid` for the dependency graph.

Anyone editing Theia can update the specification and its pins. The [check script](../scripts/check-ael.sh) runs `ael --no-daemon check --allow-spec-edit --strict`. Both errors and warnings fail the check. It never refreshes pins automatically.

1. Update affected implementation, tests and `.ael/*.k` files together.
2. Run the tests, then `sh scripts/check-ael.sh`. AEL verifies bindings and pinned evidence. It does not execute tests.
3. For an intended change to a bound signature or verifier, inspect the diff, run `ael --no-daemon pin`, and repeat the check. Include the updated [pins](../.ael/ael.pins).
4. Stage the files. The [commit hook](../.githooks/pre-commit) checks an isolated copy of the index. Run `sh scripts/check-ael.sh --staged` to reproduce it. The [workflow](../.github/workflows/ael.yml) checks each Git commit in a push or pull request. Use `sh scripts/check-ael.sh --commit HEAD` to check a committed snapshot.

Run the workspace tests from the project root. The optional speech test needs FFmpeg and downloads the model if missing.

```sh
cargo test --workspace
cargo test -p theia-speech recognizes_demo_speech -- --ignored
```
