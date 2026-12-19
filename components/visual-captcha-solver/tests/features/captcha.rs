use std::io::Cursor;

use visual_captcha_solver::{HEIGHT, SYMBOL_WIDTH, SYMBOLS, WIDTH, generate, generate_symbol};

pub(super) fn fixture() -> Cursor<Vec<u8>> {
    let mut bytes = vec![0; 5 + 200 + 400 + 2];
    bytes[..5].copy_from_slice(&[0, 1, 2, 3, 4]);
    Cursor::new(bytes)
}

#[test]
fn captcha_generator_renders_an_image_and_a_five_character_answer() {
    let captcha = generate(&mut fixture()).expect("the fixture supplies enough random data");

    assert_eq!(WIDTH, 200);
    assert_eq!(HEIGHT, 70);
    assert_eq!(captcha.pixels.len(), 200 * 70);
    assert!(captcha.pixels.contains(&255));
    assert!(captcha.pixels.iter().any(|pixel| *pixel != 255));
    assert_eq!(captcha.answer, "abcda");
    let mut generated_symbols = Vec::new();
    for value in 0..=u8::MAX {
        let mut bytes = vec![0; 607];
        bytes[0] = value;
        let captcha = generate(&mut Cursor::new(bytes)).expect("random fixture is complete");
        generated_symbols.push(captcha.answer.as_bytes()[0]);
    }
    generated_symbols.sort_unstable();
    generated_symbols.dedup();
    assert_eq!(generated_symbols, SYMBOLS.as_bytes());
}

#[test]
fn captcha_generator_repeats_its_output_for_the_same_input() {
    let first = generate(&mut fixture()).expect("the fixture supplies enough random data");
    let second = generate(&mut fixture()).expect("the fixture supplies enough random data");

    assert_eq!(first.answer, "abcda");
    assert_eq!(second.answer, "abcda");
    assert_eq!(first.pixels, second.pixels);

    let isolated = generate_symbol(b'a', &mut Cursor::new([0; 608]))
        .expect("the isolated fixture supplies enough random data");
    let repeated = generate_symbol(b'a', &mut Cursor::new([0; 608]))
        .expect("the isolated fixture supplies enough random data");
    assert_eq!(isolated.label, b'a');
    assert_eq!(isolated.pixels.len(), HEIGHT * SYMBOL_WIDTH);
    assert!(isolated.pixels.contains(&255));
    assert!(isolated.pixels.contains(&0));
    assert_eq!(isolated.pixels, repeated.pixels);
}
