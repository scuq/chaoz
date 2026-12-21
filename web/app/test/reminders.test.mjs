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
