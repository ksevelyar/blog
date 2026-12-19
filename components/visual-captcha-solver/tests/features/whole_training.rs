use std::{fs, path::Path, process::Command};

use serde_json::json;

fn run(arguments: &[&Path]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_whole_training"))
        .env("BURN_DEVICE", "flex")
        .args(arguments)
        .output()
        .expect("training process starts");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("training output is UTF-8")
}

#[test]
fn trainer_resumes_the_saved_model_optimizer_and_random_stream() {
    let root = std::env::temp_dir().join(format!("whole-training-resume-{}", std::process::id()));
    fs::create_dir(&root).expect("temporary directory is created");
    let mut settings = json!({
        "training_samples": 8,
        "validation_samples": 8,
        "test_samples": 8,
        "training_seed": 20001,
        "validation_seed": 20002,
        "test_seed": 20003,
        "model_seed": 42,
        "epochs": 1,
        "batch_size": 4,
        "learning_rate": 0.0005,
        "fixed_training_samples": false
    });
    let first_settings = root.join("first.json");
    fs::write(&first_settings, serde_json::to_vec(&settings).unwrap()).unwrap();
    let first = root.join("first");
    run(&[Path::new("train"), &first_settings, &first]);
    assert!(first.join("weights.bpk").is_file());
    assert!(first.join("optimizer.bpk").is_file());
    assert!(first.join("training-state.json").is_file());
    let mut files: Vec<_> = fs::read_dir(&first)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            "optimizer.bpk",
            "settings.json",
            "training-state.json",
            "weights.bpk"
        ]
    );

    settings["epochs"] = json!(2);
    let full_settings = root.join("full.json");
    fs::write(&full_settings, serde_json::to_vec(&settings).unwrap()).unwrap();
    let full = root.join("full");
    let full_output = run(&[Path::new("train"), &full_settings, &full]);

    settings["test_seed"] = json!(20004);
    let resume_settings = root.join("resume.json");
    fs::write(&resume_settings, serde_json::to_vec(&settings).unwrap()).unwrap();
    let resumed = root.join("resumed");
    let resumed_output = run(&[Path::new("resume"), &first, &resume_settings, &resumed]);

    let full_epoch = full_output
        .lines()
        .find(|line| line.starts_with("epoch 2:"));
    let resumed_epoch = resumed_output
        .lines()
        .find(|line| line.starts_with("epoch 2:"));
    assert!(full_epoch.is_some());
    assert_eq!(resumed_epoch, full_epoch);
    assert!(!resumed.join("results.json").exists());
    fs::remove_dir_all(root).unwrap();
}
