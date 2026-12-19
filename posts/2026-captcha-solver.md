---
date: Sun, 20 Dec 2026 17:21:00 +0300
---

# CAPTCHA solver

[This 6mb model](https://github.com/ksevelyar/blog/tree/main/components/captcha-solver) solves five-character CAPTCHAs.

Both the captcha generator and model runs in your browser using WebAssembly.

{{< wasm-captcha >}}

To keep things from going brrr, there’s a one-second delay between CAPTCHAs. On my desktop, solving one takes ~5 ms.

The CAPTCHA generator is a Rust port of [elixir-captcha](https://github.com/davidqhr/elixir-captcha)

The model was trained using [Burn](https://github.com/tracel-ai/burn) with the ROCm backend on fresh images from the same generator. Training on an AMD Radeon RX 9060 XT with 16 GB of VRAM took ~1h 20m, with GPU utilization reaching at most 13%.
