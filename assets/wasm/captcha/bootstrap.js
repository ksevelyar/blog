document.querySelectorAll(".captcha-solver").forEach((container) => {
  const image = document.createElement("canvas");
  image.width = 200;
  image.height = 70;
  image.className = "captcha-solver__image";
  const status = document.createElement("div");
  status.className = "captcha-solver__status";
  status.textContent = "Loading model…";
  container.append(image, status);
  let iterations = 0;
  let solved = 0;
  const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" })
  worker.onerror = () => {
    status.textContent += " Unable to load the CAPTCHA model.";
    worker.terminate();
  }
  worker.onmessage = ({ data }) => {
    if (data.error) {
      status.textContent += ` CAPTCHA model error: ${data.error}`;
      worker.terminate();
      return;
    }
    if (data.ready) {
      worker.postMessage(null);
      return;
    }
    const context = image.getContext("2d");
    const pixels = context.createImageData(image.width, image.height);
    data.pixels.forEach((value, index) => {
      pixels.data[index * 4] = value;
      pixels.data[index * 4 + 1] = value;
      pixels.data[index * 4 + 2] = value;
      pixels.data[index * 4 + 3] = 255;
    });
    context.putImageData(pixels, 0, 0);
    iterations += 1;
    solved += Number(data.answer === data.prediction);
    status.textContent = `Iterations: ${iterations} Solved: ${((solved / iterations) * 100).toFixed(1)}% Last solution: ${data.duration.toFixed(0)} ms`;
    setTimeout(() => worker.postMessage(null), 1000);
  }
})
