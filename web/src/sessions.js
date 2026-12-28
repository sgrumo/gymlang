/**
 * Reads and changes the text of sessions, without touching the lines around them.
 *
 * What a line means is up to gymlang: the `parse` that these functions take is its
 * parser. Lines are counted from 0 here.
 */

const FENCE = "---";
const COMMENT = /(^|\s)\/\/.*$/;
const DETAIL = /^(did|warmup|progress|bodyweight)\s*:\s*(.*)$/i;
const MARK = /^(\s*[#*+]?)\s*(\[[^\]]*\])?\s*/;
const LOAD = /\bbw(\s*[+\-–]\s*\d+(\.\d+)?\s*(kg|lb))?\b|(?<![\d.\-–])\d+(\.\d+)?\s*(kg|lb)(\s+each)?\b/gi;
const PERCENT = /(?<![\d.\-–])(\d+(?:\.\d+)?)\s*%/g;

const splitLines = (source) => source.split(/\r?\n/);
const meaning = (line) => line.replace(COMMENT, "").trim();
const normalize = (name = "") => name.trim().split(/\s+/).join(" ").toLowerCase();

/** Returns the `start` and `end` line of every session, and the name of its block. */
export function findSessions(source) {
  const lines = splitLines(source);
  const sessions = [];
  let block = "";
  let current = null;
  for (let index = bodyStart(lines); index < lines.length; index += 1) {
    const line = meaning(lines[index]);
    if (line === "") continue;
    if (line.startsWith("=")) {
      block = line.slice(1).trim();
      current = null;
      continue;
    }
    // Exercises before any `#` are in a session with no name, but notes aren't.
    if (line.startsWith("#") || (!current && !line.startsWith(">"))) {
      current = { start: index, end: index, block };
      sessions.push(current);
    }
    if (current) current.end = index + 1;
  }
  return sessions;
}

function bodyStart(lines) {
  if (lines[0].replace("\uFEFF", "").trim() !== FENCE) return 0;
  const end = lines.findIndex((line, index) => index > 0 && line.trim() === FENCE);
  return end === -1 ? 1 : end + 1;
}

/** Returns the last session up to `today` that has a date but is not marked yet. */
export function findOpenSession(source, today) {
  const lines = splitLines(source);
  let open = null;
  for (const session of findSessions(source)) {
    const date = /^#\s*(?:\[ \]\s*)?(\d{4}-\d{2}-\d{2})(?!\S)/.exec(meaning(lines[session.start]))?.[1];
    if (date && date <= today && date >= (open?.date ?? "")) open = { ...session, date };
  }
  return open;
}

/**
 * Returns what a session holds: its `heading`, `bodyweight` and `notes`, and its
 * `items`. An item is an exercise, or a whole timed group.
 */
export function readSession(source, { start, end }) {
  const lines = splitLines(source);
  const session = { heading: "", bodyweight: null, notes: [], items: [] };
  let item = null;
  let group = null;
  for (let index = start; index < end; index += 1) {
    const line = meaning(lines[index]);
    const [, keyword, text] = DETAIL.exec(line) ?? [];
    if (line === "") continue;
    if (line.startsWith("#")) {
      session.heading = line.replace(MARK, "");
    } else if (line.startsWith("*")) {
      item = group = line === "*" ? null : newItem(index, line, line.replace(MARK, ""), "");
      if (group) session.items.push(group);
    } else if (line.startsWith(">")) {
      (item ?? session).notes.push(line.slice(1).trim());
    } else if (keyword?.toLowerCase() === "bodyweight") {
      session.bodyweight = { line: index, text };
    } else if (keyword?.toLowerCase() === "did") {
      if (item) item.did ??= { line: index, text };
    } else if (keyword?.toLowerCase() === "warmup") {
      item?.notes.push(`Warm-up: ${text}`);
    } else if (!keyword) {
      const written = line.replace(MARK, "");
      if (group) {
        group.notes.push(written);
        continue;
      }
      const [name, plan = ""] = splitOnce(written, ":");
      item = newItem(index, line, name.trim(), plan.trim());
      session.items.push(item);
    }
  }
  return session;
}

function newItem(line, text, name, plan) {
  const isSkipped = /^\[[-–]\]$/.test(MARK.exec(text)[2]);
  const [isSuperset, isGroup] = [text.startsWith("+"), text.startsWith("*")];
  return { line, name, plan, isSuperset, isGroup, isSkipped, did: null, notes: [] };
}

function splitOnce(text, separator) {
  const at = text.indexOf(separator);
  return at === -1 ? [text] : [text.slice(0, at), text.slice(at + 1)];
}

/**
 * Writes a detail such as `did: 5, 5, 4`. It replaces the one there is, or goes
 * below the line `below`. An empty text takes the detail away.
 */
export function setDetail(source, { keyword, text, current, below }) {
  const lines = splitLines(source);
  const value = text.trim();
  const comment = current ? (COMMENT.exec(lines[current.line])?.[0] ?? "") : "";
  const indent = keyword === "did" ? "  " : "";
  const added = value === "" ? [] : [`${indent}${keyword}: ${value}${comment}`];
  if (current) lines.splice(current.line, 1, ...added);
  else lines.splice(below + 1, 0, ...added);
  return lines.join("\n");
}

/** Marks a session, an exercise or a timed group with `x` or `-`, or with nothing. */
export function setMark(source, line, mark) {
  const lines = splitLines(source);
  lines[line] = lines[line].replace(MARK, (_, start) => {
    const space = /[#*+]$/.test(start) ? " " : "";
    return `${start}${space}${mark ? `[${mark}] ` : ""}`;
  });
  return lines.join("\n");
}

/** Takes a session out of a file. */
export function removeSession(source, { start, end }) {
  const lines = splitLines(source);
  lines.splice(start, end - start);
  return `${lines.join("\n").trimEnd()}\n`.trimStart();
}

/** Adds a session below everything else. */
export function addSession(source, session) {
  return `${source.trimEnd()}\n\n${session}\n`.trimStart();
}

/**
 * Copies a session of the program for the log, as it is to be done on `date`: with
 * the next loads, and with percentages worked out where the one-rep max is known.
 * Returns its `name`, its `text` and the next loads that are in it, as `changes`.
 *
 * `metadata` is a list with the front matter of the program and of the log.
 */
export function planSession(source, { start, end }, { parse, next, metadata, date }) {
  const lines = splitLines(source).slice(start, end).map(meaning);
  const name = parse(lines.join("\n")).blocks?.[0]?.sessions?.[0]?.name;
  const mainName = readAliases(metadata);
  const maxes = readMaxes(metadata[0], mainName);
  const plan = [["#", date, name].filter(Boolean).join(" ")];

  const nameOf = (line) => mainName(splitOnce(line.replace(MARK, ""), ":")[0]);
  const exercises = [];
  const changes = [];
  let inGroup = false;
  for (const line of lines) {
    const keyword = DETAIL.exec(line)?.[1].toLowerCase();
    if (line === "" || line.startsWith("#")) continue;
    if (keyword === "did" || keyword === "progress" || keyword === "bodyweight") continue;
    if (keyword || line.startsWith(">")) {
      plan.push(keyword ? `  ${line}` : line);
      continue;
    }
    if (line.startsWith("*")) inGroup = line !== "*";
    else if (!inGroup) exercises.push({ position: plan.length, name: nameOf(line) });
    plan.push(setMark(line, 0, null).trimEnd());
  }

  for (const [index, { position, name: exercise }] of exercises.entries()) {
    const isSame = (other) => other.name === exercise;
    const found = next.filter(
      (entry) => normalize(entry.session) === normalize(name) && mainName(entry.exercise) === exercise,
    );
    // An exercise can be there twice. Then only a full set of loads says which is which.
    const isClear = found.length === exercises.filter(isSame).length;
    const entry = isClear ? found[exercises.slice(0, index).filter(isSame).length] : undefined;
    if (entry) changes.push(entry);
    plan[position] = entry?.loads?.length
      ? withLoads(plan[position], entry, parse)
      : withoutPercentages(plan[position], maxes.get(exercise));
  }
  return { name, text: plan.join("\n"), changes };
}

/** Writes the next loads into an exercise line, or behind it if they don't fit. */
function withLoads(line, { loads, change }, parse) {
  const loadsOf = (text) => {
    // On its own, an exercise that is joined to the one above would be an error.
    const file = parse(text.replace(/^\+\s*/, ""));
    const sets = file.blocks?.[0]?.sessions?.[0]?.exercises?.[0]?.sets ?? [];
    return sets.map((set) => formatLoad(set.load));
  };
  const planned = loadsOf(line);
  const texts = loads.map(formatLoad);
  const wanted = new Set(texts).size === 1 ? planned.map(() => texts[0]) : texts;
  const replacements = new Map(planned.map((load, index) => [load, wanted[index]]));
  const [name, sets = ""] = splitOnce(line, ":");
  const changed = sets.replace(LOAD, (load) => replacements.get(loadsOf(`x: 1 ${load}`)[0]) ?? load);
  const result = `${name}:${changed}`;
  // The parser has the last word, so that a load is never written in the wrong place.
  const fits = wanted.length > 0 && loadsOf(result).join() === wanted.join();
  return fits ? result : `${line} // next: ${describeNext({ loads, change })}`;
}

function withoutPercentages(line, max) {
  if (!max) return line;
  const [name, sets = ""] = splitOnce(line, ":");
  const percentages = [];
  const changed = sets.replace(PERCENT, (text, percent) => {
    percentages.push(text);
    // Half a kilogram or one pound is as close as plates get.
    const step = max.unit === "kg" ? 0.5 : 1;
    return `${Math.round((max.value * percent) / 100 / step) * step}${max.unit}`;
  });
  if (percentages.length === 0) return line;
  return `${name}:${changed} // ${percentages.join(", ")} of ${max.value}${max.unit}`;
}

/** Returns a function that finds the main name of an exercise, in a uniform spelling. */
function readAliases(metadata) {
  const mainNames = new Map();
  for (const { aliases } of metadata) {
    for (const [main, names] of Object.entries(aliases ?? {})) {
      for (const name of [names].flat()) mainNames.set(normalize(String(name)), normalize(main));
    }
  }
  return (name) => mainNames.get(normalize(name)) ?? normalize(name);
}

/** Different weights for the same exercise cancel each other out, as the spec says. */
function readMaxes({ maxes } = {}, mainName) {
  const weights = new Map();
  for (const [name, text] of Object.entries(maxes ?? {})) {
    const [, value, unit] = /^\s*(\d+(?:\.\d+)?)\s*(kg|lb)\s*$/i.exec(text) ?? [];
    if (!value) continue;
    const weight = { value: Number(value), unit: unit.toLowerCase() };
    const known = weights.get(mainName(name));
    const isSame = known === undefined || (known?.value === weight.value && known?.unit === weight.unit);
    weights.set(mainName(name), isSame ? weight : null);
  }
  return weights;
}

/** Writes a load of the data model as in a file. */
export function formatLoad(load) {
  if (!load) return "";
  if (load.percent !== undefined) return `${formatAmount(load.percent)}%`;
  if (load.bodyweight) {
    return load.value === undefined ? "bw" : `bw${load.value < 0 ? "" : "+"}${load.value}${load.unit}`;
  }
  return `${formatAmount(load.value)}${load.unit}${load.each ? " each" : ""}`;
}

function formatAmount(amount) {
  return typeof amount === "object" ? `${amount.min}-${amount.max}` : String(amount);
}

/** Explains a next load, such as `up to 72.5kg`. */
export function describeNext({ change, loads = [] }) {
  const list = loads.map(formatLoad).filter((load, index, all) => load !== all[index - 1]).join(", ");
  return {
    increase: `up to ${list}`,
    deload: `down to ${list}`,
    keep: `stay at ${list}`,
    blocked: "the progress rule doesn't fit the last planned sets",
  }[change];
}

/** Returns the date on which each session was last done, by its name. */
export function lastDates(file) {
  const dates = new Map();
  for (const session of (file.blocks ?? []).flatMap((block) => block.sessions ?? [])) {
    const isDone = [...(session.exercises ?? []), ...(session.groups ?? [])].some(({ status }) => status === "done");
    const name = normalize(session.name);
    if (isDone && session.date > (dates.get(name) ?? "")) dates.set(name, session.date);
  }
  return (name) => dates.get(normalize(name));
}
