use std::io::Cursor;

use burn::{module::Module, prelude::*, store::ModuleRecord};
use wasm_bindgen::prelude::*;

use crate::{
    Captcha,
    captcha_model::{CLASSES, CaptchaModel, LENGTH, create_input_tensor, decode_answer},
    generate,
};

#[wasm_bindgen]
pub struct GeneratedCaptcha {
    captcha: Captcha,
}

#[wasm_bindgen]
impl GeneratedCaptcha {
    #[wasm_bindgen(constructor)]
    pub fn new(random: &[u8]) -> Result<GeneratedCaptcha, JsValue> {
        let captcha = generate(&mut Cursor::new(random))
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        Ok(Self { captcha })
    }
}

#[wasm_bindgen]
pub struct Solver {
    model: CaptchaModel,
    device: Device,
}

#[wasm_bindgen]
impl Solver {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Solver, JsValue> {
        let device = Device::flex();
        let bytes = include_bytes!("../model/weights.bpk");
        let record = ModuleRecord::from_bytes(burn::tensor::Bytes::from_bytes_vec(bytes.to_vec()))
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let model = CaptchaModel::new(&device).load_record(record);
        Ok(Self { model, device })
    }

    pub fn solve(&self, generated: &GeneratedCaptcha) -> Result<Attempt, JsValue> {
        let captcha = &generated.captcha;
        let data = self
            .model
            .forward(create_input_tensor(
                std::slice::from_ref(captcha),
                &self.device,
            ))
            .reshape([LENGTH, CLASSES])
            .argmax(1)
            .try_into_data()
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let indices = data
            .try_to_vec::<i32>()
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let prediction = decode_answer(&indices).map_err(JsValue::from_str)?;
        Ok(Attempt {
            pixels: captcha.pixels.to_vec(),
            answer: captcha.answer.clone(),
            prediction,
        })
    }
}

#[wasm_bindgen]
pub struct Attempt {
    pixels: Vec<u8>,
    answer: String,
    prediction: String,
}

#[wasm_bindgen]
impl Attempt {
    #[wasm_bindgen(getter)]
    pub fn pixels(&self) -> Vec<u8> {
        self.pixels.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn answer(&self) -> String {
        self.answer.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn prediction(&self) -> String {
        self.prediction.clone()
    }
}
