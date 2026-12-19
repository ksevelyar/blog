use std::{error::Error, fs, io::Cursor, path::Path};

use burn::{
    module::Module,
    nn::loss::CrossEntropyLoss,
    optim::{AdamConfig, GradientsParams},
    prelude::*,
    store::ModuleRecord,
};
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use visual_captcha_solver::{
    SYMBOLS, Symbol, generate_symbol,
    model::{SymbolModel, prepare_batch},
};

#[derive(Deserialize, Serialize)]
struct Settings {
    training_per_symbol: usize,
    validation_per_symbol: usize,
    test_per_symbol: usize,
    training_seed: u64,
    validation_seed: u64,
    test_seed: u64,
    model_seed: u64,
    epochs: usize,
    batch_size: usize,
    learning_rate: f64,
}

#[derive(Clone, Serialize)]
struct SymbolMetrics {
    symbol: char,
    correct: u32,
    samples: u32,
    accuracy: f64,
}

#[derive(Serialize)]
struct EpochMetrics {
    epoch: usize,
    loss: f64,
    validation: Vec<SymbolMetrics>,
}

fn examples(seed: u64, per_symbol: usize) -> Result<Vec<Symbol>, Box<dyn Error>> {
    let mut random = ChaCha8Rng::seed_from_u64(seed);
    let mut result = Vec::with_capacity(per_symbol * SYMBOLS.len());
    for _ in 0..per_symbol {
        for label in SYMBOLS.bytes() {
            result.push(example(label, &mut random)?);
        }
    }
    Ok(result)
}

fn example(label: u8, random: &mut ChaCha8Rng) -> Result<Symbol, Box<dyn Error>> {
    let mut bytes = [0; 608];
    random.fill_bytes(&mut bytes);
    Ok(generate_symbol(label, &mut Cursor::new(bytes))?)
}

fn evaluate(
    model: &SymbolModel,
    device: &Device,
    examples: &[Symbol],
    batch_size: usize,
) -> Result<Vec<SymbolMetrics>, Box<dyn Error>> {
    let mut counts = vec![(0_u32, 0_u32); SYMBOLS.len()];
    for batch in examples.chunks(batch_size) {
        let predictions = model
            .forward(prepare_batch(batch, device))
            .argmax(1)
            .try_into_data()?
            .try_to_vec::<i32>()?;
        for (sample, prediction) in batch.iter().zip(predictions) {
            let index = SYMBOLS
                .bytes()
                .position(|label| label == sample.label)
                .ok_or("unknown label")?;
            counts[index].1 += 1;
            counts[index].0 += u32::from(usize::try_from(prediction)? == index);
        }
    }
    Ok(SYMBOLS
        .chars()
        .zip(counts)
        .map(|(symbol, (correct, samples))| SymbolMetrics {
            symbol,
            correct,
            samples,
            accuracy: 100.0 * f64::from(correct) / f64::from(samples),
        })
        .collect())
}

fn validate(settings: &Settings) -> Result<(), Box<dyn Error>> {
    if settings.training_per_symbol == 0
        || settings.validation_per_symbol == 0
        || settings.test_per_symbol == 0
        || settings.epochs == 0
        || settings.batch_size == 0
        || !settings.learning_rate.is_finite()
        || settings.learning_rate <= 0.0
        || settings.training_seed == settings.validation_seed
        || settings.training_seed == settings.test_seed
        || settings.validation_seed == settings.test_seed
    {
        return Err(
            "invalid settings: sizes and learning rate must be positive and dataset seeds distinct"
                .into(),
        );
    }
    Ok(())
}

