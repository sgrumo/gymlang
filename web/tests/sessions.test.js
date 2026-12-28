// Runs against the built module, so that the tests and the app use the same parser.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import { check, initSync, next_loads, parse as parseText } from "../dist/gymlang/gymlang.js";
import {
  addSession,
  describeNext,
  findOpenSession,
  findSessions,
  formatLoad,
  lastDates,
  planSession,
  readSession,
  removeSession,
  setDetail,
  setMark,
} from "../src/sessions.js";

const url = (path) => new URL(path, import.meta.url);
initSync({ module: await readFile(url("../dist/gymlang/gymlang_bg.wasm")) });
const parse = (source) => JSON.parse(parseText(source));

/** Plans the session at `index` of the program for 28 December. */
function plan(program, log = "", index = 0) {
  return planSession(program, findSessions(program)[index], {
    parse,
    next: JSON.parse(next_loads(program, log)),
    metadata: [parse(program).metadata ?? {}, parse(log).metadata ?? {}],
    date: "2026-12-28",
  });
}

test("sessions are found below the front matter, with their block", () => {
  const source = "---\n# not a session\n---\n= Week 1\n> Note\n\n# Upper\nSquat: 5\n\n// # nor this\n= Week 2\nBench: 5\n";

  assert.deepEqual(findSessions(source), [
    { start: 6, end: 8, block: "Week 1" },
    { start: 11, end: 12, block: "Week 2" },
  ]);
});

test("as many sessions are found as the parser finds", async () => {
  for (const name of ["conditioning", "journal", "running", "upper-lower"]) {
    const source = await readFile(url(`../../examples/${name}.workout`), "utf8");
    const parsed = parse(source).blocks.flatMap((block) => block.sessions ?? []);
    assert.equal(findSessions(source).length, parsed.length, name);
  }
});

test("the open session is the last one with a date and no mark", () => {
  const log = "# [x] 2026-12-20 A\n# 2026-12-21 B\n# [ ] 2026-12-22 C\n# 2026-12-30 D\n# E";

  assert.equal(findOpenSession(log, "2026-12-28").start, 2);
  assert.equal(findOpenSession(log, "2026-12-20"), null);
});

test("a session is read as exercises and timed groups", () => {
  const source = [
    "# 2026-12-28 Upper",
    "bodyweight: 78kg",
    "Bench: 3x5 70kg // comment",
    "  Warmup: 5 40kg",
    "  did: 5, 5, 4",
    "+ [-] Row: 3x10 40kg",
    "* AMRAP 12min",
    "  did: 7 rounds",
    "Pull-up: 5",
    "*",
    "Plank: 30s",
    "> Hard",
  ].join("\n");

  const { heading, bodyweight, items } = readSession(source, { start: 0, end: 12 });

  assert.equal(heading, "2026-12-28 Upper");
  assert.deepEqual(bodyweight, { line: 1, text: "78kg" });
  assert.deepEqual(items.map((item) => item.name), ["Bench", "Row", "AMRAP 12min", "Plank"]);
  assert.deepEqual(items.map((item) => item.did?.text), ["5, 5, 4", undefined, "7 rounds", undefined]);
  assert.deepEqual(items.map((item) => item.isSkipped), [false, true, false, false]);
  assert.deepEqual(items.map((item) => item.notes), [["Warm-up: 5 40kg"], [], ["Pull-up: 5"], ["Hard"]]);
});

test("a detail is added, changed with its comment kept, and removed", () => {
  const source = "Bench: 3x5\nRow: 3x5";

  const added = setDetail(source, { keyword: "did", text: "5, 5", current: null, below: 0 });
  assert.equal(added, "Bench: 3x5\n  did: 5, 5\nRow: 3x5");
  const changed = setDetail(`${source}\n  did: 5 // easy`, { keyword: "did", text: "4", current: { line: 2 } });
  assert.equal(changed, "Bench: 3x5\nRow: 3x5\n  did: 4 // easy");
  assert.equal(setDetail(added, { keyword: "did", text: " ", current: { line: 1 } }), source);
});

test("marks are set and taken away", () => {
  assert.equal(setMark("# 2026-12-28 Upper", 0, "x"), "# [x] 2026-12-28 Upper");
  assert.equal(setMark("#[ ] 2026-12-28 Upper", 0, "x"), "# [x] 2026-12-28 Upper");
  assert.equal(setMark("  Squat: 5", 0, "-"), "  [-] Squat: 5");
  assert.equal(setMark("+ [-] Row: 5", 0, null), "+ Row: 5");
  assert.equal(setMark("* AMRAP 5min", 0, "-"), "* [-] AMRAP 5min");
});

test("sessions are added at the end and taken out", () => {
  assert.equal(addSession("", "# A"), "# A\n");
  assert.equal(addSession("# A\n\n\n", "# B"), "# A\n\n# B\n");
  assert.equal(removeSession("# A\nSquat: 5\n\n# B\n", { start: 3, end: 4 }), "# A\nSquat: 5\n");
});

