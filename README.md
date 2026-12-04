# tts-rs

Local text-to-speech desktop app written in Rust with `iced` and `candle`.

Paste text, pick a model, play the output or export it to WAV. Model weights are downloaded from Hugging Face on first run, or can be loaded from a local directory.

## Models

- OmniVoice (PL / EN)
- Fish Speech 1.5 (PL / EN)
- Kokoro-82M (EN)
- Qwen3-TTS (EN / multilingual)

## Build & run

```bash
cargo run --release
```

CPU inference is used by default. CUDA support is available behind the `cuda` feature in `crates/tts`.

## License

Apache-2.0
