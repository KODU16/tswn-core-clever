import test from "node:test";
import assert from "node:assert/strict";

import { parseArena2ScoreInput, runArena2ScoreTest, startArena2ScoreWorker } from "../examples/show-arena2-score.js";

test("2.0评分只接受单队输入并保留普通/强化模式", () => {
  assert.equal(parseArena2ScoreInput("alpha\nbeta"), null);
  assert.deepEqual(parseArena2ScoreInput("!test!\nalpha"), { input: "alpha", enhanced: false, label: "普通评分" });
  assert.deepEqual(parseArena2ScoreInput("!test!\n!\nalpha\nalpha"), { input: "alpha\nalpha", enhanced: true, label: "强化单挑" });
  assert.throws(() => parseArena2ScoreInput("!test!\nalpha\n\nbeta"), /多队名次统计/);
});

test("2.0评分会话累计两个检查点并释放", () => {
  const steps = [];
  const checkpoints = [];
  let freed = 0;
  class Session {
    completed = 0;
    constructor(input, enhanced) {
      assert.equal(input, "alpha");
      assert.equal(enhanced, true);
    }
    step(count) {
      steps.push(count);
      this.completed += count;
    }
    progress() {
      return { completed: this.completed, total: 10000, done: this.completed === 10000 };
    }
    free() { freed++; }
  }
  runArena2ScoreTest({ Arena2ScoreSession: Session }, { input: "alpha", enhanced: true }, progress => checkpoints.push(progress.completed));
  assert.deepEqual(steps, [1000, 9000]);
  assert.deepEqual(checkpoints, [1000, 10000]);
  assert.equal(freed, 1);
});

test("2.0评分失败时释放 WASM 会话", () => {
  let freed = false;
  class FailingSession {
    step() { throw new Error("runtime failed"); }
    free() { freed = true; }
  }
  assert.throws(() => runArena2ScoreTest({ Arena2ScoreSession: FailingSession }, { input: "alpha" }, assert.fail), /runtime failed/);
  assert.equal(freed, true);
});

test("2.0评分 Worker 停止后丢弃迟到消息并在完成时终止", () => {
  const input = { input: "alpha", enhanced: false };
  for (const end of ["cancel", "done", "error"]) {
    const scores = [];
    const errors = [];
    let terminated = 0;
    const worker = {
      postMessage(value) { assert.deepEqual(value, input); },
      terminate() { terminated++; },
    };
    const stop = startArena2ScoreWorker(input, { onCheckpoint: progress => scores.push(progress), onError: message => errors.push(message) }, () => worker);
    const first = { completed: 1000, done: false };
    const final = { completed: 10000, done: true };
    worker.onmessage({ data: { type: "checkpoint", progress: first } });
    if (end === "cancel") stop();
    if (end === "done") worker.onmessage({ data: { type: "checkpoint", progress: final } });
    if (end === "error") worker.onerror({ message: "worker failed" });
    worker.onmessage({ data: { type: "checkpoint", progress: final } });
    worker.onerror({ message: "late error" });
    stop();
    assert.equal(terminated, 1);
    assert.deepEqual(scores, end === "done" ? [first, final] : [first]);
    assert.deepEqual(errors, end === "error" ? ["worker failed"] : []);
  }
});
