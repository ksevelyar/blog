import initialize, { GeneratedCaptcha, Solver } from "./captcha.js"

try {
  await initialize()
  const solver = new Solver()
  self.postMessage({ ready: true })
  self.onmessage = () => {
    let captcha
    let attempt
    try {
      const random = crypto.getRandomValues(new Uint8Array(607))
      captcha = new GeneratedCaptcha(random)
      const started = performance.now()
      attempt = solver.solve(captcha)
      const duration = performance.now() - started
      self.postMessage({
        pixels: attempt.pixels,
        answer: attempt.answer,
        prediction: attempt.prediction,
        duration,
      })
    } catch (error) {
      self.postMessage({ error: String(error) })
    } finally {
      attempt?.free()
      captcha?.free()
    }
  }
} catch (error) {
  self.postMessage({ error: String(error) })
}
