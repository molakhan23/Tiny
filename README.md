# TinySubtitle Native 3.0

Native Windows desktop application for offline movie subtitles. No browser, Node.js or WebAssembly. It uses the original Rust TinyASR and TinyTranslate libraries, their existing quantized models, and FFmpeg / FFprobe installed on the system.

## Download
Open **Actions → Build Windows → latest successful run → Artifacts → TinySubtitle-Windows-x64**.
The artifact includes `TinySubtitle.exe` and, when the installer build succeeds, `TinySubtitle-Setup.exe`.

## Workflow
- Add movies or drop them onto the window. Select English, Russian, or automatic language detection and the audio track.
- Pick SRT or ASS (or both), conversational Persian or neutral translation, and CPU thread count.
- If you have models from TinySubtitle 2.0, the app looks in the old installation's model directory and settings automatically. For a portable older installation, choose **Use existing models folder** and select its `models` directory.
- The application can fetch and verify the missing models. No movie is uploaded.
- Choose Start; subtitles are saved beside the video. `Movie.srt` and `Movie.ass` are Persian; `Movie.en.srt` / `Movie.ru.srt` and corresponding ASS files hold the original dialogue. Existing Persian subtitles are backed up; original-language duplicates get a numeric suffix.
- FFmpeg and FFprobe must be in PATH or next to the executable, as in the previous version.

## Build from source
The CI workflow checks out just the source of the two upstream projects using sparse checkouts, pinned to known compatible commits, and builds with Rust stable on Windows. To build locally, checkout these source directories as `vendor/tinyasr` and `vendor/tinytranslate` or run the equivalent steps in the workflow, then `cargo build --release`.

Upstream engines and models are Apache-2.0:
- https://github.com/dkaraush/tinyasr
- https://github.com/dkaraush/tinytranslate

Models are verified against Git blob hashes at download/load. The app uses native CPU threads, beam 4, word timing, and the informal translation control; automatic translation is not guaranteed to match human translation.
