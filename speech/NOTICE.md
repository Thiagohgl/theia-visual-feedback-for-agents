# Speech model and runtime notices

Theia uses [Silero VAD](https://github.com/snakers4/silero-vad), distributed in the [silero Rust crate](https://github.com/Findit-AI/silero), with [ONNX Runtime](https://github.com/microsoft/onnxruntime). [whisper.cpp](https://github.com/ggml-org/whisper.cpp) runs the [Whisper large-v3 turbo Q5 model](https://huggingface.co/ggerganov/whisper.cpp/blob/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin).

- Silero VAD, Copyright (c) 2020-present Silero Team
- silero, Copyright (c) 2026 FinDIT studio authors, Copyright (c) 2015 The Rust Project Developers
- ONNX Runtime, Copyright (c) Microsoft Corporation
- whisper.cpp, Copyright (c) 2023-2024 The ggml authors
- Whisper, Copyright (c) 2022 OpenAI

## MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
