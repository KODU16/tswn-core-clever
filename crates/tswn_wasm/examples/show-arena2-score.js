import { parseScoreTestInput, scoreCheckpointHtml } from "./show-score-test.js?v=20261206-arena2-score";

const ARENA2_SCORE_CHECKPOINTS = [1000, 10000];

/** 2.0 只接受单队评分；多队名次统计仍走原版入口。 */
export function parseArena2ScoreInput(raw) {
  const parsed = parseScoreTestInput(raw);
  if (parsed && parsed.groups) throw new Error("2.0评分暂不支持多队名次统计，请只输入一队名字。");
  return parsed;
}

export function runArena2ScoreTest(api, { input, enhanced }, onCheckpoint) {
  if (typeof api.Arena2ScoreSession !== "function") throw new Error("当前 WASM 不支持2.0评分，请更新 WASM 或刷新页面。");
  const session = new api.Arena2ScoreSession(input, enhanced);
  const total = ARENA2_SCORE_CHECKPOINTS.at(-1);
  try {
    let completed = 0;
    for (const checkpoint of ARENA2_SCORE_CHECKPOINTS) {
      session.step(checkpoint - completed);
      const progress = session.progress();
      if (progress.completed !== checkpoint || progress.total !== total || progress.done !== (checkpoint === total)) {
        throw new Error("2.0评分进度与预期不符，请更新 WASM 或刷新页面。");
      }
      onCheckpoint(progress);
      completed = checkpoint;
    }
  } finally {
    session.free();
  }
}

export function startArena2ScoreWorker(input, { onCheckpoint, onError }, createWorker = () =>
  new Worker(new URL("./show-arena2-score-worker.js", import.meta.url), { type: "module" })) {
  const worker = createWorker();
  let stopped = false;
  function stop() {
    if (stopped) return;
    stopped = true;
    worker.terminate();
  }
  function fail(message) {
    if (stopped) return;
    stop();
    onError(message);
  }
  worker.onmessage = ({ data }) => {
    if (stopped) return;
    if (data.type === "error") {
      fail(data.message);
    } else if (data.type === "checkpoint") {
      if (data.progress.done) stop();
      onCheckpoint(data.progress);
    }
  };
  worker.onerror = event => fail(event.message || "后台计算异常");
  worker.onmessageerror = () => fail("无法读取后台评分结果。");
  try {
    worker.postMessage(input);
  } catch (error) {
    stop();
    throw error;
  }
  return stop;
}

export { scoreCheckpointHtml };
