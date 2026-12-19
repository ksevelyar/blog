use burn::{
    nn::{
        Linear, LinearConfig, Relu,
        conv::{Conv2d, Conv2dConfig},
        pool::{AdaptiveAvgPool2d, AdaptiveAvgPool2dConfig},
    },
    prelude::*,
};

use crate::{Captcha, HEIGHT, SYMBOLS, WIDTH};

pub const LENGTH: usize = 5;
pub const CLASSES: usize = SYMBOLS.len();

#[derive(Module, Debug)]
pub struct CaptchaModel {
    first: Conv2d,
    second: Conv2d,
    third: Conv2d,
    pool: AdaptiveAvgPool2d,
    hidden: Linear,
    output: Linear,
    activation: Relu,
}

impl CaptchaModel {
    pub fn new(device: &Device) -> Self {
        Self {
            first: Conv2dConfig::new([1, 16], [3, 3])
                .with_stride([2, 2])
                .init(device),
            second: Conv2dConfig::new([16, 32], [3, 3])
                .with_stride([2, 2])
                .init(device),
            third: Conv2dConfig::new([32, 64], [3, 3]).init(device),
            pool: AdaptiveAvgPool2dConfig::new([4, 24]).init(),
            hidden: LinearConfig::new(64 * 4 * 24, 256).init(device),
            output: LinearConfig::new(256, LENGTH * CLASSES).init(device),
            activation: Relu::new(),
        }
    }

    pub fn forward(&self, images: Tensor<4>) -> Tensor<3> {
        let count = images.dims()[0];
        let images = self.activation.forward(self.first.forward(images));
        let images = self.activation.forward(self.second.forward(images));
        let images = self.activation.forward(self.third.forward(images));
        let images = self.pool.forward(images).reshape([count, 64 * 4 * 24]);
        self.output
            .forward(self.activation.forward(self.hidden.forward(images)))
            .reshape([count, LENGTH, CLASSES])
    }
}

pub fn create_input_tensor(samples: &[Captcha], device: &Device) -> Tensor<4> {
    let pixels: Vec<f32> = samples
        .iter()
        .flat_map(|sample| {
            sample
                .pixels
                .iter()
                .map(|pixel| 1.0 - f32::from(*pixel) / 255.0)
        })
        .collect();
    Tensor::from_data(
        TensorData::new(pixels, [samples.len(), 1, HEIGHT, WIDTH]),
        device,
    )
}

pub fn decode_answer(indices: &[i32]) -> Result<String, &'static str> {
    if indices.len() != LENGTH {
        return Err("a prediction must contain five indices");
    }
    indices
        .iter()
        .map(|&index| {
            usize::try_from(index)
                .ok()
                .and_then(|index| SYMBOLS.as_bytes().get(index))
                .copied()
                .map(char::from)
                .ok_or("invalid model prediction")
        })
        .collect()
}
