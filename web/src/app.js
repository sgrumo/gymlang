import init, * as wasm from "./gymlang/gymlang.js";
import { fromSpeech } from "./dictation.js";
import {
  addSession,
  describeNext,
  findOpenSession,
  findSessions,
  lastDates,
  planSession,
  readSession,
  removeSession,
  setDetail,
  setMark,
} from "./sessions.js";

const parse = (source) => JSON.parse(wasm.parse(source));
const check = (source) => JSON.parse(wasm.check(source));

const DOCUMENTS = {
  program: { title: "Program", hint: "# Upper\nBench press: 3x5 70kg, rest 3min\n  progress: linear +2.5kg" },
  log: { title: "Log", hint: "# [x] 2026-12-15 Upper\nBench press: 3x5 70kg\n  did: 5, 5, 4" },
};
/** Characters that are hard to reach on the keyboard of a phone. */
const KEYS = ["#", ":", "x", "@", "kg", "did: ", "[x] ", "+ ", "> ", "="];

const view = document.getElementById("view");

/** Names and notes come from the user's files, so text is only ever added as text. */
function element(tag, { text, on = {}, ...properties } = {}, ...children) {
  const node = Object.assign(document.createElement(tag), properties);
  if (text !== undefined) node.textContent = text;
  for (const [event, listener] of Object.entries(on)) node.addEventListener(event, listener);
  node.append(...children.filter(Boolean));
  return node;
}

const button = (text, click, className = "") =>
  element("button", { type: "button", text, className, on: { click } });

function notify(text) {
  const notice = document.getElementById("notice");
  notice.textContent = text;
  notice.hidden = false;
  clearTimeout(notify.timer);
  notify.timer = setTimeout(() => (notice.hidden = true), 6000);
}

const read = (name) => localStorage.getItem(`gymlang:${name}`) ?? "";

function save(name, text) {
  try {
    localStorage.setItem(`gymlang:${name}`, text);
    return true;
  } catch {
    notify("Not saved: the storage of this browser is full or turned off. Save a copy of your files.");
    return false;
  }
}

function today() {
  const now = new Date();
  const [month, day] = [now.getMonth() + 1, now.getDate()].map((part) => String(part).padStart(2, "0"));
  return `${now.getFullYear()}-${month}-${day}`;
}

const formatDate = (date) =>
  new Intl.DateTimeFormat("en-GB", { timeZone: "UTC", day: "numeric", month: "short", year: "numeric" }).format(
    Date.parse(date),
  );

// Train

function showTrain() {
  const open = findOpenSession(read("log"), today());
  if (open) showSession(open);
  else showSessions();
}

function showSessions() {
  const [program, log] = [read("program"), read("log")];
  const sessions = findSessions(program);
  if (sessions.length === 0) {
    view.replaceChildren(
      element("h1", { text: "Train" }),
      element("p", { text: "Start with your program: the sessions you do, written in gymlang." }),
      element(
        "div",
        { className: "actions" },
        button("Write a program", () => (location.hash = "program"), "main"),
        button("Try an example", useExample),
      ),
    );
    return;
  }
  const problems = findErrors();
  if (problems) {
    view.replaceChildren(element("h1", { text: "Train" }), problems);
    return;
  }

  const next = JSON.parse(wasm.next_loads(program, log));
  const logFile = parse(log);
  const lastDate = lastDates(logFile);
  const metadata = [parse(program).metadata ?? {}, logFile.metadata ?? {}];
  const children = [element("h1", { text: "Train" })];
  let list = null;
  let block = null;
  for (const session of sessions) {
    if (session.block !== block) {
      block = session.block;
      if (block) children.push(element("h2", { text: block }));
      list = null;
    }
    if (!list) children.push((list = element("ul", { className: "list" })));
    const plan = planSession(program, session, { parse, next, metadata, date: today() });
    list.append(sessionRow(plan, lastDate(plan.name)));
  }
  view.replaceChildren(...children);
}

