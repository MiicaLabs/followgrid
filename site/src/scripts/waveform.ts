// Live dual-stream waveform on canvas: "me" (microphone) and "others" (system audio).
import { gsap, whileVisible, prefersReducedMotion } from './motion.ts';

const cssVar = (name: string, fallback: string) =>
  getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;

/** Turn-taking simulation: one side speaks at a time, with pauses and short backchannels. */
function createConversation() {
  let speaker: 'me' | 'others' = 'others';
  let turnLeft = 1600;
  let phase = Math.random() * 10;

  return (dt: number) => {
    turnLeft -= dt;
    if (turnLeft <= 0) {
      speaker = speaker === 'me' ? 'others' : 'me';
      turnLeft = 1400 + Math.random() * 2800;
    }
    phase += dt / 95;
    const pause = Math.random() < 0.1;
    const envelope = Math.abs(Math.sin(phase) * Math.sin(phase * 0.37 + 1.3));
    const voice = pause ? 0.05 : (0.32 + 0.68 * envelope) * (0.7 + Math.random() * 0.3);
    const murmur = 0.03 + Math.random() * 0.05 + (Math.random() < 0.04 ? 0.22 : 0);
    return speaker === 'me' ? { me: voice, others: murmur } : { me: murmur, others: voice };
  };
}

interface WaveformOptions {
  /** mirror: "me" above a centre line, "others" below. rows: one lane per stream. */
  layout?: 'mirror' | 'rows';
  bar?: number;
  gap?: number;
  step?: number;
}

export function createWaveform(
  canvas: HTMLCanvasElement,
  { layout = 'mirror', bar = 3, gap = 2, step = 70 }: WaveformOptions = {},
) {
  const ctx = canvas.getContext('2d')!;
  const colors = {
    me: cssVar('--color-violet-spark', '#0447ff'),
    others: cssVar('--color-ember-orange', '#ff4704'),
  };
  const speak = createConversation();
  const live = !prefersReducedMotion();
  const level = { gain: live ? 0 : 1 };
  let width = 0;
  let height = 0;
  let elapsed = 0;
  let me: number[] = [];
  let others: number[] = [];

  const push = () => {
    const s = speak(step);
    me.push(s.me);
    others.push(s.others);
    me.shift();
    others.shift();
  };

  function resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const rect = canvas.getBoundingClientRect();
    width = rect.width;
    height = rect.height;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const count = Math.ceil(width / (bar + gap)) + 2;
    if (count !== me.length) {
      me = Array.from({ length: count }, () => 0.04);
      others = Array.from({ length: count }, () => 0.04);
      for (let i = 0; i < count; i++) push(); // pre-fill so the first frame already looks recorded
    }
    draw();
  }

  function lane(
    values: number[],
    color: string,
    baseline: number,
    maxHeight: number,
    align: 'up' | 'down' | 'center',
    offset: number,
  ) {
    const n = values.length;
    ctx.fillStyle = color;
    for (let i = 0; i < n; i++) {
      const x = i * (bar + gap) - offset;
      if (x < -bar || x > width) continue;
      const h = Math.max(1.5, Math.min(1, values[i] * level.gain) * maxHeight);
      const y = align === 'up' ? baseline - h : align === 'down' ? baseline : baseline - h / 2;
      ctx.globalAlpha = 0.2 + 0.8 * (i / n); // older samples fade towards the left
      ctx.beginPath();
      if (ctx.roundRect) ctx.roundRect(x, y, bar, h, bar / 2);
      else ctx.rect(x, y, bar, h);
      ctx.fill();
    }
    ctx.globalAlpha = 1;
  }

  function draw() {
    if (!width) return;
    ctx.clearRect(0, 0, width, height);
    // Bars glide left between samples instead of jumping one slot at a time.
    const offset = (elapsed / step) * (bar + gap);
    if (layout === 'rows') {
      const row = height / 2;
      lane(me, colors.me, row * 0.5, row * 0.82, 'center', offset);
      lane(others, colors.others, row * 1.5, row * 0.82, 'center', offset);
    } else {
      const mid = height / 2;
      lane(me, colors.me, mid - 1, mid - 2, 'up', offset);
      lane(others, colors.others, mid + 1, mid - 2, 'down', offset);
    }
  }

  function tick(_time: number, deltaTime: number) {
    elapsed += Math.min(deltaTime, 100);
    while (elapsed >= step) {
      elapsed -= step;
      push();
    }
    draw();
  }

  const ro = new ResizeObserver(resize);
  ro.observe(canvas);

  if (live) {
    whileVisible(canvas, (visible) => (visible ? gsap.ticker.add(tick) : gsap.ticker.remove(tick)));
  }

  return {
    /** Ramp the amplitude, e.g. from silence during the hero intro. */
    setGain(gain: number, duration = 1.2) {
      if (!live) return;
      gsap.to(level, { gain, duration, ease: 'power2.out', overwrite: true });
    },
  };
}
