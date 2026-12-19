use std::{error::Error, fs, io::Cursor, path::Path};

use burn::{
    module::Module,
    nn::{
        Linear, LinearConfig, Relu,
        conv::{Conv2d, Conv2dConfig},
        loss::CrossEntropyLoss,
        pool::{AdaptiveAvgPool2d, AdaptiveAvgPool2dConfig},
    },
    optim::{AdamConfig, GradientsParams, ModuleOptimizer},
    prelude::*,
    store::ModuleRecord,
};
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use visual_captcha_solver::{Captcha, HEIGHT, SYMBOLS, WIDTH, generate};

const LENGTH: usize = 5;
const CLASSES: usize = SYMBOLS.len();

#[derive(Module, Debug)]
struct WholeModel {
    first: Conv2d,
    second: Conv2d,
    third: Conv2d,
    pool: AdaptiveAvgPool2d,
    hidden: Linear,
    output: Linear,
    activation: Relu,
}

impl WholeModel {
    fn new(device: &Device) -> Self {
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

    fn forward(&self, images: Tensor<4>) -> Tensor<3> {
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

#[derive(Deserialize, Serialize)]
struct Settings {
    training_samples: u32,
    validation_samples: u32,
    test_samples: u32,
    training_seed: u64,
    validation_seed: u64,
    test_seed: u64,
    model_seed: u64,
    epochs: u32,
    batch_size: usize,
    learning_rate: f64,
    fixed_training_samples: bool,
}

#[derive(Serialize)]
struct SymbolMetrics {
    symbol: char,
    samples: u32,
    correct: u32,
    predicted: u32,
    position_samples: [u32; LENGTH],
    position_correct: [u32; LENGTH],
}

#[derive(Deserialize, Serialize)]
struct TrainingState {
    epoch: u32,
    random_word_position: String,
}

#[derive(Serialize)]
struct Confusion {
    expected: char,
    predicted: char,
    count: u32,
}

#[derive(Serialize)]
struct Evaluation {
    samples: u32,
    solved: u32,
    correct_characters: u32,
    position_correct: [u32; LENGTH],
    correct_per_answer: [u32; LENGTH + 1],
    always_a_correct: u32,
    symbols: Vec<SymbolMetrics>,
    confusions: Vec<Confusion>,
}

fn sample(random: &mut ChaCha8Rng) -> Result<Captcha, Box<dyn Error>> {
    let mut bytes = [0; 607];
    random.fill_bytes(&mut bytes);
    Ok(generate(&mut Cursor::new(bytes))?)
}

fn dataset(seed: u64, count: u32) -> Result<Vec<Captcha>, Box<dyn Error>> {
    let mut random = ChaCha8Rng::seed_from_u64(seed);
    (0..count).map(|_| sample(&mut random)).collect()
}

fn images(samples: &[Captcha], device: &Device) -> Tensor<4> {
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

fn targets(samples: &[Captcha], device: &Device) -> Result<Tensor<1, Int>, Box<dyn Error>> {
    let indices: Vec<i64> = samples
        .iter()
        .flat_map(|sample| sample.answer.bytes())
        .map(|symbol| {
            let index = SYMBOLS
                .bytes()
                .position(|candidate| candidate == symbol)
                .ok_or("unknown generated symbol")?;
            Ok(i64::try_from(index)?)
        })
        .collect::<Result<_, Box<dyn Error>>>()?;
    Ok(Tensor::from_data(
        TensorData::new(indices, [samples.len() * LENGTH]),
        device,
    ))
}

fn summarize(answers: &[(String, String)]) -> Result<Evaluation, Box<dyn Error>> {
    let mut position_correct = [0; LENGTH];
    let mut correct_per_answer = [0; LENGTH + 1];
    let mut counts = vec![(0_u32, 0_u32, 0_u32); CLASSES];
    let mut position_samples = vec![[0_u32; LENGTH]; CLASSES];
    let mut position_correct_by_symbol = vec![[0_u32; LENGTH]; CLASSES];
    let mut confusions = vec![vec![0_u32; CLASSES]; CLASSES];
    let mut always_a_correct = 0;
    for (answer, prediction) in answers {
        if answer.len() != LENGTH || prediction.len() != LENGTH {
            return Err("answers and predictions must contain five symbols".into());
        }
        let mut correct = 0;
        for (position, (expected, predicted)) in answer.bytes().zip(prediction.bytes()).enumerate()
        {
            let expected_index = SYMBOLS
                .bytes()
                .position(|symbol| symbol == expected)
                .ok_or("unknown answer")?;
            let predicted_index = SYMBOLS
                .bytes()
                .position(|symbol| symbol == predicted)
                .ok_or("unknown prediction")?;
            counts[expected_index].0 += 1;
            position_samples[expected_index][position] += 1;
            counts[predicted_index].2 += 1;
            always_a_correct += u32::from(expected == b'a');
            if expected == predicted {
                counts[expected_index].1 += 1;
                position_correct_by_symbol[expected_index][position] += 1;
                position_correct[position] += 1;
                correct += 1;
            } else {
                confusions[expected_index][predicted_index] += 1;
            }
        }
        correct_per_answer[correct] += 1;
    }
    let mut errors = Vec::new();
    for (expected, row) in confusions.iter().enumerate() {
        for (predicted, count) in row.iter().enumerate() {
            if *count > 0 {
                errors.push(Confusion {
                    expected: char::from(SYMBOLS.as_bytes()[expected]),
                    predicted: char::from(SYMBOLS.as_bytes()[predicted]),
                    count: *count,
                });
            }
        }
    }
    errors.sort_by_key(|error| std::cmp::Reverse(error.count));
    let symbols = SYMBOLS
        .chars()
        .zip(counts)
        .zip(position_samples)
        .zip(position_correct_by_symbol)
        .map(
            |(((symbol, (samples, correct, predicted)), position_samples), position_correct)| {
                SymbolMetrics {
                    symbol,
                    samples,
                    correct,
                    predicted,
                    position_samples,
                    position_correct,
                }
            },
        )
        .collect();
    Ok(Evaluation {
        samples: u32::try_from(answers.len())?,
        solved: correct_per_answer[LENGTH],
        correct_characters: position_correct.iter().sum(),
        position_correct,
        correct_per_answer,
        always_a_correct,
        symbols,
        confusions: errors,
    })
}

fn evaluate(
    model: &WholeModel,
    device: &Device,
    samples: &[Captcha],
    batch_size: usize,
) -> Result<Evaluation, Box<dyn Error>> {
    let mut answers = Vec::with_capacity(samples.len());
    for batch in samples.chunks(batch_size) {
        let scores = model
            .forward(images(batch, device))
            .reshape([batch.len() * LENGTH, CLASSES]);
        let indices = scores.argmax(1).try_into_data()?.try_to_vec::<i32>()?;
        for (sample, indices) in batch.iter().zip(indices.as_chunks::<LENGTH>().0) {
            let mut prediction = String::new();
            for index in indices {
                prediction.push(char::from(
                    *SYMBOLS
                        .as_bytes()
                        .get(usize::try_from(*index)?)
                        .ok_or("invalid model prediction")?,
                ));
            }
            answers.push((sample.answer.clone(), prediction));
        }
    }
    summarize(&answers)
}

fn validate(settings: &Settings) -> Result<(), Box<dyn Error>> {
    if settings.training_samples == 0
        || settings.validation_samples == 0
        || settings.test_samples == 0
        || settings.epochs == 0
        || settings.batch_size == 0
        || !settings.learning_rate.is_finite()
        || settings.learning_rate <= 0.0
        || settings.training_seed == settings.validation_seed
        || settings.training_seed == settings.test_seed
        || settings.validation_seed == settings.test_seed
    {
        return Err("sizes and learning rate must be positive and dataset seeds distinct".into());
    }
    Ok(())
}

fn save_checkpoint(
    output: &Path,
    model: WholeModel,
    optimizer: &ModuleOptimizer,
    epoch: u32,
    random: &ChaCha8Rng,
) -> Result<(), Box<dyn Error>> {
    model.into_record().save(output.join("weights.bpk"))?;
    optimizer.save(output.join("optimizer.bpk"))?;
    fs::write(
        output.join("training-state.json"),
        serde_json::to_string_pretty(&TrainingState {
            epoch,
            random_word_position: random.get_word_pos().to_string(),
        })?,
    )?;
    Ok(())
}

fn train_epoch(
    settings: &Settings,
    mut model: WholeModel,
    optimizer: &mut ModuleOptimizer,
    random: &mut ChaCha8Rng,
    device: &Device,
) -> Result<(WholeModel, f64), Box<dyn Error>> {
    let loss_function = CrossEntropyLoss::new(None, device);
    let mut total_loss = 0.0;
    let mut remaining = settings.training_samples;
    while remaining > 0 {
        let count = remaining.min(u32::try_from(settings.batch_size)?);
        let batch: Vec<_> = (0..count)
            .map(|_| sample(random))
            .collect::<Result<_, _>>()?;
        let scores = model
            .forward(images(&batch, device))
            .reshape([batch.len() * LENGTH, CLASSES]);
        let loss = loss_function.forward(scores, targets(&batch, device)?);
        total_loss += f64::from(loss.clone().detach().try_into_scalar::<f32>()?) * f64::from(count);
        let gradients = GradientsParams::from_grads(loss.backward(), &model);
        model = optimizer.step(settings.learning_rate, model, gradients);
        remaining -= count;
    }
    Ok((model, total_loss / f64::from(settings.training_samples)))
}

fn resume_state(settings: &Settings, previous: &Path) -> Result<TrainingState, Box<dyn Error>> {
    let saved: Settings = serde_json::from_slice(&fs::read(previous.join("settings.json"))?)?;
    let state: TrainingState =
        serde_json::from_slice(&fs::read(previous.join("training-state.json"))?)?;
    if settings.training_samples != saved.training_samples
        || settings.validation_samples != saved.validation_samples
        || settings.training_seed != saved.training_seed
        || settings.validation_seed != saved.validation_seed
        || settings.model_seed != saved.model_seed
        || settings.batch_size != saved.batch_size
        || settings.learning_rate.to_bits() != saved.learning_rate.to_bits()
        || settings.fixed_training_samples != saved.fixed_training_samples
        || settings.test_seed == saved.test_seed
        || settings.epochs <= state.epoch
    {
        return Err("resume requires the same training and validation settings, a new test seed, and a later final epoch".into());
    }
    Ok(state)
}

fn train(settings: &Settings, output: &Path, resume: Option<&Path>) -> Result<(), Box<dyn Error>> {
    validate(settings)?;
    fs::create_dir(output)?;
    fs::write(
        output.join("settings.json"),
        serde_json::to_string_pretty(settings)?,
    )?;
    let validation = dataset(settings.validation_seed, settings.validation_samples)?;
    let device = Device::default();
    println!("device: {device:?}");
    device.seed(settings.model_seed);
    let training_device = device.clone().autodiff();
    let mut model = WholeModel::new(&training_device);
    println!("parameters: {}", model.num_params());
    let mut optimizer = AdamConfig::new().init();
    let mut random = ChaCha8Rng::seed_from_u64(settings.training_seed);
    let mut best = (0_u32, 0_u32);
    let mut start_epoch = 0;
    if let Some(previous) = resume {
        let state = resume_state(settings, previous)?;
        model = model.load_record(ModuleRecord::load(previous.join("weights.bpk"))?);
        optimizer = optimizer.load(previous.join("optimizer.bpk"))?;
        random.set_word_pos(state.random_word_position.parse()?);
        start_epoch = state.epoch;
        let evaluation = evaluate(&model.valid(), &device, &validation, settings.batch_size)?;
        best = (evaluation.solved, evaluation.correct_characters);
        for file in ["weights.bpk", "optimizer.bpk", "training-state.json"] {
            fs::copy(previous.join(file), output.join(file))?;
        }
    }
    for epoch in start_epoch + 1..=settings.epochs {
        if settings.fixed_training_samples {
            random = ChaCha8Rng::seed_from_u64(settings.training_seed);
        }
        let (trained, loss) = train_epoch(
            settings,
            model,
            &mut optimizer,
            &mut random,
            &training_device,
        )?;
        model = trained;
        let valid_model = model.valid();
        let evaluation = evaluate(&valid_model, &device, &validation, settings.batch_size)?;
        let rank = (evaluation.solved, evaluation.correct_characters);
        println!(
            "epoch {epoch}: loss {:.8}; validation {}/{} answers, {}/{} characters; positions {:?}",
            loss,
            evaluation.solved,
            evaluation.samples,
            evaluation.correct_characters,
            evaluation.samples * u32::try_from(LENGTH)?,
            evaluation.position_correct
        );
        if epoch == 1 || rank > best {
            best = rank;
            save_checkpoint(output, valid_model, &optimizer, epoch, &random)?;
            println!("{}", serde_json::to_string(&evaluation)?);
        }
    }
    Ok(())
}

fn test(output: &Path) -> Result<(), Box<dyn Error>> {
    let settings: Settings = serde_json::from_slice(&fs::read(output.join("settings.json"))?)?;
    validate(&settings)?;
    let device = Device::default();
    let model =
        WholeModel::new(&device).load_record(ModuleRecord::load(output.join("weights.bpk"))?);
    let samples = dataset(settings.test_seed, settings.test_samples)?;
    let result = evaluate(&model, &device, &samples, settings.batch_size)?;
    println!(
        "test: {}/{} answers; {}/{} characters; position counts {:?}",
        result.solved,
        result.samples,
        result.correct_characters,
        result.samples * u32::try_from(LENGTH)?,
        result.position_correct
    );
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [command, settings, output] if command == "train" => {
            let settings: Settings = serde_json::from_slice(&fs::read(settings)?)?;
            train(&settings, Path::new(output), None)
        }
        [command, previous, settings, output] if command == "resume" => {
            let settings: Settings = serde_json::from_slice(&fs::read(settings)?)?;
            train(&settings, Path::new(output), Some(Path::new(previous)))
        }
        [command, output] if command == "test" => test(Path::new(output)),
        _ => Err("usage: whole_training train <settings.json> <new-output> | whole_training resume <previous-output> <settings.json> <new-output> | whole_training test <output>".into()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{WholeModel, images, summarize};
    use burn::{module::Module, prelude::*, store::ModuleRecord};
    use visual_captcha_solver::{Captcha, HEIGHT, WIDTH};

    #[test]
    fn preprocessor_normalizes_a_complete_image() {
        let mut pixels = [255; WIDTH * HEIGHT];
        pixels[..3].copy_from_slice(&[0, 128, 255]);
        let sample = Captcha {
            pixels,
            answer: "abcda".to_owned(),
        };
        let tensor = images(&[sample], &Device::flex());
        assert_eq!(tensor.dims(), [1, 1, HEIGHT, WIDTH]);
        let values = tensor.into_data().try_to_vec::<f32>().unwrap();
        assert_eq!(&values[..3], &[1.0, 1.0 - 128.0 / 255.0, 0.0]);
    }

    #[test]
    fn evaluator_counts_answers_and_positions() {
        let answers = [
            ("abcda", "abcda"),
            ("fhhia", "fhhia"),
            ("abcda", "abcdb"),
            ("fhhia", "abcda"),
        ]
        .map(|(answer, prediction)| (answer.to_owned(), prediction.to_owned()));
        let metrics = summarize(&answers).unwrap();
        assert_eq!(metrics.samples, 4);
        assert_eq!(metrics.solved, 2);
        assert_eq!(metrics.correct_characters, 15);
        assert_eq!(metrics.position_correct, [3; 5]);
        assert_eq!(metrics.correct_per_answer, [0, 1, 0, 0, 1, 2]);
        let a = metrics
            .symbols
            .iter()
            .find(|symbol| symbol.symbol == 'a')
            .unwrap();
        assert_eq!(a.position_samples, [2, 0, 0, 0, 4]);
        assert_eq!(a.position_correct, [2, 0, 0, 0, 3]);
    }

    #[test]
    fn saved_model_produces_the_same_scores() {
        let device = Device::flex();
        let sample = Captcha {
            pixels: [255; WIDTH * HEIGHT],
            answer: "abcda".to_owned(),
        };
        let model = WholeModel::new(&device);
        let expected = model
            .forward(images(&[sample], &device))
            .into_data()
            .try_to_vec::<f32>()
            .unwrap();
        let path = std::env::temp_dir().join(format!("whole-model-{}.bpk", std::process::id()));
        model.into_record().save(&path).unwrap();
        let model = WholeModel::new(&device).load_record(ModuleRecord::load(&path).unwrap());
        let sample = Captcha {
            pixels: [255; WIDTH * HEIGHT],
            answer: "abcda".to_owned(),
        };
        let actual = model
            .forward(images(&[sample], &device))
            .into_data()
            .try_to_vec::<f32>()
            .unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(expected.len(), 5 * visual_captcha_solver::SYMBOLS.len());
        assert!(
            expected
                .iter()
                .zip(actual)
                .all(|(expected, actual)| (expected - actual).abs() <= 0.000_001)
        );
    }
}