function sessionRow({ name, text, changes }, last) {
  return element(
    "li",
    {},
    element(
      "div",
      { className: "row" },
      element(
        "div",
        {},
        element("h3", { text: name ?? "Session with no name" }),
        element("p", { className: "quiet", text: last ? `Last done on ${formatDate(last)}` : "Not done yet" }),
      ),
      button("Start", () => {
        if (save("log", addSession(read("log"), text))) show();
      }, "main"),
    ),
    ...changes
      .filter(({ change }) => change !== "keep")
      .map((entry) =>
        element("p", {
          className: entry.change === "increase" ? "quiet up" : "quiet",
          text: `${entry.exercise}: ${describeNext(entry)}`,
        }),
      ),
    element(
      "details",
      {},
      element("summary", { text: "Exercises" }),
      element("pre", { text: text.split("\n").slice(1).join("\n") }),
    ),
  );
}

async function useExample() {
  const response = await fetch("example.workout");
  if (save("program", await response.text())) show();
}

/** Returns the errors of both files as a list, or null if there are none. */
function findErrors() {
  const items = Object.entries(DOCUMENTS).flatMap(([name, { title }]) =>
    check(read(name)).errors.map(({ line, message }) => problemRow({ line, message }, name, `${title}, line ${line}`)),
  );
  if (items.length === 0) {
    try {
      wasm.next_loads(read("program"), read("log"));
      return null;
    } catch (error) {
      items.push(element("li", { className: "problem", text: `The program and the log don't fit together: ${error}` }));
    }
  }
  return element(
    "section",
    {},
    element("p", { text: "Fix this first. A line that is read wrong could lead to a wrong load." }),
    element("ul", { className: "problems" }, ...items),
  );
}

function problemRow({ line, message }, name, place) {
  const label = element("button", { type: "button", className: "plain", on: { click: () => openLine(name, line) } });
  label.append(element("strong", { text: place }), ` ${message}`);
  return element("li", {}, label);
}

/** Shows the session that is going on. Everything typed goes straight into the log. */
function showSession({ start, date }) {
  const range = () => findSessions(read("log")).find((session) => session.start === start);
  const current = () => readSession(read("log"), range());
  const session = current();
  // By the index of the item; the bodyweight has -1.
  const fields = new Map();
  const finish = button("Finish session", () => {
    if (save("log", setMark(read("log"), start, "x"))) show();
  }, "main");

  const update = () => {
    const log = read("log");
    const now = current();
    const { problems, hasErrors } = checkSession(log, range());
    for (const [index, { message, suggestion, input }] of fields) {
      const problem = problems.get(index);
      const better = problem?.isError ? suggest(log, now, index) : null;
      // With a suggestion there, the problem is as good as solved.
      message.textContent = better ? "" : (problem?.message ?? "");
      suggestion.hidden = !better;
      suggestion.textContent = `Use ${better}`;
      suggestion.onclick = () => {
        input.value = better;
        input.dispatchEvent(new Event("input"));
      };
    }
    finish.disabled = hasErrors;
  };
  /** Changes a detail. The lines are looked up again, because typing moves them. */
  const write = (keyword, find) => (event) => {
    const { below, detail } = find(current());
    save("log", setDetail(read("log"), { keyword, text: event.target.value, current: detail, below }));
    update();
  };

  const fieldWithHelp = (index, label, properties) => {
    const message = element("p", { className: "problem", role: "status" });
    const suggestion = button("", undefined, "suggestion");
    const node = field(label, properties);
    fields.set(index, { message, suggestion, input: node.querySelector("input") });
    return [node, message, suggestion];
  };
  const bodyweight = fieldWithHelp(-1, "Bodyweight", {
    value: session.bodyweight?.text ?? "",
    placeholder: "Optional, such as 78.5kg",
    on: { input: write("bodyweight", (now) => ({ below: start, detail: now.bodyweight })) },
  });
  const items = session.items.map((item, index) => {
    const toggle = button(item.isSkipped ? "Undo skip" : "Skip", () => {
      const now = current().items[index];
      let log = read("log");
      if (now.did) log = setDetail(log, { keyword: "did", text: "", current: now.did });
      if (!save("log", setMark(log, now.line, now.isSkipped ? null : "-"))) return;
      showTrain();
      view.querySelectorAll(".list button")[index].focus({ preventScroll: true });
    });
    toggle.setAttribute("aria-label", `${toggle.textContent}: ${item.name}`);
    const className = [item.isSuperset && "superset", item.isSkipped && "skipped"].filter(Boolean).join(" ");
    return element(
      "li",
      { className },
      element(
        "div",
        { className: "row" },
        element(
          "div",
          {},
          element("h3", { text: item.name }),
          item.plan && element("p", { className: "code", text: item.plan }),
        ),
        toggle,
      ),
      ...item.notes.map((note) => element("p", { className: "quiet", text: note })),
      ...(item.isSkipped
        ? []
        : fieldWithHelp(index, "What you did", {
            value: item.did?.text ?? "",
            placeholder: resultHint(item),
            on: { input: write("did", ({ items: all }) => ({ below: all[index].line, detail: all[index].did })) },
          })),
    );
  });

  view.replaceChildren(
    element("h1", { text: session.heading.replace(date, "").trim() || "Session" }),
    element("p", { className: "quiet", text: formatDate(date) }),
    ...session.notes.map((note) => element("p", { text: note })),
    ...bodyweight,
    element("ul", { className: "list" }, ...items),
    element("p", { className: "quiet", text: "What you leave empty counts as done as planned." }),
    element("p", {
      className: "quiet",
      text: "You can also dictate with your keyboard, in English or Italian: “five, five and four at eighty kilos”.",
    }),
    element(
      "div",
      { className: "actions" },
      finish,
      button("Edit as text", () => openLine("log", start + 1)),
      button("Delete session", () => {
        if (!confirm("Delete this session from the log?")) return;
        if (save("log", removeSession(read("log"), range()))) show();
      }),
    ),
  );
  update();
}

