import { createEffect } from "solid-js";

const BAR = 3;
const STEP = BAR + 2;
/** Peaks below this read as silence. */
const SILENCE = 0.02;

interface WaveformProps {
  /** Peaks from 0 to 1, oldest first. */
  mic: number[];
  system: number[];
  /** The meeting is stopped or paused: draw the bars at reduced strength. */
  dimmed?: boolean;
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
    // A hairline stands for silence; bars are drawn only where there is sound.
    ctx.fillStyle = style.getPropertyValue("--color-border-strong");
    ctx.fillRect(0, mid - 0.5, width, 1);
    const lane = (values: number[], color: string, up: boolean) => {
      const shown = [...Array<number>(Math.max(0, count - values.length)).fill(0), ...values.slice(-count)];
      ctx.fillStyle = color;
      shown.forEach((value, i) => {
        if (value < SILENCE) return;
        const h = Math.max(2, Math.min(1, value) * (mid - 2));
        ctx.globalAlpha = 0.3 + 0.7 * (i / count);
        ctx.fillRect(i * STEP, up ? mid - 1 - h : mid + 1, BAR, h);
      });
      ctx.globalAlpha = 1;
    };
    lane(mic, style.getPropertyValue("--color-audio-me"), true);
    lane(system, style.getPropertyValue("--color-audio-system"), false);
  };

  createEffect(() => [props.mic, props.system] as [number[], number[]], draw);

  return <canvas class="waveform" data-dimmed={props.dimmed ? "" : undefined} ref={(element) => (canvas = element)} aria-hidden="true" />;
}
