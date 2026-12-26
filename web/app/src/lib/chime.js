// The chime of a reminder (F107): a short 8-bit jingle of square waves with a 25 % duty cycle.
// The web client plays the samples with Web Audio. scripts/chime-wav.mjs writes the same samples
// to app/Chaoz/Resources/Reminder.wav for the notifications of the Mac app.

/// The notes: frequency in Hz (0 is a rest) and length in milliseconds.
export const NOTES = [
  [659.25, 70], // E5
  [783.99, 70], // G5
  [1046.5, 70], // C6
  [0, 60],
  [783.99, 70], // G5
  [1318.51, 260], // E6
];

/// The volume of the square wave, from 0 to 1.
const VOLUME = 0.22;
/// The length of the fade in and the fade out of each note, in seconds: no clicks.
const FADE = 0.004;

/// The samples of the chime at `rate` samples per second, from -1 to 1.
export function samples(rate) {
  const lengths = NOTES.map(([, ms]) => Math.round((rate * ms) / 1000));
  const out = new Float32Array(lengths.reduce((a, b) => a + b, 0));
  const fade = Math.max(1, Math.round(rate * FADE));
  let at = 0;
  NOTES.forEach(([f, ], k) => {
    const n = lengths[k];
    for (let i = 0; f > 0 && i < n; i++) {
      const square = (i * f) / rate % 1 < 0.25 ? 1 : -1;
      const decay = 1 - (0.4 * i) / n;
      const edge = Math.min(1, i / fade, (n - 1 - i) / fade);
      out[at + i] = VOLUME * square * decay * edge;
    }
    at += n;
  });
  return out;
}

/// The chime as a WAV file: 16-bit PCM, one channel.
export function wav(rate = 22050) {
  const s = samples(rate);
  const b = new DataView(new ArrayBuffer(44 + s.length * 2));
  const text = (at, t) => [...t].forEach((c, i) => b.setUint8(at + i, c.charCodeAt(0)));
  text(0, "RIFF");
  b.setUint32(4, 36 + s.length * 2, true);
  text(8, "WAVE");
  text(12, "fmt ");
  b.setUint32(16, 16, true);
  b.setUint16(20, 1, true);
  b.setUint16(22, 1, true);
  b.setUint32(24, rate, true);
  b.setUint32(28, rate * 2, true);
  b.setUint16(32, 2, true);
  b.setUint16(34, 16, true);
  text(36, "data");
  b.setUint32(40, s.length * 2, true);
  s.forEach((v, i) => b.setInt16(44 + i * 2, Math.round(v * 32767), true));
  return new Uint8Array(b.buffer);
}

let context = null;

/// Plays the chime. Does nothing if the browser has no Web Audio or blocks the sound.
export function playChime() {
  try {
    context ??= new AudioContext();
    const s = samples(context.sampleRate);
    const buffer = context.createBuffer(1, s.length, context.sampleRate);
    buffer.copyToChannel(s, 0);
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.connect(context.destination);
    context.resume();
    source.start();
  } catch {
    // No sound.
  }
}