fn train(settings: &Settings, output: &Path) -> Result<(), Box<dyn Error>> {
    validate(settings)?;
    fs::create_dir_all(output)?;
    let validation = examples(settings.validation_seed, settings.validation_per_symbol)?;
    let device = Device::default();
    println!("device: {device:?}");
    device.seed(settings.model_seed);
    let training_device = device.clone().autodiff();
    let mut model = SymbolModel::new(&training_device);
    let mut optimizer = AdamConfig::new().init();
    let loss_function = CrossEntropyLoss::new(None, &training_device);
    let mut random = ChaCha8Rng::seed_from_u64(settings.training_seed);
    let mut metrics = Vec::new();
    let mut best = (0_u32, 0_u32);
    for epoch in 1..=settings.epochs {
        let count = settings.training_per_symbol * SYMBOLS.len();
        let mut total_loss = 0.0;
        for start in (0..count).step_by(settings.batch_size) {
            let end = (start + settings.batch_size).min(count);
            let batch: Vec<_> = (start..end)
                .map(|index| example(SYMBOLS.as_bytes()[index % SYMBOLS.len()], &mut random))
                .collect::<Result<_, _>>()?;
            let targets: Vec<i64> = (start..end)
                .map(|index| i64::try_from(index % SYMBOLS.len()).expect("alphabet fits in i64"))
                .collect();
            let targets = Tensor::<1, Int>::from_data(
                TensorData::new(targets, [batch.len()]),
                &training_device,
            );
            let scores = model.forward(prepare_batch(&batch, &training_device));
            let loss = loss_function.forward(scores, targets);
            total_loss += f64::from(loss.clone().detach().try_into_scalar::<f32>()?)
                * f64::from(u32::try_from(batch.len())?);
            let gradients = GradientsParams::from_grads(loss.backward(), &model);
            model = optimizer.step(settings.learning_rate, model, gradients);
        }
        let validation = evaluate(&model.valid(), &device, &validation, settings.batch_size)?;
        let minimum = validation
            .iter()
            .map(|value| value.correct)
            .min()
            .ok_or("empty alphabet")?;
        let total: u32 = validation.iter().map(|value| value.correct).sum();
        println!(
            "epoch {epoch}: loss {:.4}, minimum validation {:.2}%",
            total_loss / f64::from(u32::try_from(count)?),
            100.0 * f64::from(minimum) / f64::from(u32::try_from(settings.validation_per_symbol)?)
        );
        for value in &validation {
            println!(
                "{}: {}/{} ({:.2}%)",
                value.symbol, value.correct, value.samples, value.accuracy
            );
        }
        if epoch == 1 || (minimum, total) > best {
            best = (minimum, total);
            model
                .valid()
                .into_record()
                .save(output.join("weights.bpk"))?;
        }
        metrics.push(EpochMetrics {
            epoch,
            loss: total_loss / f64::from(u32::try_from(count)?),
            validation,
        });
        fs::write(
            output.join("results.json"),
            serde_json::to_string_pretty(&metrics)?,
        )?;
        fs::write(
            output.join("settings.json"),
            serde_json::to_string_pretty(settings)?,
        )?;
    }
    Ok(())
}

fn test(output: &Path) -> Result<(), Box<dyn Error>> {
    let settings: Settings = serde_json::from_slice(&fs::read(output.join("settings.json"))?)?;
    validate(&settings)?;
    let device = Device::default();
    let model =
        SymbolModel::new(&device).load_record(ModuleRecord::load(output.join("weights.bpk"))?);
    let test = examples(settings.test_seed, settings.test_per_symbol)?;
    let results = evaluate(&model, &device, &test, settings.batch_size)?;
    for value in &results {
        println!(
            "{}: {}/{} ({:.2}%)",
            value.symbol, value.correct, value.samples, value.accuracy
        );
    }
    println!(
        "all symbols above 90%: {}",
        results
            .iter()
            .all(|value| value.correct * 10 > value.samples * 9)
    );
    fs::write(
        output.join("test.json"),
        serde_json::to_string_pretty(&results)?,
    )?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [command, settings, output] if command == "train" => {
            let settings: Settings = serde_json::from_slice(&fs::read(settings)?)?;
            train(&settings, Path::new(output))
        }
        [command, output] if command == "test" => test(Path::new(output)),
        _ => Err("usage: training train <settings.json> <output> | training test <output>".into()),
    }
}
