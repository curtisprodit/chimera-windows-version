import { expect, test } from "bun:test";
import { capFrameRate } from "../src/ui/frameCap.ts";

/** A fake screen refreshing at `hz`: requestAnimationFrame's callbacks run at each refresh. */
function screen(hz: number) {
  let waiting = new Map<number, FrameRequestCallback>();
  let id = 1;
  let now = 0;
  const w = {
    requestAnimationFrame: (cb: FrameRequestCallback) => {
      waiting.set(id, cb);
      return id++;
    },
    cancelAnimationFrame: (i: number) => void waiting.delete(i),
  };
  const run = (seconds: number) => {
    const end = now + seconds * 1000;
    while (now < end) {
      now += 1000 / hz;
      const due = waiting;
      waiting = new Map();
      for (const cb of due.values()) cb(now);
    }
  };
  return { w, run };
}

/** Frames a second a self-renewing loop gets, as every canvas and the telemetry poll have. */
function fps(hz: number, cap: number): number {
  const { w, run } = screen(hz);
  capFrameRate(cap, w);
  let frames = 0;
  const loop = () => {
    frames++;
    w.requestAnimationFrame(loop);
  };
  w.requestAnimationFrame(loop);
  run(10);
  // the fake clock adds up refreshes in floats, so ten seconds may hold one more
  return Math.round(frames / 10);
}

test("a high-refresh screen runs the page's loops at no more than 60 frames a second", () => {
  expect(fps(60, 60)).toBe(60);
  expect(fps(120, 60)).toBe(60);
  expect(fps(360, 60)).toBe(60);
  // 144 Hz has no refresh 16.7 ms on, so every third: 48
  expect(fps(144, 60)).toBe(48);
});

test("several loops share a frame, with its timestamp, and cancelling one leaves the others", () => {
  const { w, run } = screen(240);
  capFrameRate(60, w);
  const seen: number[][] = [[], [], []];
  const ids: number[] = [];
  const loop = (k: number) => (t: number) => {
    seen[k].push(t);
    ids[k] = w.requestAnimationFrame(loop(k));
  };
  for (const k of [0, 1, 2]) ids[k] = w.requestAnimationFrame(loop(k));
  run(0.5);
  expect(seen[0]).toEqual(seen[1]);
  expect(seen[1]).toEqual(seen[2]);
  w.cancelAnimationFrame(ids[1]);
  const before = seen[1].length;
  run(0.5);
  expect(seen[1].length).toBe(before);
  expect(seen[0].length).toBe(seen[2].length);
  expect(Math.abs(seen[0].length - 60)).toBeLessThanOrEqual(1);
});
