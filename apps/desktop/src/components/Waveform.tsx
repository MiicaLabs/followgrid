import { createEffect } from "solid-js";

const BAR = 3;
const STEP = BAR + 2;

interface WaveformProps {
  /** Peaks from 0 to 1, oldest first. */
  mic: number[];
  system: number[];
}

/** My voice above the centre line, system audio below it; the newest level is on the right. */
export function Waveform(props: WaveformProps) {
  let canvas: HTMLCanvasElement | undefined;

  const draw = ([mic, system]: [number[], number[]]) => {
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    const { width, height } = canvas.getBoundingClientRect();
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.clearRect(0, 0, width, height);

    const style = getComputedStyle(canvas);
    const mid = height / 2;
    const count = Math.floor(width / STEP);
    const lane = (values: number[], color: string, up: boolean) => {
      // Missing history is drawn as silence so the line is always full width.
      const shown = [...Array<number>(Math.max(0, count - values.length)).fill(0), ...values.slice(-count)];
      ctx.fillStyle = color;
      shown.forEach((value, i) => {
        const h = Math.max(1.5, Math.min(1, value) * (mid - 2));
        ctx.globalAlpha = 0.3 + 0.7 * (i / count);
        ctx.fillRect(i * STEP, up ? mid - 1 - h : mid + 1, BAR, h);
      });
      ctx.globalAlpha = 1;
    };
    lane(mic, style.getPropertyValue("--color-violet-spark"), true);
    lane(system, style.getPropertyValue("--color-ember-orange"), false);
  };

  createEffect(() => [props.mic, props.system] as [number[], number[]], draw);

  return <canvas class="waveform" ref={(element) => (canvas = element)} aria-hidden="true" />;
}
