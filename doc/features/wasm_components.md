# WebAssembly components

## Requirements

* A post can include an interactive CAPTCHA component.

## Behavioural scenarios

### Builds and embeds CAPTCHA Wasm artifacts

1. Add a post titled `CAPTCHA`, dated `Tue, 31 Mar 2026 14:30:00 +0300`, containing the CAPTCHA shortcode.
2. Generate the site.
3. Check that the generated post includes its title, formatted date, CAPTCHA mount point, and component script.
4. Check that the CAPTCHA JavaScript and WebAssembly assets are published and that the WebAssembly binary has a valid header.
5. Check that the published styles round the CAPTCHA image corners and that the worker starts the solve timer after generating the CAPTCHA.
