// Reminders of tasks (F106).
import { test } from "node:test";
import assert from "node:assert/strict";
import { timeOf, due, MISSED_MAX } from "../src/lib/reminders.js";

test("reminders: the local time of a mark", () => {
  assert.equal(timeOf("2026-12-22 14:30"), new Date(2026, 11, 22, 14, 30).getTime());
  assert.ok(Number.isNaN(timeOf("2026-12-22")));
});

test("reminders: the due ones, and at most a few missed ones", () => {
  const row = (at) => ["n", "i", at, at];
  const t = (at) => timeOf(at);
  const rows = [row("2026-12-22 08:00"), row("2026-12-22 09:00"), row("2026-12-22 10:00")];
  assert.deepEqual(due(rows, t("2026-12-22 08:30"), t("2026-12-22 09:30")).map((r) => r[2]), ["2026-12-22 09:00"]);
  assert.deepEqual(due(rows, t("2026-12-22 09:00"), t("2026-12-22 09:30")), [], "a reminder shows once");
  const many = Array.from({ length: 9 }, (_, k) => row(`2026-12-0${k + 1} 09:00`));
  const missed = due(many, 0, t("2026-12-22 09:00"), t("2026-12-20 00:00"));
  assert.equal(missed.length, MISSED_MAX);
  assert.equal(missed.at(-1)[2], "2026-12-09 09:00");
});

test("reminders: the chime is a short square wave, and Reminder.wav of the Mac app is the same (F107)", async () => {
  const { samples, wav, NOTES } = await import("../src/lib/chime.js");
  const { readFileSync } = await import("node:fs");
  const s = samples(22050);
  const ms = NOTES.reduce((a, [, l]) => a + l, 0);
  assert.ok(Math.abs(s.length - (22050 * ms) / 1000) < NOTES.length);
  assert.ok(ms < 1000, "the chime is shorter than one second");
  assert.ok(s.every((v) => Math.abs(v) <= 0.25));
  assert.ok(s.some((v) => v > 0.1) && s.some((v) => v < -0.1));
  const file = readFileSync(new URL("../../../app/Chaoz/Resources/Reminder.wav", import.meta.url));
  assert.deepEqual(new Uint8Array(file), wav(), "run node scripts/chime-wav.mjs");
});
