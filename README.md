# gymlang

gymlang is a plain-text format for workouts. You write what you plan to do, and record what you did right under it. It's inspired by [Cooklang](https://cooklang.org), which does the same for recipes.

```
# 2026-12-15 Upper
Bench press: 3x5 70kg @8, rest 3min
  progress: linear +2.5kg, deload 10% after 3
  did: 5, 5, 5
Pull-up: 3x6-10 bw, rest 2min
  progress: double +2.5kg
  did: 9, 8, 6
> Left elbow a bit sore.
```

On 15 December the plan for bench press was 3 sets of 5 at 70 kg, at an effort (RPE) of 8, and all of them went well. Pull-ups were 3 sets of 6 to 10 at bodyweight. From this file, the command-line tool works out what to lift next:

```
Upper, Bench press: up to 72.5kg
Upper, Pull-up: stay at bw
```

It can also [draw a chart](#see-your-progress) of how each exercise changes over time.

> **Status:** version 0.2, a draft. The format can still change.

## Why plain text

- **It's yours.** Your training history is a file you can read, search, back up and edit anywhere.
- **It's quick to type.** Indentation and letter case don't matter, so it works on a phone too.
- **It doesn't guess.** `82,5kg` or `rest 2m` is an error with an explanation, not a wrong number in your log.

## The format at a glance

| You write | It means |
|---|---|
| `= Week 1`, `= Weeks 1-4, repeat 4` | a block of sessions, and one that is done 4 times |
| `# 2026-12-15 Upper` | a session, with an optional date and name |
| `# [x] 2026-12-15 Upper` | a session done as planned; `[-]` means skipped |
| `Squat: 3x5 100kg` | an exercise with its sets |
| `+ Row: 3x10 40kg` | a superset with the exercise above |
| `* AMRAP 12min` | a timed group; also `EMOM 10min` and `5 rounds for time` |
| `3x8-12`, `5+`, `max` | a range of reps, at least 5, as many as possible |
| `3-4x8` | 3 sets, and a fourth if you like |
| `30s`, `400m` | time, distance |
| `10/side`, `10/8` | reps on each side, 10 left and 8 right |
| `80kg`, `12kg each` | a weight in total, one in each hand |
| `80%`, `bw+10kg` | part of your one-rep max, bodyweight plus 10 kg |
| `@8`, `rest 90s`, `tempo 3010` | effort (RPE), rest, tempo |
| `did:`, `warmup:`, `progress:` | what you did, the warm-up, how the load changes |
| `bodyweight: 78.5kg` | what you weighed that day |
| `> text`, `// text` | a note, a comment |

[SPEC.md](SPEC.md) has the full rules. There are longer files in [examples](examples): a [program](examples/upper-lower.workout), a [training log](examples/journal.workout), a [running log](examples/running.workout) and [timed workouts](examples/conditioning.workout).

## Try it

You need [Rust](https://rustup.rs) 1.99 or later, and [Task](https://taskfile.dev) for these short commands. They work from any folder in the repository:

| Command | What it does |
|---|---|
| `task check -- FILE...` | finds mistakes; prints nothing if there are none |
| `task next -- FILE...` | works out the next loads, from a program and a log |
| `task loads -- FILE...` | works out what you lifted in total, with your bodyweight and both hands included |
| `task chart -- FILE...` | writes `trends.html`, a page with a chart for each exercise |
| `task json -- FILE` | prints the parsed file as JSON |

For example:

```bash
task next -- examples/upper-lower.workout examples/journal.workout
```

Without Task, run the tool with Cargo from the `rust` folder. The options are `--next`, `--loads`, `--chart` and `--json`, and with no option it checks the files:

```bash
cargo run -- --next ../examples/upper-lower.workout ../examples/journal.workout
```

`--chart` prints the page, so save it to a file:

```bash
cargo run -- --chart ../examples/journal.workout > trends.html
```

## See your progress

```bash
task chart -- examples/journal.workout
```

Open `trends.html` in a browser. For each exercise it shows the heaviest set and the estimated one-rep max of every day you did it. Give it all your logs at once to see the whole history.

- **It's private.** The page works offline, and your data stays on your computer.
- **It needs dates and weights.** Sessions without a date aren't shown, and exercises without a known weight, such as planks and runs, are only listed by name. For `bw`, write down your `bodyweight:` at least once.
- **The one-rep max is an estimate**, from sets of 1 to 12 reps. It doesn't look at the effort, so an easy week shows up as a dip.

The [spec](SPEC.md#trends) has the exact rules.

## On your phone

There is a small app for the gym at **[sgrumo.github.io/gymlang](https://sgrumo.github.io/gymlang/)**. It runs the same parser as the command-line tool and works offline. To install it, open it on your phone and choose *Add to Home Screen* in the browser's menu.

- **Train** lists the sessions of your program. Start one, and it goes into your log with the next loads filled in. Then type what you did under each exercise.
- **Log** and **Program** are the two files themselves, with mistakes explained as you type. To start a new program, use *Clear* in **Program**: your log stays as it is.
- **Trends** shows the charts.

Your files stay in the browser of that device. The app sends nothing anywhere, so nothing is backed up either: use *Save a copy* now and then, and *Open* to put a file back or to bring in one you already have.

You can dictate what you did with the microphone of your phone's keyboard, in English or Italian. Say *five, five and four at eighty kilos* or *tre serie da otto a sessanta chili*, and the app offers it in gymlang: `5, 5, 4, 80kg` or `3x8 60kg`. Tap it if it's right. If any word isn't clear, the app says so instead of guessing.

Percentages are written into the log as weights, rounded to 0.5 kg or 1 lb, if the program has your one-rep max.

The code is in [web](web). To run it on your computer you also need [wasm-pack](https://github.com/wasm-bindgen/wasm-pack) and Python:

```bash
task web
```

After a change, close the app's tab and open it again to see the new version. Every push to `main` that passes the checks is published.

## Write your own parser

The format doesn't belong to one program. If you build a parser in another language, the shared tests show whether it agrees with the others:

- [tests/canonical.yaml](tests/canonical.yaml): what a file means, and which mistakes to report
- [tests/progression.yaml](tests/progression.yaml): what the next loads are
- [tests/total-load.yaml](tests/total-load.yaml): what was lifted in total
- [tests/trends.yaml](tests/trends.yaml): how the loads change over time

The [Rust crate](rust) is the reference. It isn't on crates.io yet. To work on it, `task ci` runs the same checks as GitHub, and `task` lists every command.

## Not covered yet

Some things are left out on purpose for now, such as rep schemes like 21-15-9. The [list](SPEC.md#not-covered-yet) is in the spec, next to [what changed](SPEC.md#changes) in each version. Ideas are welcome in the [issues](https://github.com/sgrumo/gymlang/issues).

## Licence

[MIT](LICENSE)
