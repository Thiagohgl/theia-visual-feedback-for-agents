import ael
import ael.ref
import ael.impl

ael.Requirement("portable_review") {
    title = "Portable visual feedback"
    statement = "A reviewer can send editable notes and matching screenshots to an agent through the operating system clipboard."
}

ael.Component("app") {
    title = "Recording and review"
    preserves = [ref.invariant("point_boundary")]
    runtime = "Rust"
    statement = "The app handles shortcuts, pairs each capture with its spoken note and routes the reviewer's export requests."
    satisfies = [ref.requirement("portable_review")]
    uses = [
        ref.component("ui")
        ref.component("marks")
        ref.component("capture")
        ref.component("speech")
        ref.component("share")
        ref.component("rune")
    ]
    consumes = [ref.interface("point_audio")]
}

impl.Bind(ref.component("app")) {
    owns = [impl.glob("src/**")]
    code = [
        impl.symbol("main", file = "src/main.rs")
        impl.symbol("State::start")
        impl.symbol("State::finish_point")
        impl.symbol("State::save_frame")
        impl.symbol("State::share")
        impl.symbol("poll")
        impl.file("Cargo.toml")
    ]
}

ael.Component("ui") {
    title = "Rune views"
    runtime = "Rust"
    statement = "Rune presents the recording controls and the editable review with its Copy feedback action."
    uses = [ref.component("rune"), ref.component("design"), ref.component("marks")]
    forbids = [
        ael.Forbid(ref.component("speech")) {reason = "Rendering a view must never start model inference."}
        ael.Forbid(ref.component("capture")) {reason = "The recording lifecycle determines when devices open."}
    ]
}

impl.Bind(ref.component("ui")) {
    owns = [impl.glob("src/ui.rs")]
    code = [impl.symbol("view")]
}

ael.Component("marks") {
    title = "Screenshot annotations"
    preserves = [ref.invariant("annotation_undo")]
    runtime = "Rust"
    statement = "The drawing code places the reviewer's marks on the captured image for the selected point."
    forbids = [
        ael.Forbid(ref.component("capture")) {reason = "Apply marks to the supplied frame."}
        ael.Forbid(ref.component("speech")) {reason = "Drawing must work when the microphone is silent."}
        ael.Forbid(ref.component("share")) {reason = "Drawing on an image must never write to the clipboard."}
    ]
}

impl.Bind(ref.component("marks")) {
    owns = [impl.glob("src/marks.rs")]
    code = [impl.symbol("Marks::paint"), impl.symbol("Marks::undo")]
}

ael.Component("capture") {
    title = "Screen and microphone"
    runtime = "theia-capture"
    statement = "The capture crate reads display pixels and drains microphone samples at each point boundary."
    implements = [ref.interface("point_audio")]
    preserves = [ref.invariant("one_point")]
    forbids = [
        ael.Forbid(ref.component("rune")) {reason = "Device acquisition works independently of the view."}
        ael.Forbid(ref.component("share")) {reason = "Reading a device gives no authority to publish or delete files."}
        ael.Forbid(ref.component("speech")) {reason = "The app schedules recognition after the device hands off a point."}
    ]
}

impl.Bind(ref.component("capture")) {
    owns = [impl.glob("capture/src/**")]
    code = [
        impl.symbol("Mic::start")
        impl.symbol("Mic::take")
        impl.symbol("screen", file = "capture/src/macos.rs")
        impl.symbol("screen", file = "capture/src/desktop.rs")
    ]
}

ael.Component("speech") {
    title = "Local transcription"
    runtime = "theia-speech"
    statement = "Silero detects voice in each point and local Whisper transcribes the detected speech."
    consumes = [ref.interface("point_audio")]
    preserves = [ref.invariant("speech_gate"), ref.invariant("verified_model")]
    forbids = [
        ael.Forbid(ref.component("rune")) {reason = "The recognizer must run without an open window."}
        ael.Forbid(ref.component("capture")) {reason = "The recognizer only receives samples supplied by the app."}
        ael.Forbid(ref.component("share")) {reason = "Recognition has no authority over exports or cleanup."}
    ]
}

impl.Bind(ref.component("speech")) {
    owns = [impl.glob("speech/src/**")]
    code = [impl.symbol("prepare"), impl.symbol("verified"), impl.symbol("voiced_audio"), impl.symbol("transcribe")]
}

ael.Component("share") {
    title = "Files and clipboard"
    runtime = "theia-share"
    statement = "The sharing crate assembles the notes and numbered images, manages temporary files and writes explicit exports."
    implements = [ref.interface("feedback_files")]
    preserves = [ref.invariant("cleanup_scope"), ref.invariant("point_identity"), ref.invariant("file_order")]
    forbids = [
        ael.Forbid(ref.component("rune")) {reason = "Export receives point data independent of the window."}
        ael.Forbid(ref.component("speech")) {reason = "Export must work with a manually written note."}
        ael.Forbid(ref.component("capture")) {reason = "Copy the reviewed images without capturing the display again."}
    ]
}

impl.Bind(ref.component("share")) {
    owns = [impl.glob("share/src/**")]
    code = [impl.symbol("Point"), impl.symbol("clear"), impl.symbol("share"), impl.symbol("Store::export"), impl.symbol("format_notes")]
}

ael.Component("rune") {
    title = "Rune framework"
    external = True
    statement = "Rune supplies the native window, input events and rendering primitives for Theia's views."
}

ael.Component("design") {
    title = "Editable design"
    runtime = "OpenPencil"
    statement = "The OpenPencil document collects the visual design and labels for recording and reviewing feedback."
}

impl.Bind(ref.component("design")) {
    owns = [impl.glob("design/**"), impl.glob("src/theme.rs"), impl.glob("desktop/identity/**")]
    code = [impl.file("design/Theia.fig"), impl.file("design/export-tokens.mjs")]
}

ael.Component("tooling") {
    title = "Project checks"
    statement = "The commit hooks and continuous integration validate each proposed Git snapshot against its own architecture."
}

impl.Bind(ref.component("tooling")) {
    owns = [impl.glob("scripts/**")]
    code = [
        impl.file("scripts/check-ael.sh")
        impl.file(".githooks/pre-commit")
        impl.file(".githooks/pre-merge-commit")
        impl.file(".githooks/pre-applypatch")
        impl.file(".github/workflows/ael.yml")
    ]
}

ael.Interface("point_audio") {
    title = "Point audio"
    mechanism = "api"
    statement = "Each point carries its own mono audio as floating-point samples at 16,000 samples per second."
}

ael.Interface("feedback_files") {
    title = "Portable feedback files"
    mechanism = "format"
    statement = "The feedback.md document links each screenshot by its relative point-NNN.png filename and records when the screenshot was taken."
}

# AEL 0.3 resolves Cargo path dependencies by their external crate import
# names. Nest the public APIs under their owners so forbids cover both
# internal paths and cross-crate uses, including fully qualified calls.
ael.Component("theia_capture") {
    title = "Capture API"
    external = True
    parent = ref.component("capture")
    statement = "The capture crate exposes the screen function and microphone interface to the application."
}

ael.Component("theia_speech") {
    title = "Speech API"
    external = True
    parent = ref.component("speech")
    statement = "The speech crate exposes model setup and local transcription to the application."
}

ael.Component("theia_share") {
    title = "Sharing API"
    external = True
    parent = ref.component("share")
    statement = "The sharing crate exposes feedback points, clipboard actions and cleanup to the application."
}
