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
 * the first refresh at least one frame's time after the last frame that ran, and then all run
 * together with that refresh's timestamp, as real ones do.
 */
export function capFrameRate(fps: number, w: Pick<Window, "requestAnimationFrame" | "cancelAnimationFrame"> = window): void {
  const realRequest = w.requestAnimationFrame.bind(w);
  const realCancel = w.cancelAnimationFrame.bind(w);
  // a refresh a little early still counts, or 60 Hz screens would drop to 30 (refreshes jitter)
  const every = 1000 / fps - 2;
  let queued = new Map<number, FrameRequestCallback>();
  let nextId = 1;
  let last = -Infinity;
  let pending = 0;

  const tick = (now: number) => {
    pending = 0;
    if (now - last < every) {
      pending = realRequest(tick);
      return;
    }
    last = now;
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
