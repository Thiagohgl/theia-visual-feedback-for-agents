import ael
import ael.impl
import ael.ref

ael.State(ref.component("share"), "managed_sessions") {
    title = "Temporary feedback files"
    form = "store"
    persistence = "disk"
    concurrency = "single_owner"
    statement = "The sharing crate keeps clipboard files in managed folders until the next successful recording start."
    preserves = [ref.invariant("cleanup_scope")]
}

ael.Operation(ref.component("share"), "clear") {
    title = "Clear previous feedback"
    statement = "Starting a recording removes earlier managed feedback files while preserving the reviewer's explicit exports."
    pre = ["Screen and microphone access succeeded."]
    writes = [ref.component("share").state("managed_sessions")]
    effects = ["io"]
    preserves = [ref.invariant("cleanup_scope")]
}

impl.Bind(ref.component("share").operation("clear")) {
    code = [impl.symbol("clear")]
}

ael.Operation(ref.component("capture"), "take") {
    title = "Drain point audio"
    statement = "The microphone hands off the current buffer and collects new samples for the next point."
    interface = ref.interface("point_audio")
    preserves = [ref.invariant("one_point")]
}

ael.Operation(ref.component("app"), "finish_point") {
    title = "Close one point"
    statement = "The app records the point boundary, takes the audio buffer and requests a matching screenshot."
    calls = [ref.component("capture").operation("take")]
    errors = {capture_failed = "Keep the accumulated audio for a retry."}
}

impl.Bind(ref.component("app").operation("finish_point")) {
    code = [impl.symbol("State::finish_point"), impl.symbol("State::save_frame")]
}

impl.Bind(ref.component("capture").operation("take")) {
    code = [impl.symbol("Mic::take")]
}

ael.Operation(ref.component("speech"), "decode") {
    title = "Transcribe one point"
    statement = "The recognizer filters silence and returns the spoken feedback for a single point."
    preserves = [ref.invariant("speech_gate")]
    effects = ["io", "blocking"]
    errors = {unavailable = "The reviewer can still enter the note manually."}
}

impl.Bind(ref.component("speech").operation("decode")) {
    code = [impl.symbol("transcribe"), impl.symbol("voiced_audio")]
}

ael.Operation(ref.component("share"), "publish") {
    title = "Copy or export"
    statement = "The reviewer copies the feedback files, copies notes or screenshots separately, or saves an independent export."
    interface = ref.interface("feedback_files")
    writes = [ref.component("share").state("managed_sessions")]
    preserves = [ref.invariant("point_identity"), ref.invariant("cleanup_scope"), ref.invariant("file_order")]
    effects = ["io"]
}

impl.Bind(ref.component("share").operation("publish")) {
    code = [impl.symbol("share")]
}

ael.Flow("record_to_export") {
    title = "Recording to clipboard"
    statement = "The reviewer annotates a display while speaking, checks each note and copies the feedback files."
    mode = "pipeline"
    trigger = "The reviewer starts a recording."
    satisfies = [ref.requirement("portable_review")]
    steps = [
        ael.Step(ref.component("capture")) {action = "Open the display and microphone."}
        ref.component("share").operation("clear")
        ref.component("app").operation("finish_point")
        ael.Step(ref.component("marks")) {action = "Apply the point's annotations to its screenshot."}
        ref.component("speech").operation("decode")
        ael.Step(ref.component("ui")) {action = "Let the reviewer edit each note and choose Copy feedback."}
        ref.component("share").operation("publish")
    ]
}

ael.Decision("offline_recognition") {
    title = "Local speech processing"
    statement = "Rust runs Silero ONNX and Whisper locally on the audio from each point."
    rationale = "Splitting the microphone stream at the point boundary keeps silence removal from moving words across screenshots."
    governs = [ref.component("app"), ref.component("capture"), ref.component("speech"), ref.interface("point_audio")]
    motivated_by = [ref.invariant("one_point"), ref.invariant("speech_gate")]
}

ael.Decision("explicit_retention") {
    title = "Keep explicit exports"
    statement = "Export creates a separate copy while clipboard actions can reference temporary session files."
    rationale = "Clipboard consumers need the files through paste. Dedicated export folders keep saved reviews safe from automatic cleanup."
    governs = [ref.component("share"), ref.component("app")]
    motivated_by = [ref.invariant("cleanup_scope")]
}
