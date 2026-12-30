# TinySubtitle Native 3.2.1

Native Windows desktop application for offline movie subtitles. No browser, Node.js or WebAssembly. It uses the original Rust TinyASR and TinyTranslate libraries, their existing quantized models, and FFmpeg / FFprobe installed on the system.

## Download
Open **Actions → Build Windows → latest successful run → Artifacts → TinySubtitle-Windows-x64**.
The artifact includes `TinySubtitle.exe` and, when the installer build succeeds, `TinySubtitle-Setup.exe`.

## Workflow
- Add movies or drop them onto the window. Open **Manage languages** to enable and download any of the 73 supported source languages, including Japanese, Korean, Chinese, and more. English and Russian are enabled by default. Select an enabled language or automatic detection and the audio track. Auto detection considers only enabled languages; select manually if uncertain.
- Pick SRT or ASS (or both), conversational Persian or neutral translation, CPU thread count, and whether to **Save original-language subtitles**.
- If you have models from TinySubtitle 2.0, the app looks in the old installation's model directory and settings automatically. For a portable older installation, choose **Use existing models folder** and select its `models` directory.
- The application can fetch and verify the missing models for the enabled languages. Shared files are cached once; disabling a language does not delete downloaded files. New language models may download when needed during processing. No movie is uploaded.
- Choose Start; subtitles are saved beside the video. `Movie.srt` and `Movie.ass` are Persian; `Movie.en.srt` / `Movie.ru.srt` / `Movie.ja.srt` and corresponding ASS files hold the original dialogue when enabled. Turning the option off creates only Persian files. Persian input is transcribed directly to the Persian filenames without translation. Existing Persian subtitles are backed up; original-language duplicates get a numeric suffix.
- FFmpeg and FFprobe must be in PATH or next to the executable, as in the previous version.

## Separate speakers
- **Separate speakers** is enabled by default. It downloads two SHA-256-verified speaker models (~46 MB) once, then works entirely offline. The count can be automatic or manually set if known. In auto mode, **Voice matching** offers Balanced, More splits and Fewer splits: more splits favors keeping distinct voices apart; fewer splits reduces fragmentation when the same speaker changes tone.
- The same audio samples used for TinyASR are analyzed with Sherpa-ONNX diarization (Pyannote segmentation + ERes2Net embeddings). The app aligns each timed ASR word to a detected anonymous speaker, forces a new cue on every speaker change, and translates each cue separately.
- Neither real identities nor names are inferred. No biometric profiles are saved. Audio and turn metadata are temporary and deleted when the job ends. Simultaneous dialogue, strong music or very short turns can be imperfect. This analysis adds processing time and temporary disk/RAM use (about 230 MB of mono PCM per hour of video, plus model and inference memory). Disable it to use the older fast path.
- Sherpa-ONNX: https://github.com/k2-fsa/sherpa-onnx (Apache-2.0); ONNX Runtime: https://github.com/microsoft/onnxruntime (MIT).
- Speaker models: https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0 and https://huggingface.co/csukuangfj/speaker-embedding-models. Model weights are not bundled with the application.
- The speaker worker is isolated in a cancellable subprocess; if it fails, the UI reports the error rather than silently mixing speakers.

## Build from source
The CI workflow checks out just the source of the two upstream projects using sparse checkouts, pinned to known compatible commits, and builds with Rust stable on Windows. To build locally, checkout these source directories as `vendor/tinyasr` and `vendor/tinytranslate` or run the equivalent steps in the workflow, then `cargo build --release`.

Upstream engines and models are Apache-2.0:
- https://github.com/dkaraush/tinyasr
- https://github.com/dkaraush/tinytranslate

Models are verified against Git blob hashes at download/load. The app uses native CPU threads, beam 4, word timing, and the informal translation control; automatic translation is not guaranteed to match human translation.
