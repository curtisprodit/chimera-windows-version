/**
 * The plugin's page at no more than `fps` frames a second, whatever the screen's refresh rate.
 *
 * Every canvas, the 3D head and the loop that fetches the voice's telemetry run on
 * requestAnimationFrame, which fires once per refresh: 60 times a second on most screens, but 144
 * to 360 on gaming laptops. There the editor drew and polled up to six times as often as on a Mac
 * for no visible gain (telemetry comes at 60 Hz), and in FL Studio on a 2021 Alienware it took more
 * of the CPU than the voice, enough to throttle the processor that runs the voice.
 *
 * Wrapping window.requestAnimationFrame catches every loop, three.js's included: callbacks wait for
 * the first refresh at or after the next frame's due time, then all run together with that
 * refresh's timestamp, as real ones do. Due times step by 1/fps, not from when the last frame
 * ran, so a rate the screen doesn't divide evenly still averages out (24 on 60 Hz alternates two
 * and three refreshes, not three every time, which would be 20).
 */
export function capFrameRate(fps: number, w: Pick<Window, "requestAnimationFrame" | "cancelAnimationFrame"> = window): void {
  const realRequest = w.requestAnimationFrame.bind(w);
  const realCancel = w.cancelAnimationFrame.bind(w);
  const every = 1000 / fps;
  // a refresh a little early still counts (refreshes jitter)
  const early = 2;
  let queued = new Map<number, FrameRequestCallback>();
  let nextId = 1;
  let nextFrame = -Infinity;
  let pending = 0;

  const tick = (now: number) => {
    pending = 0;
    if (now < nextFrame - early) {
      pending = realRequest(tick);
      return;
    }
    // after a pause (nothing queued, or a hidden page), start again from now, not catch up
    nextFrame = now - nextFrame > every ? now + every : nextFrame + every;
    const due = queued;
    queued = new Map();
    for (const callback of due.values()) {
      try {
        callback(now);
      } catch (e) {
        // as the browser does: one failing callback doesn't stop the others
        setTimeout(() => {
          throw e;
        });
      }
    }
  };

  w.requestAnimationFrame = (callback: FrameRequestCallback): number => {
    const id = nextId++;
    queued.set(id, callback);
    if (!pending) pending = realRequest(tick);
    return id;
  };
  w.cancelAnimationFrame = (id: number): void => {
    queued.delete(id);
    if (queued.size === 0 && pending) {
      realCancel(pending);
      pending = 0;
    }
  };
}