test("a planned session has the next loads", () => {
  const program = [
    "# Upper",
    "Bench: 3x5 70 kg, rest 3min // heavy",
    "  warmup: 5 40kg",
    "  progress: linear +2.5kg",
    "Squat: 1x5 100kg @8, 3x8 85kg",
    "  progress: linear +5kg",
    "Curl: 3x8-12 12kg each",
    "  progress: double +2kg",
    "+ Dip: 3x5 bw",
    "  progress: linear +2.5kg",
  ].join("\n");
  const log = [
    "# [x] 2026-12-20 Upper",
    "Bench: 3x5 70kg",
    "Squat: 1x5 100kg, 3x8 85kg",
    "Curl: 3x8-12 12kg each",
    "  did: 12, 12, 12",
    "Dip: 3x5 bw",
  ].join("\n");

  const { text, changes } = plan(program, log);

  assert.equal(
    text,
    [
      "# 2026-12-28 Upper",
      "Bench: 3x5 72.5kg, rest 3min",
      "  warmup: 5 40kg",
      "Squat: 1x5 105kg @8, 3x8 90kg",
      "Curl: 3x8-12 14kg each",
      "+ Dip: 3x5 bw+2.5kg",
    ].join("\n"),
  );
  assert.deepEqual(changes.map(({ exercise }) => exercise), ["Bench", "Squat", "Curl", "Dip"]);
  assert.deepEqual(JSON.parse(check(addSession(log, text))), { errors: [], warnings: [] });
});

test("aliases lead to the same exercise", () => {
  const program = "---\naliases: {Bench press: [Bench]}\n---\n# Upper\nBench: 3x5 70kg\n  progress: linear +2.5kg";
  const log = "# [x] 2026-12-20 upper\nBench press: 3x5 70kg";

  assert.equal(plan(program, log).text, "# 2026-12-28 Upper\nBench: 3x5 72.5kg");
});

test("only exercises of the session itself have changes", () => {
  const program = "# Upper\nBench: 5 70kg\n  progress: linear +2.5kg\nRow: 5 50kg\n  progress: linear +2.5kg\n# Upper\nRow: 5 50kg";
  const log = "# [x] 2026-12-20 Upper\nBench: 5 70kg\nRow: 5 50kg";

  assert.deepEqual(plan(program, log, 1).changes.map(({ exercise }) => exercise), ["Row"]);
});

test("loads that don't fit the sets are left behind the line", () => {
  const program = "# Upper\nSquat: 2x5 100kg\n  progress: linear +5kg";
  const log = "# [x] 2026-12-20 Upper\nSquat: 5 100kg, 5 90kg, 5 80kg";

  assert.equal(plan(program, log).text, "# 2026-12-28 Upper\nSquat: 2x5 100kg // next: up to 105kg, 95kg, 85kg");
});

test("an exercise that is there twice keeps both loads apart", () => {
  const program = "# Upper\nSquat: 5 100kg\n  progress: linear +5kg\nSquat: 8 80kg\n  progress: linear +2.5kg";
  const log = "# [x] 2026-12-20 Upper\nSquat: 5 100kg\nSquat: 8 80kg";

  assert.equal(plan(program, log).text, "# 2026-12-28 Upper\nSquat: 5 105kg\nSquat: 8 82.5kg");
});

test("percentages become weights when the max is known", () => {
  const program = "---\nmaxes: {Squat: 141kg}\n---\n# Lower\nSquat: 3x3 @8 80%\nBench: 3x3 80%";

  assert.equal(plan(program).text, "# 2026-12-28 Lower\nSquat: 3x3 @8 113kg // 80% of 141kg\nBench: 3x3 80%");
});

test("results, marks and dates of the program are not copied", () => {
  const program = "# [x] 2026-12-01 Upper\nbodyweight: 80kg\n[-] Row: 5\nBench: 5\n  did: 4\n* [x] AMRAP 5min\n  did: 3 rounds\nDip: 5";

  assert.equal(plan(program).text, "# 2026-12-28 Upper\nRow: 5\nBench: 5\n* AMRAP 5min\nDip: 5");
});

test("every session of the example program can be planned", async () => {
  const program = await readFile(url("../../examples/upper-lower.workout"), "utf8");

  for (const index of findSessions(program).keys()) {
    assert.deepEqual(JSON.parse(check(plan(program, "", index).text)), { errors: [], warnings: [] });
  }
});

test("loads are written as in a file", () => {
  for (const load of ["80kg", "12.5kg each", "60-70kg", "80%", "bw", "bw+10kg", "bw-20lb"]) {
    const [set] = parse(`x: 1 ${load}`).blocks[0].sessions[0].exercises[0].sets;
    assert.equal(formatLoad(set.load), load);
  }
  assert.equal(describeNext({ change: "blocked" }), "the progress rule doesn't fit the last planned sets");
});

test("the last date of a session counts only what was done", () => {
  const lastDate = lastDates(parse("# [x] 2026-12-01 Upper\nBench: 5\n# 2026-12-05 upper\nBench: 5"));

  assert.equal(lastDate("UPPER"), "2026-12-01");
  assert.equal(lastDate("Lower"), undefined);
});
