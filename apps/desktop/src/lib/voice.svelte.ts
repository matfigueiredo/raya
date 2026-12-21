// Recording speech for the terminal: the microphone, read at 16 kHz mono (what Whisper takes),
// only while a recording runs. Everything is let go when it stops.

export const MAX_SECONDS = 300;

export class Recorder {
  /** Loudness of the last moments, 0..1, for the bars on the button. */
  levels = $state<number[]>(Array(14).fill(0));
  seconds = $state(0);
  private stream: MediaStream | null = null;
  private ctx: AudioContext | null = null;
  private node: ScriptProcessorNode | null = null;
  private chunks: Float32Array[] = [];
  private timer: ReturnType<typeof setInterval> | undefined;
  private started = 0;

  /** Asks for the microphone (the system asks the person the first time) and starts. */
  async start(onLimit: () => void) {
    this.stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true } });
    this.ctx = new AudioContext({ sampleRate: 16000 });
    const source = this.ctx.createMediaStreamSource(this.stream);
    this.node = this.ctx.createScriptProcessor(4096, 1, 1);
    this.chunks = [];
    this.node.onaudioprocess = (e) => {
      const data = e.inputBuffer.getChannelData(0);
      this.chunks.push(new Float32Array(data));
      let sum = 0;
      for (let i = 0; i < data.length; i++) sum += data[i] * data[i];
      const level = Math.min(1, Math.sqrt(sum / data.length) * 6);
      this.levels = [...this.levels.slice(1), level];
    };
    source.connect(this.node);
    this.node.connect(this.ctx.destination);
    this.started = Date.now();
    this.seconds = 0;
    this.timer = setInterval(() => {
      this.seconds = Math.floor((Date.now() - this.started) / 1000);
      if (this.seconds >= MAX_SECONDS) onLimit();
    }, 250);
  }

  /** Stops and hands back the recording. */
  async stop(): Promise<Float32Array> {
    clearInterval(this.timer);
    this.node?.disconnect();
    if (this.node) this.node.onaudioprocess = null;
    this.stream?.getTracks().forEach((t) => t.stop());
    await this.ctx?.close().catch(() => {});
    const total = this.chunks.reduce((n, c) => n + c.length, 0);
    const out = new Float32Array(total);
    let at = 0;
    for (const c of this.chunks) {
      out.set(c, at);
      at += c.length;
    }
    this.chunks = [];
    this.stream = null;
    this.ctx = null;
    this.node = null;
    this.levels = Array(14).fill(0);
    return out;
  }
}
