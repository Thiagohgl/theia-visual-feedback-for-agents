import ael
import ael.ref
import ael.impl

ael.Invariant("one_point") {
    title = "Separate audio by point"
    category = "consistency"
    scope = [ref.component("capture")]
    statement = "Each microphone sample belongs to one point, and playback duration survives conversion to mono at 16 kHz."
}

impl.Bind(ref.invariant("one_point")) {
    verified_by = [
        impl.symbol("consecutive_points_do_not_share_samples", file = "capture/src/lib.rs")
        impl.symbol("resampling_preserves_duration", file = "capture/src/lib.rs")
        impl.symbol("stereo_becomes_mono", file = "capture/src/lib.rs")
    ]
}

ael.Invariant("speech_gate") {
    title = "Skip silence before Whisper"
    category = "budget"
    scope = [ref.component("speech")]
    statement = "Whisper receives only detected speech with context padding, and silent points return an empty note."
}

impl.Bind(ref.invariant("speech_gate")) {
    verified_by = [
        impl.symbol("silence_skips_whisper", file = "speech/src/lib.rs")
        impl.symbol("recognizes_demo_speech", file = "speech/src/lib.rs", purpose = "Opt-in recognition test with narration and surrounding silence.")
    ]
}

ael.Invariant("annotation_undo") {
    title = "Keep earlier marks"
    category = "consistency"
    scope = [ref.component("marks")]
    statement = "Undo removes only the most recent mark and restores all earlier pixels in the annotated image."
}

impl.Bind(ref.invariant("annotation_undo")) {
    verified_by = [
        impl.symbol("arrow_has_two_wings_and_undo_restores_the_underlying_image", file = "src/marks.rs")
        impl.symbol("pen_preserves_path_and_pointer_leaves_it_alone", file = "src/marks.rs")
    ]
}

ael.Invariant("cleanup_scope") {
    title = "Protect saved exports"
    category = "safety"
    scope = [ref.component("share")]
    statement = "Cleanup removes only marked sessions under the managed root and leaves exports, unmarked folders and symlink targets intact."
}

impl.Bind(ref.invariant("cleanup_scope")) {
    verified_by = [
        impl.symbol("cleanup_preserves_exports", file = "share/src/tests.rs")
        impl.symbol("cleanup_rejects_symlinks", file = "share/src/tests.rs")
    ]
}

ael.Invariant("point_identity") {
    title = "Match notes with screenshots"
    category = "consistency"
    scope = [ref.component("share")]
    statement = "Markdown links and copied notes identify each screenshot by the same point number, filename and timestamp."
}

impl.Bind(ref.invariant("point_identity")) {
    verified_by = [impl.symbol("notes_match_images", file = "share/src/tests.rs")]
}

ael.Invariant("file_order") {
    title = "Copy complete file lists"
    category = "consistency"
    scope = [ref.component("share")]
    statement = "Copy feedback submits feedback.md and every numbered screenshot together in order after validating the complete batch."
}

impl.Bind(ref.invariant("file_order")) {
    verified_by = [
        impl.symbol("copies_ordered_files", file = "share/src/tests.rs")
        impl.symbol("invalid_batch_does_not_copy", file = "share/src/tests.rs")
    ]
    unverified = [impl.Gap {reason = "The tests inspect the clipboard payload. Receiving apps decide which file types they accept and how they display attachments."}]
}

ael.Invariant("verified_model") {
    title = "Verify speech weights"
    category = "safety"
    scope = [ref.component("speech")]
    statement = "The recognizer checks the expected file size and SHA-256 digest before loading Whisper weights."
}

impl.Bind(ref.invariant("verified_model")) {
    verified_by = [impl.symbol("rejects_partial_model", file = "speech/src/lib.rs")]
    unverified = [impl.Gap {reason = "The short-file test checks interrupted downloads. A same-size replacement also requires a digest check."}]
}

ael.Invariant("point_boundary") {
    title = "Keep recordings and edits in point order"
    category = "consistency"
    scope = [ref.component("app")]
    statement = "Closing a point pairs its audio and marks with its screenshot. The next point starts without those marks. Review edits stay with the selected point."
}
impl.Bind(ref.invariant("point_boundary")) {
    verified_by = [impl.symbol("captures_bind_audio_marks_and_notes_to_the_same_point", file = "src/main.rs")]
}