/** Checks a session. The `problems` are by item, with -1 for what is above the first one. */
function checkSession(log, { start, end }) {
  const { items } = readSession(log, { start, end });
  const { errors, warnings } = check(log.split(/\r?\n/).slice(start, end).join("\n"));
  const problems = new Map();
  for (const problem of [...errors, ...warnings]) {
    const owner = items.findLastIndex((item) => item.line <= start + problem.line - 1);
    // The first message is enough, and errors come before warnings.
    if (!problems.has(owner)) problems.set(owner, { message: problem.message, isError: errors.includes(problem) });
  }
  return { problems, hasErrors: errors.length > 0 };
}

/** Returns what was typed or dictated at an item in gymlang, if the parser then accepts it. */
function suggest(log, { items, bodyweight }, index) {
  const item = items[index];
  const current = item ? item.did : bodyweight;
  if (!current) return null;
  const kind = !item ? "weight" : item.isGroup ? "score" : "sets";
  // A load without a unit gets the one in the plan.
  const unit = /\d\s*(kg|lb)\b/i.exec(item?.plan ?? "")?.[1].toLowerCase();
  const text = fromSpeech(current.text, { kind, unit });
  if (text === null) return null;
  const changed = setDetail(log, { keyword: item ? "did" : "bodyweight", text, current });
  const session = findSessions(changed).findLast(({ start }) => start < current.line);
  return checkSession(changed, session).problems.get(index)?.isError ? null : text;
}

function field(label, properties) {
  const input = element("input", {
    type: "text",
    autocomplete: "off",
    autocapitalize: "off",
    spellcheck: false,
    enterKeyHint: "done",
    ...properties,
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") input.blur();
  });
  return element("label", {}, element("span", { className: "quiet", text: label }), input);
}

/** Without an exact number in the plan, only the lifter knows it. */
function resultHint({ plan, isGroup }) {
  if (isGroup) return "Such as 7 rounds, or 6:42";
  if (plan === "") return "Such as 10, 8, 8, 20kg";
  const sets = parse(`x: ${plan}`).blocks?.[0]?.sessions?.[0]?.exercises?.[0]?.sets ?? [];
  const reps = sets.filter((set) => !set.optional).map((set) => set.reps);
  const isOpen = reps.length > 0 && reps.every((amount) => amount?.min !== undefined);
  return isOpen ? `Your reps, such as ${reps.map(({ min }) => min || 10).join(", ")}` : "As planned";
}

// Log and program

