/**
 * Turns what someone said, in English or Italian, into gymlang.
 *
 * It gets the text that the keyboard of a phone makes of speech, such as `5 5 4 a
 * 80 kg` or `three sets of eight at sixty kilos`. With a word it doesn't know it
 * gives nothing at all, because leaving the word out could change the meaning.
 */

/** Phrases that mean one thing together. The order matters: `each side` goes before `each`. */
const PHRASES = [
  [/(?<=[a-z])-(?=[a-z])/g, " "],
  [/\br\.? ?p\.? ?e\b\.?|@/g, " rpe "],
  [/\b(?:body ?weight|corpo libero|peso corporeo)\b/g, " bw "],
  [/\b(?:(?:each|per|a) (?:side|leg|arm)|(?:per|a) (?:lato|parte|gamba|braccio))\b/g, " perside "],
  [/\b(?:(?:in )?each hand|per hand|(?:per|in ogni) mano|per manubrio|ciascuno|l'uno|each)\b/g, " each "],
  [/\b(?:and a half|e mezz[oa])\b/g, " half "],
  [/\b(?:(?:on )?the left|(?:a )?sinistra)\b/g, " left "],
  [/\b(?:(?:on )?the right|(?:a )?destra)\b/g, " right "],
];

const MEANINGS = {
  sets: "set sets serie",
  reps: "rep reps repetition repetitions ripetizione ripetizioni colpi",
  rounds: "round rounds giro giri",
  by: "x × by per da times",
  of: "of di",
  at: "at a ad with con",
  // `One minute and ten seconds` is one time, but with a comma it is two.
  and: "and e ed",
  then: "then poi , . ;",
  plus: "plus piu +",
  minus: "minus meno",
  point: "point punto virgola",
  nothing: "i did got ho fatto in",
  kg: "kg kgs kilo kilos kilogram kilograms chilo chili chilogrammo chilogrammi",
  lb: "lb lbs pound pounds libbra libbre",
  s: "s sec secs second seconds secondo secondi",
  min: "min mins minute minutes minuto minuti",
  h: "h hour hours ora ore",
  m: "m meter meters metre metres metro metri",
  km: "km kilometer kilometers kilometre kilometres chilometro chilometri",
  mi: "mi mile miles miglio miglia",
  hundred: "hundred",
  rpe: "rpe",
  bw: "bw",
  each: "each",
  perside: "perside",
  half: "half",
  left: "left",
  right: "right",
};
const WORDS = new Map(
  Object.entries(MEANINGS).flatMap(([meaning, words]) => words.split(" ").map((word) => [word, meaning])),
);
const NUMBERS = new Map([...englishNumbers(), ...italianNumbers()]);

function englishNumbers() {
  const small =
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen";
  const tens = "twenty thirty forty fifty sixty seventy eighty ninety";
  return [
    ...small.split(" ").map((word, value) => [word, value]),
    ...tens.split(" ").map((word, index) => [word, (index + 2) * 10]),
  ];
}

/** Italian writes a whole number as one word, such as `centoventicinque`. */
function italianNumbers() {
  const small =
    "zero uno due tre quattro cinque sei sette otto nove dieci undici dodici tredici quattordici quindici sedici diciassette diciotto diciannove".split(
      " ",
    );
  const tens = "venti trenta quaranta cinquanta sessanta settanta ottanta novanta".split(" ");
  const below = small.map((word, value) => [word, value]);
  for (const [index, ten] of tens.entries()) {
    for (const [unit, word] of small.slice(0, 10).entries()) {
      // The vowel goes in `ventuno` and `ventotto`.
      const start = unit === 1 || unit === 8 ? ten.slice(0, -1) : ten;
      below.push([unit === 0 ? ten : start + word, (index + 2) * 10 + unit]);
    }
  }
  const numbers = [["un", 1], ["una", 1], ...below];
  for (let hundreds = 1; hundreds < 10; hundreds += 1) {
    const start = hundreds === 1 ? "cento" : `${small[hundreds]}cento`;
    numbers.push([start, hundreds * 100]);
    for (const [word, value] of below.slice(1)) {
      numbers.push([start + word, hundreds * 100 + value]);
      // Both `centootto` and `centotto` are in use.
      if (word.startsWith("o")) numbers.push([start.slice(0, -1) + word, hundreds * 100 + value]);
    }
  }
  return numbers;
}

/**
 * Returns the text in gymlang, or null if any part of it isn't clear.
 *
 * `kind` is what is expected: `sets`, the `score` of a timed group, or a `weight`.
 * `unit` is the one to use for a load without a unit, such as `at eighty`.
 */
export function fromSpeech(text, { kind = "sets", unit } = {}) {
  const words = readWords(text, kind);
  if (!words) return null;
  const reader = new Reader(words);
  const result = { sets: readSets, score: readScore, weight: readWeight }[kind](reader, unit);
  return reader.isAtEnd() ? result : null;
}

/** Returns a list of `{is, value}`, or null if there is an unknown word. */
function readWords(text, kind) {
  let plain = text
    .toLowerCase()
    .replaceAll("’", "'")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
  for (const [phrase, word] of PHRASES) plain = plain.replace(phrase, word);

  const words = [];
  const found = [...plain.matchAll(/\d+(?:,\d+)+|\d+(?::\d\d)+|\d+(?:\.\d+)?|[a-z]+|\S/g)].map(([word]) => word);
  for (const [index, word] of found.entries()) {
    if (/^\d+(:\d\d)+$/.test(word)) {
      words.push({ is: "clock", value: word });
    } else if (/^\d+(,\d+)+$/.test(word)) {
      const isWeight = kind === "weight" || ["kg", "lb"].includes(WORDS.get(found[index + 1]));
      // 82,5 kg is a weight, but 5,5,4 and 5,80 kg are lists.
      if (isWeight && /^\d+,(\d|25|75)$/.test(word)) {
        words.push({ is: "number", value: Number(word.replace(",", ".")) });
      } else {
        const list = word.split(",").map((value) => ({ is: "number", value: Number(value) }));
        words.push(...list.flatMap((number) => [{ is: "then" }, number]).slice(1));
      }
    } else if (/^\d/.test(word)) {
      words.push({ is: "number", value: Number(word) });
    } else if (NUMBERS.has(word)) {
      words.push({ is: "number", value: NUMBERS.get(word), isSpelled: true });
    } else if (WORDS.has(word)) {
      if (WORDS.get(word) !== "nothing") words.push({ is: WORDS.get(word) });
    } else {
      return null;
    }
  }
  return joinNumbers(words);
}

/** Joins numbers that are said in parts, such as `one hundred and five` and `82 point 5`. */
function joinNumbers(words) {
  const joined = [];
  for (let index = 0; index < words.length; index += 1) {
    const word = words[index];
    const last = joined.at(-1);
    const beforeLast = joined.at(-2);
    if (word.is === "hundred") {
      if (last?.isSpelled && last.value > 0 && last.value < 10) last.value *= 100;
      else joined.push({ is: "number", value: 100, isSpelled: true });
    } else if (word.is === "number" && last?.is === "point" && beforeLast?.is === "number") {
      joined.pop();
      beforeLast.value = Number(`${beforeLast.value}.${word.value}`);
      beforeLast.isSpelled = false;
    } else if (word.isSpelled && last?.isSpelled && fitsBehind(last.value, word.value)) {
      last.value += word.value;
    } else if (word.isSpelled && last?.is === "and" && isHundreds(beforeLast) && word.value < 100) {
      joined.pop();
      beforeLast.value += word.value;
    } else if (word.is === "half" && last?.is === "number") {
      last.value += 0.5;
      last.isSpelled = false;
    } else {
      joined.push({ ...word });
    }
  }
  return joined;
}

/** `eighty two` is 82, but `ten eight` is two numbers. */
function fitsBehind(value, next) {
  if (value >= 100 && value % 100 === 0) return next > 0 && next < 100;
  return value % 100 >= 20 && value % 10 === 0 && next > 0 && next < 10;
}

const isHundreds = (word) => word?.isSpelled && word.value >= 100 && word.value % 100 === 0;

class Reader {
  constructor(words) {
    this.words = words;
    this.position = 0;
  }

  isAtEnd() {
    return this.position === this.words.length;
  }

  /** Whether the next words are these. */
  sees(...meanings) {
    return meanings.every((meaning, index) => this.words[this.position + index]?.is === meaning);
  }

  /** Moves past the next word and returns it, if it is one of these. */
  take(...meanings) {
    const word = this.words[this.position];
    if (!word || !meanings.includes(word.is)) return null;
    this.position += 1;
    return word;
  }

  /** Runs `read`, and goes back if it returns null. */
  attempt(read) {
    const start = this.position;
    const result = read(this);
    if (result === null) this.position = start;
    return result;
  }
}

function readSets(reader, unit) {
  // Sets in a row that share a load and an effort, because those are said once.
  const runs = [];
  const first = {};
  while (!reader.isAtEnd()) {
    if (reader.take("and", "then")) continue;
    const setting = reader.attempt(() => readSetting(reader, unit));
    if (setting) {
      const [name, value] = setting;
      const settings = runs.at(-1)?.settings ?? first;
      if (settings[name]) return null;
      settings[name] = value;
      continue;
    }
    const work = reader.attempt(readWork);
    if (work === null) return null;
    const run = runs.at(-1);
    if (run && Object.keys(run.settings).length === 0) run.works.push(work);
    else runs.push({ works: [work], settings: {} });
  }
  if (runs.length === 0) return null;

  // What is said before the first set is about all of them.
  for (const [name, value] of Object.entries(first)) {
    if (runs.some(({ settings }) => settings[name])) return null;
    for (const { settings } of runs) settings[name] = value;
  }
  // With a load on only some sets, the others could have any.
  if (new Set(runs.map(({ settings }) => settings.load === undefined)).size > 1) return null;

  const write = ({ load, effort }) => [load, effort].filter(Boolean).join(" ");
  const [{ works, settings }] = runs;
  if (runs.length === 1) return [works.join(", "), write(settings)].filter(Boolean).join(works.length > 1 ? ", " : " ");
  return runs.flatMap((run) => run.works.map((work) => `${work} ${write(run.settings)}`.trim())).join(", ");
}

function readSetting(reader, unit) {
  const isAt = Boolean(reader.take("at"));
  // `at a hundred` has two words that both mean `at`.
  if (isAt) reader.take("at");
  if (reader.take("rpe")) {
    const effort = reader.take("number");
    return effort && ["effort", `@${effort.value}`];
  }
  if (reader.take("bw")) {
    const added = reader.attempt(() => {
      const sign = reader.take("plus", "minus");
      const weight = sign && readWeight(reader, unit);
      return weight && (sign.is === "plus" ? "+" : "-") + weight;
    });
    return ["load", `bw${added ?? ""}`];
  }
  const weight = readWeight(reader, isAt ? unit : undefined);
  if (!weight) return null;
  return ["load", reader.take("each") ? `${weight} each` : weight];
}

function readWeight(reader, unit) {
  const number = reader.take("number");
  if (!number) return null;
  const said = reader.take("kg", "lb");
  // `At 30 seconds` is not a weight.
  if (!said && reader.sees("s")) return null;
  if (!said && ["min", "h", "m", "km", "mi", "reps", "sets", "by"].some((other) => reader.sees(other))) return null;
  // Italian puts the half behind the unit: `80 chili e mezzo`.
  const value = said && reader.take("half") ? number.value + 0.5 : number.value;
  return said || unit ? `${value}${said?.is ?? unit}` : null;
}

function readWork(reader) {
  const count = reader.attempt(() => {
    const number = reader.take("number");
    const isCount = number && (reader.take("sets") ? (reader.take("of", "by"), true) : reader.take("by"));
    return isCount ? number.value : null;
  });
  const amount = readAmount(reader);
  if (amount === null) return null;
  return count === null ? amount : `${count}x${amount}`;
}

function readAmount(reader) {
  const time = reader.attempt(readDuration);
  if (time) return reader.take("perside") ? `${time}/side` : time;
  const number = reader.take("number");
  if (!number) return null;
  const distance = reader.take("m", "km", "mi");
  if (distance) {
    const length = `${number.value}${distance.is}`;
    if (reader.take("perside")) return `${length}/side`;
    const taken = reader.attempt(() => (reader.take("at"), readDuration(reader)));
    return taken ? `${length} ${taken}` : length;
  }
  // Keyboards sometimes write `five five four` as 554.
  if (number.value >= 100) return null;
  reader.take("reps");
  if (reader.take("perside")) return `${number.value}/side`;
  if (reader.take("left")) {
    reader.take("and", "then");
    const right = reader.take("number");
    reader.take("reps");
    return right && reader.take("right") ? `${number.value}/${right.value}` : null;
  }
  return String(number.value);
}

function readDuration(reader) {
  const clock = reader.take("clock");
  if (clock) return clock.value;
  const parts = [];
  for (const unit of ["h", "min", "s"]) {
    const part = reader.attempt(() => {
      if (parts.length > 0) reader.take("and");
      const number = reader.take("number");
      if (!number) return null;
      if (reader.take(unit)) return `${number.value}${unit}`;
      // The last unit is often left out: `one minute thirty`.
      const isShort = unit === "s" && parts.at(-1)?.endsWith("min") && (reader.isAtEnd() || reader.sees("and") || reader.sees("then"));
      return isShort ? `${number.value}s` : null;
    });
    if (part) parts.push(part);
    if (part && unit === "min" && reader.take("half")) return [...parts, "30s"].join("");
  }
  return parts.length > 0 ? parts.join("") : null;
}

function readScore(reader) {
  const time = reader.attempt(readDuration);
  if (time) return time;
  const number = reader.take("number");
  if (!number) return null;
  if (reader.take("reps")) return `${number.value} reps`;
  if (!reader.take("rounds")) return null;
  reader.take("and", "then", "plus");
  const more = reader.take("number");
  reader.take("reps");
  return more ? `${number.value} rounds + ${more.value} reps` : `${number.value} rounds`;
}
