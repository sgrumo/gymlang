// Runs against the built module, so that everything it writes is checked by the parser.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import { check, initSync } from "../dist/gymlang/gymlang.js";
import { fromSpeech } from "../src/dictation.js";

initSync({ module: await readFile(new URL("../dist/gymlang/gymlang_bg.wasm", import.meta.url)) });

function assertSays(phrases, options) {
  const frame = {
    sets: (text) => `x: 1\n  did: ${text}`,
    score: (text) => `* 9 rounds for time\n  did: ${text}`,
    weight: (text) => `bodyweight: ${text}`,
  }[options?.kind ?? "sets"];
  for (const [spoken, written] of phrases) {
    assert.equal(fromSpeech(spoken, options), written, spoken);
    if (written) assert.deepEqual(JSON.parse(check(`# 2026-12-28\n${frame(written)}`)).errors, [], written);
  }
}

test("sets with one load", () => {
  assertSays([
    ["five, five, four at eighty kilos", "5, 5, 4, 80kg"],
    ["Five five four at eighty kilos.", "5, 5, 4, 80kg"],
    ["5 5 4 at 80 kg", "5, 5, 4, 80kg"],
    ["cinque, cinque, quattro a ottanta chili", "5, 5, 4, 80kg"],
    ["Cinque cinque e quattro con 80 kg", "5, 5, 4, 80kg"],
    ["ho fatto 5 5 4 a 80kg", "5, 5, 4, 80kg"],
    ["80 kg, 5, 5, 4", "5, 5, 4, 80kg"],
    ["8 reps at 60 kilos", "8 60kg"],
    ["otto ripetizioni", "8"],
  ]);
});

test("sets of the same reps", () => {
  assertSays([
    ["three sets of eight at 60 kg, RPE eight", "3x8 60kg @8"],
    ["three by eight", "3x8"],
    ["tre serie da otto a sessanta chili RPE 8 e mezzo", "3x8 60kg @8.5"],
    ["3 set di 8", "3x8"],
    ["tre per otto a 60 chili r.p.e. 9", "3x8 60kg @9"],
    ["3 × 8 with 45 pounds", "3x8 45lb"],
  ]);
});

test("a load is about the sets since the one before", () => {
  assertSays([
    ["five at 100 kilos, then eight and eight at 80 kilos", "5 100kg, 8 80kg, 8 80kg"],
    ["1 da 5 a 100 kg poi 3 da 8 a 85 kg", "1x5 100kg, 3x8 85kg"],
    ["five at 100 kilos, then eight", null],
    ["80 kg, 5, 5, 90 kg", null],
  ]);
});

test("a load without a unit takes the one of the plan", () => {
  assert.equal(fromSpeech("three sets of eight at sixty", { unit: "kg" }), "3x8 60kg");
  assert.equal(fromSpeech("tre serie da otto a sessanta", { unit: "lb" }), "3x8 60lb");
  assert.equal(fromSpeech("three sets of eight at sixty"), null);
});

test("dumbbells, bodyweight and sides", () => {
  assertSays([
    ["twelve kilos in each hand, ten, ten, eight", "10, 10, 8, 12kg each"],
    ["dieci dieci otto con dodici chili per mano", "10, 10, 8, 12kg each"],
    ["10 a 12 kg l’uno", "10 12kg each"],
    ["nine, eight, six at bodyweight", "9, 8, 6, bw"],
    ["8 8 6 a corpo libero più 10 chili", "8, 8, 6, bw+10kg"],
    ["8 bodyweight minus twenty kilos", "8 bw-20kg"],
    ["3 sets of 10 per side at 16 kg each", "3x10/side 16kg each"],
    ["tre serie da dieci per lato", "3x10/side"],
    ["10 a sinistra e 8 a destra", "10/8"],
    ["ten on the left, eight on the right", "10/8"],
  ]);
});

test("time and distance", () => {
  assertSays([
    ["thirty seconds, forty seconds", "30s, 40s"],
    ["un minuto e mezzo", "1min30s"],
    ["one minute thirty", "1min30s"],
    ["1 minuto e 20 secondi, 50 secondi", "1min20s, 50s"],
    ["3 serie da 45 secondi", "3x45s"],
    ["400 metri in 1 minuto e 38", "400m 1min38s"],
    ["400 metres in 1:38", "400m 1:38"],
    ["five kilometres", "5km"],
    ["un minuto, cinquanta secondi", "1min, 50s"],
    ["one minute then fifty seconds", "1min, 50s"],
    ["un minuto e cinquanta secondi", "1min50s"],
    ["one minute thirty, forty seconds", "1min30s, 40s"],
  ]);
});

test("numbers in words", () => {
  const weights = [
    ["eighty two point five", 82.5],
    ["eighty-two and a half", 82.5],
    ["one hundred and five", 105],
    ["one hundred five", 105],
    ["a hundred", 100],
    ["two hundred twenty five", 225],
    ["ottantadue virgola cinque", 82.5],
    ["ottantadue e mezzo", 82.5],
    ["centoventicinque", 125],
    ["centottanta", 180],
    ["cento venti", 120],
    ["ventitré", 23],
    ["ventotto", 28],
    ["duecentocinque", 205],
    ["82,5", 82.5],
    ["82.5", 82.5],
  ];
  for (const [spoken, value] of weights) assert.equal(fromSpeech(`5 at ${spoken} kg`), `5 ${value}kg`, spoken);
});

test("a comma between digits is a decimal only in a weight", () => {
  assertSays([
    ["5,5,4 a 82,5 kg", "5, 5, 4, 82.5kg"],
    ["5,5 a 80 kg", "5, 5, 80kg"],
    ["5,80 kg", "5 80kg"],
  ]);
});

test("the score of a timed group", () => {
  assertSays(
    [
      ["seven rounds and twelve reps", "7 rounds + 12 reps"],
      ["sette giri più dodici ripetizioni", "7 rounds + 12 reps"],
      ["7 giri", "7 rounds"],
      ["7 rounds, 12 reps", "7 rounds + 12 reps"],
      ["quarantacinque ripetizioni", "45 reps"],
      ["six minutes forty two", "6min42s"],
      ["6 minuti e 42 secondi", "6min42s"],
      ["6:42", "6:42"],
      ["otto", null],
    ],
    { kind: "score" },
  );
});

test("a bodyweight", () => {
  assertSays(
    [
      ["settantotto chili e mezzo", "78.5kg"],
      ["78,5 kg", "78.5kg"],
      ["one hundred seventy pounds", "170lb"],
      ["78", null],
      ["78 kg 5", null],
    ],
    { kind: "weight" },
  );
});

test("nothing is guessed", () => {
  assertSays([
    ["", null],
    ["five, five, four, the last one was easy", null],
    ["cinque cinque quattro l'ultima a 75 chili", null],
    ["not five", null],
    ["80 kg", null],
    ["three sets", null],
    ["RPE", null],
    ["5 at 80 kg at 90 kg", null],
    ["10 on the left", null],
    ["554 a 80 kg", null],
    ["20, 5", "20, 5"],
    ["twenty, five", "20, 5"],
  ]);
});
