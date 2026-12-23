# Third-party notices

The [project license](LICENSE) covers Theia's original work. The following materials retain their own licenses.

## Fonts included in this repository

Keep the copyright and license files with the fonts when redistributing them. All three use the [SIL Open Font License 1.1](https://openfontlicense.org/open-font-license-official-text/).

| Typeface | Copyright and license |
| --- | --- |
| Cormorant Garamond | [2015, the Cormorant Project Authors](desktop/identity/fonts/CormorantGaramond-OFL.txt) |
| IBM Plex Sans | [2017, IBM Corp.](desktop/identity/fonts/IBMPlexSans-OFL.txt) |
| IBM Plex Mono | [2017, IBM Corp.](desktop/identity/fonts/IBMPlexMono-OFL.txt) |

IBM reserves the font name "Plex".

## Components used by the app

- [Rune](https://github.com/anomalyco/rune/tree/d28caf0a0972cf0a2713f1cb113abaee6f82ee77), Copyright (c) 2026 Anomaly. See its [MIT license](licenses/Rune-MIT.txt), [third-party notices](licenses/Rune-notices.md) and font licenses for [Inter](licenses/Inter-LICENSE.txt) and [IBM Plex Mono](licenses/IBMPlexMono-LICENSE.txt).
- The [speech notices](speech/NOTICE.md) cover Silero VAD, ONNX Runtime, whisper.cpp and Whisper. The Rust build includes the Silero model. Theia downloads the Whisper weights during speech setup.
- [CPAL](https://github.com/RustAudio/cpal) and [XCap](https://github.com/nashaofu/xcap) use Apache-2.0. [Arboard](https://github.com/1Password/arboard) and [global-hotkey](https://github.com/amrbashir/global-hotkey) offer MIT or Apache-2.0.
- The [source for option-ext 0.2.0](https://docs.rs/crate/option-ext/0.2.0/source/) is available under the [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/). If you distribute a build containing changes to that crate, provide its corresponding source to recipients.
- The [webpki root certificates](https://github.com/rustls/webpki-roots) use [CDLA-Permissive-2.0](licenses/CDLA-Permissive-2.0.txt).

## Distribution

[Cargo.lock](Cargo.lock) pins Rust dependencies. Before publishing a binary, collect license texts and attribution notices for the libraries, native components and assets in that build. The set varies by platform and enabled features. Run `cargo metadata --locked --format-version 1 --filter-platform <target-triple>` to inspect the Rust package licenses for a target.

## Design and demo

The optional [OpenPencil CLI](https://github.com/open-pencil/open-pencil) uses the MIT license. [package-lock.json](package-lock.json) records the design tools. The walkthrough's narration was synthesized with the `am_fenrir` voice from [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) (Apache-2.0) using [kokoro-onnx](https://github.com/thewh1teagle/kokoro-onnx) (MIT).
