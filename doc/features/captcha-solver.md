# CAPTCHA solver

## Implementation
The selected model processes the complete 200 × 70 grayscale image. It uses three convolution layers (16, 32, and 64 channels), adaptive average pooling to 4 × 24, a 256-unit hidden layer, and five independent 23-class output positions. Input pixels are normalized as `1 - pixel / 255`. Training uses fresh generator samples and Adam; the selected checkpoint is epoch 1,065. Its weights and settings are in `components/captcha-solver/model/`.

The epoch-1,065 checkpoint solved 2,033/2,048 validation answers (99.27%). On the separate test stream with seed 74113 it solved 4,025/4,096 (98.27%) and classified 20,406/20,480 characters correctly (99.64%). Validation was used for checkpoint selection; the held-out test was evaluated once after selection. The best validation score was not exceeded through epoch 1,350. Position 4, followed by position 3, was weakest on the held-out test.

## ROCm build

```sh
nix develop .#rocm
cargo build --release -p captcha-solver --features rocm --bin training
```

The ROCm shell provides a pinned Tracel LLVM bundle and ROCm dependencies. The training binary uses ROCm when compiled with the `rocm` feature; set `BURN_DEVICE=flex` to select the CPU instead. A build without `rocm` uses the CPU.

## Behavioural scenarios
### 1. The CAPTCHA generator renders an image and a five-character answer
1. Give the CAPTCHA generator a fixed input fixture: character values `[0, 1, 2, 3, 4]`, 200 zero distortion bytes, 100 zero dot values, and two zero initial distortion offsets.
2. Ask the CAPTCHA generator to generate an image and answer.
3. Check that the image is 200 × 70 pixels and contains white and non-white pixels.
4. Check that the answer is `abcda`.

### 2. The CAPTCHA generator repeats its output for the same input
1. Give two CAPTCHA generators independent copies of the fixture above.
2. Ask each generator to produce an image and answer.
3. Check that both answers are `abcda`.
4. Check that the images match pixel by pixel.

### 3. Training resumes the saved model, optimizer, and random stream
1. Train for one epoch using eight training samples, eight validation samples, eight test samples, and seeds `20001`, `20002`, and `20003` respectively.
2. Check that the checkpoint contains weights, optimizer state, training state, and settings.
3. Train a separate run for two epochs with the same settings.
4. Resume the one-epoch checkpoint through epoch two with test seed `20004`.
5. Check that the resumed run reports the same second-epoch results as the uninterrupted run.