function showEditor(name, line) {
  const { title, hint } = DOCUMENTS[name];
  const problems = element("ul", { className: "problems" });
  const area = element("textarea", {
    value: read(name),
    placeholder: hint,
    spellcheck: false,
    autocapitalize: "off",
    autocomplete: "off",
  });
  area.setAttribute("aria-label", title);
  const clear = name === "program" && button("Clear", clearProgram);
  const update = () => {
    if (clear) clear.disabled = area.value === "";
    const { errors, warnings } = check(area.value);
    const rows = [
      ...errors.map((error) => problemRow(error, name, `Line ${error.line}`)),
      ...warnings.map((warning) => problemRow(warning, name, `Line ${warning.line}`)),
    ];
    rows.slice(errors.length).forEach((row) => (row.className = "warning"));
    problems.replaceChildren(...rows);
  };
  area.addEventListener("input", () => {
    save(name, area.value);
    update();
  });

  const keys = KEYS.map((key) =>
    element("button", {
      type: "button",
      text: key.trim(),
      on: {
        // Without this the keyboard of a phone would close.
        pointerdown: (event) => event.preventDefault(),
        click: () => {
          area.setRangeText(key, area.selectionStart, area.selectionEnd, "end");
          area.focus();
          area.dispatchEvent(new Event("input"));
        },
      },
    }),
  );
  const open = element("input", { type: "file", on: { change: () => replaceWith(name, open.files[0]) } });
  view.className = "full";
  view.replaceChildren(
    element(
      "div",
      { className: "row" },
      element("h1", { text: title }),
      element(
        "div",
        { className: "row" },
        element("label", { className: "button" }, "Open", open),
        button("Save a copy", () => saveCopy(name)),
        clear,
      ),
    ),
    element("div", { className: "keys" }, ...keys),
    area,
    problems,
  );
  update();
  if (line) selectLine(area, line);
}

function selectLine(area, line) {
  const lines = area.value.split("\n");
  const start = lines.slice(0, line - 1).reduce((total, text) => total + text.length + 1, 0);
  // Focusing after selecting is what scrolls the line into view.
  area.blur();
  area.setSelectionRange(start, start + (lines[line - 1]?.length ?? 0));
  area.focus();
}

function openLine(name, line) {
  history.pushState(null, "", `#${name}`);
  show(line);
}

function clearProgram() {
  if (!confirm("Clear the whole program? This can't be undone. Your log stays as it is.")) return;
  if (save("program", "")) show();
}

async function replaceWith(name, file) {
  if (!file) return;
  const text = await file.text();
  const isEmpty = read(name).trim() === "";
  if (!isEmpty && !confirm(`Replace the whole ${name} with ${file.name}?`)) return;
  if (save(name, text)) show();
}

/** Shares the file on a phone, and downloads it elsewhere. */
async function saveCopy(name) {
  const file = new File([read(name)], `${name}.workout`, { type: "text/plain" });
  const isPhone = matchMedia("(pointer: coarse)").matches;
  if (isPhone && navigator.canShare?.({ files: [file] })) {
    try {
      await navigator.share({ files: [file] });
      return;
    } catch (error) {
      if (error.name === "AbortError") return;
    }
  }
  const url = URL.createObjectURL(file);
  element("a", { href: url, download: file.name }).click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

// Trends

function showTrends() {
  const problems = findErrors();
  if (problems) {
    view.replaceChildren(element("h1", { text: "Trends" }), problems);
    return;
  }
  view.className = "page";
  const frame = element("iframe", { title: "Trends", srcdoc: wasm.chart_page(read("program"), read("log")) });
  // The page can run its own script, but can't reach the app or its data.
  frame.setAttribute("sandbox", "allow-scripts");
  view.replaceChildren(frame);
}

// Start

function show(line) {
  const names = ["train", "log", "program", "trends"];
  const name = names.find((known) => location.hash === `#${known}`) ?? "train";
  for (const link of document.querySelectorAll("nav a")) {
    if (link.hash === `#${name}`) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  }
  view.className = "";
  view.scrollTop = 0;
  if (name === "train") showTrain();
  else if (name === "trends") showTrends();
  else showEditor(name, line);
}

try {
  await init();
  addEventListener("hashchange", () => show());
  // Another tab changed a file. Without this, the older text here would overwrite it.
  addEventListener("storage", () => show());
  show();
  // Asks the browser not to clear the files when it runs out of space.
  navigator.storage?.persist?.();
} catch (error) {
  view.replaceChildren(element("p", { className: "problem", text: `The app can't start: ${error}` }));
}

navigator.serviceWorker?.register("sw.js").catch(() => notify("This browser can't keep the app for offline use."));
