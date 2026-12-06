import { runArena2ScoreTest } from "./show-arena2-score.js";
import { formatError } from "./show-utils.js";
import { ensureApi } from "./show-wasm.js";

self.onmessage = async ({ data }) => {
  self.onmessage = null;
  try {
    const info = { textContent: "" };
    const api = await ensureApi(info, info, info);
    runArena2ScoreTest(api, data, progress => self.postMessage({ type: "checkpoint", progress }));
  } catch (error) {
    self.postMessage({ type: "error", message: formatError(error) });
  }
};
