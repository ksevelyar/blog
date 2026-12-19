# Blog

A static site generator that renders Markdown posts as HTML and embeds Rust WebAssembly components.

## Build

```sh
nix develop
cargo run
```

## Development

```sh
nix develop
serve
```

## Test

```sh
nix develop
ci
```

## ROCm build

On x86-64 Linux, build the CAPTCHA training binary with the ROCm dependencies:

```sh
nix develop .#rocm
cargo build --release -p visual-captcha-solver --features rocm --bin train
```

The ROCm shell provides a pinned Tracel LLVM bundle and ROCm dependencies. The training binary uses ROCm when compiled with the `rocm` feature; set `BURN_DEVICE=flex` to select the CPU instead. A build without `rocm` uses the CPU.

## Documentation

- [Posts](doc/posts.md)
- [RSS](doc/rss.md)
- [Wasm components](doc/wasm_components.md)
- [Generator](doc/generator.md)
