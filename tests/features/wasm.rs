use std::fs;

use super::support::TemporarySite;

#[test]
fn builds_and_embeds_captcha_wasm_artifacts() {
    let temporary_site = TemporarySite::create("wasm-component");
    temporary_site.write_post(
        "2026-captcha.md",
        "---\ndate: Tue, 31 Mar 2026 14:30:00 +0300\n---\n\n# CAPTCHA\n\n{{< wasm-captcha >}}\n",
    );

    let generation_output = temporary_site.run_generator();
    assert!(
        generation_output.status.success(),
        "site generation failed: {}",
        String::from_utf8_lossy(&generation_output.stderr)
    );

    let generated_post = temporary_site.read_generated_file("captcha/index.html");
    assert!(generated_post.contains("<title>CAPTCHA</title>"));
    assert!(
        generated_post
            .contains("<span class=\"datetime heading__aside\">31.03.2026\u{00a0}14:30</span>")
    );
    assert!(generated_post.contains("<div class=captcha-solver></div>"));
    assert!(generated_post.contains("/assets/wasm/captcha/bootstrap.js"));
    for path in [
        "assets/wasm/captcha/captcha.js",
        "assets/wasm/captcha/bootstrap.js",
        "assets/wasm/captcha/worker.js",
    ] {
        assert!(temporary_site.generated_file_exists(path));
    }
    let worker = temporary_site.read_generated_file("assets/wasm/captcha/worker.js");
    let generation = worker.find("new GeneratedCaptcha(random)").unwrap();
    let timer = worker.find("const started = performance.now()").unwrap();
    let solve = worker.find("solver.solve(captcha)").unwrap();
    assert!(generation < timer && timer < solve);
    let bindings = temporary_site.read_generated_file("assets/wasm/captcha/captcha.js");
    assert!(bindings.contains("class GeneratedCaptcha"));
    let stylesheet = temporary_site.read_generated_file("assets/blog.css");
    assert!(stylesheet.contains(".captcha-solver__image"));
    assert!(stylesheet.contains("border-radius: 4px"));
    let captcha_wasm = fs::read(
        temporary_site
            .output
            .join("assets/wasm/captcha/captcha_bg.wasm"),
    )
    .expect("the CAPTCHA Wasm binary should be readable");
    assert!(captcha_wasm.starts_with(b"\0asm"));
}
