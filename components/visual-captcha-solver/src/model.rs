use burn::{
    nn::{
        Linear, LinearConfig, Relu,
        conv::{Conv2d, Conv2dConfig},
        pool::{AdaptiveAvgPool2d, AdaptiveAvgPool2dConfig},
    },
    prelude::*,
};

use crate::{HEIGHT, SYMBOL_WIDTH, SYMBOLS, Symbol};

#[derive(Module, Debug)]
pub struct SymbolModel {
    first: Conv2d,
    second: Conv2d,
    pool: AdaptiveAvgPool2d,
    hidden: Linear,
    output: Linear,
    activation: Relu,
}

impl SymbolModel {
    #[must_use]
    pub fn new(device: &Device) -> Self {
        Self {
            first: Conv2dConfig::new([1, 16], [3, 3])
                .with_stride([2, 2])
                .init(device),
            second: Conv2dConfig::new([16, 32], [3, 3])
                .with_stride([2, 2])
                .init(device),
            pool: AdaptiveAvgPool2dConfig::new([8, 8]).init(),
            hidden: LinearConfig::new(32 * 8 * 8, 128).init(device),
            output: LinearConfig::new(128, SYMBOLS.len()).init(device),
            activation: Relu::new(),
        }
    }

    #[must_use]
    pub fn forward(&self, images: Tensor<4>) -> Tensor<2> {
        let count = images.dims()[0];
        let images = self.activation.forward(self.first.forward(images));
        let images = self.activation.forward(self.second.forward(images));
        let images = self.pool.forward(images).reshape([count, 32 * 8 * 8]);
        self.output
            .forward(self.activation.forward(self.hidden.forward(images)))
    }
}

#[must_use]
pub fn prepare_batch(examples: &[Symbol], device: &Device) -> Tensor<4> {
    let pixels: Vec<f32> = examples
        .iter()
        .flat_map(|example| {
            example
                .pixels
                .iter()
                .map(|pixel| 1.0 - f32::from(*pixel) / 255.0)
        })
        .collect();
    Tensor::from_data(
        TensorData::new(pixels, [examples.len(), 1, HEIGHT, SYMBOL_WIDTH]),
        device,
    )
}
