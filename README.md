<div align="center">

<h1>ymd-transcribe</h1>

<p><strong>Turns speech into text with the time of every word, on your own computer.</strong><br>Offline, in 25 European languages.</p>

[![Release](https://img.shields.io/github/v/release/Sakuori/ymd-transcribe?display_name=tag&sort=semver)](https://github.com/Sakuori/ymd-transcribe/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platforms: Windows, macOS and Linux](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)

[**Download**](https://github.com/Sakuori/ymd-transcribe/releases/latest) ·
[Transcriber](https://ymd.galexbh.dev/en/add-ons/transcriptor/) ·
[Usage](#usage) ·
[Protocol](PROTOCOL.md) ·
[ymd](https://github.com/Sakuori/ymd)

<p><img src=".github/cover.webp" alt="A sound wave that turns into lines of text" width="560"></p>

</div>

`ymd-transcribe` is the program behind the [Transcriber](https://ymd.galexbh.dev/en/add-ons/transcriptor/), an add-on of [ymd](https://github.com/Sakuori/ymd) for videos without subtitles. It reads raw audio and prints each sentence with its times, as JSON lines.

> [!TIP]
> To transcribe videos without a terminal, [install ymd](https://ymd.galexbh.dev/en/descargar/) and add the Transcriber from its **Add-ons** section.

## Highlights

- **Offline by design.** It has no network code, and CI transcribes on Linux with the network cut off.
- **Uses the graphics card** through Vulkan, DirectX 12 or Metal, and the processor when there is none.
- **Steady memory use.** The audio is read one minute at a time, so a longer file doesn't need more.
- **Rust without `unsafe`** in its own code, on [wavo](https://github.com/vladkens/wavo).

## Model

The model is not included. ymd uses [Parakeet Ultra](https://huggingface.co/moondream/parakeet-ultra) by Moondream, built on NVIDIA's [parakeet-tdt-0.6b-v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3), under the [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) license. The file is `parakeet-ultra-Q8_0.gguf`, [converted by handy-computer](https://huggingface.co/handy-computer/parakeet-ultra-gguf).

It understands 25 European languages: Bulgarian, Croatian, Czech, Danish, Dutch, English, Estonian, Finnish, French, German, Greek, Hungarian, Italian, Latvian, Lithuanian, Maltese, Polish, Portuguese, Romanian, Russian, Slovak, Slovenian, Spanish, Swedish and Ukrainian.

## Download

Get the package for your system from the [latest release](https://github.com/Sakuori/ymd-transcribe/releases/latest) and check it against `SHA256SUMS`.

| System                | Package                                          |
| --------------------- | ------------------------------------------------ |
| Windows (x64)         | `ymd-transcribe-x86_64-pc-windows-msvc.zip`      |
| Linux (x64)           | `ymd-transcribe-x86_64-unknown-linux-gnu.tar.gz` |
| macOS (Apple Silicon) | `ymd-transcribe-aarch64-apple-darwin.tar.gz`     |
| macOS (Intel)         | `ymd-transcribe-x86_64-apple-darwin.tar.gz`      |

## Usage

The input is mono, 16-bit, 16 kHz audio without a header, which [FFmpeg](https://ffmpeg.org/) can make from any video or audio file:

```sh
ffmpeg -i talk.mp4 -f s16le -ac 1 -ar 16000 talk.pcm
ymd-transcribe --protocol 1 --audio talk.pcm --model parakeet-ultra-Q8_0.gguf
```

It prints one JSON object per line, with the times in milliseconds. This is the output for `tests/jfk.pcm`, with the text and the words cut short:

```text
{"type":"ready","protocol":1,"device":"gpu","total_ms":11000}
{"type":"segment","t0":240,"t1":11000,"text":"And so, my fellow Americans, …","words":[[240,440,"And"],[560,1000,"so,"],…]}
{"type":"progress","done_ms":11000}
{"type":"done"}
```

[PROTOCOL.md](PROTOCOL.md) (in Spanish) describes every argument, message and error.

## Building from source

You need stable Rust.

```sh
cargo test                                          # without the model
YMD_TRANSCRIBE_MODEL=/path/to/parakeet-ultra-Q8_0.gguf \
  cargo test --release -- --include-ignored         # transcribes for real
```

`tests/jfk.pcm` is an excerpt of John F. Kennedy's inaugural address of 1961, in the public domain.

## License

[MIT](LICENSE). Each package includes the licenses of the libraries it carries. The model keeps its own, CC BY 4.0.
