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

> **Status:** version 0.1, a draft. The format can still change.

## Why plain text

- **It's yours.** Your training history is a file you can read, search, back up and edit anywhere.
- **It's quick to type.** Indentation and letter case don't matter, so it works on a phone too.
- **It doesn't guess.** `82,5kg` or `rest 2m` is an error with an explanation, not a wrong number in your log.

## The format at a glance

| You write | It means |
|---|---|
| `= Week 1` | a block of sessions, such as a week |
| `# 2026-12-15 Upper` | a session, with an optional date and name |
| `# [x] 2026-12-15 Upper` | a session done as planned; `[-]` means skipped |
| `Squat: 3x5 100kg` | an exercise with its sets |
| `+ Row: 3x10 40kg` | a superset with the exercise above |
| `3x8-12`, `5+`, `max` | a range of reps, at least 5, as many as possible |
| `30s`, `400m`, `10/side` | time, distance, reps on each side |
| `80kg`, `80%`, `bw+10kg` | load: a weight, part of your one-rep max, bodyweight plus 10 kg |
| `@8`, `rest 90s`, `tempo 3010` | effort (RPE), rest, tempo |
| `did:`, `warmup:`, `progress:` | what you did, the warm-up, how the load changes |
| `> text`, `// text` | a note, a comment |

[SPEC.md](SPEC.md) has the full rules. There are longer files in [examples](examples): a [program](examples/upper-lower.workout), a [training log](examples/journal.workout) and a [running log](examples/running.workout).

## Try it

The command-line tool needs [Rust](https://rustup.rs) 1.99 or later. From the `rust` folder:

Check a file for mistakes. It prints nothing if there are none:

```bash
cargo run -- ../examples/journal.workout
```

Work out the next loads from a program and a log:

```bash
cargo run -- --next ../examples/upper-lower.workout ../examples/journal.workout
```

Print the parsed file as JSON:

```bash
cargo run -- --json ../examples/journal.workout
```

## Write your own parser

The format doesn't belong to one program. If you build a parser in another language, the shared tests show whether it agrees with the others:

- [tests/canonical.yaml](tests/canonical.yaml): what a file means, and which mistakes to report
- [tests/progression.yaml](tests/progression.yaml): what the next loads are

The [Rust crate](rust) is the reference. It isn't on crates.io yet.

## Open questions

Some things are left out on purpose for now, such as different reps per side and whether a dumbbell weight means one or the pair. The [full list](SPEC.md#open-questions) is in the spec, and ideas are welcome in the [issues](https://github.com/sgrumo/gymlang/issues).

## Licence

[MIT](LICENSE)
