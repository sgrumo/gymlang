# gymlang specification

Version 0.2.2, draft. "gymlang" is a working title.

gymlang is a plain-text format for training. One file can hold a plan, a log, or both: you write what you intend to do, and record what you did right under it.

```
# [x] 2026-12-15 Upper A

Bench press: 3x8 80kg @8, rest 2min
  did: 8, 8, 6 @9
Pull-up: 3x6 bw
> Left elbow a bit sore.
```

This reads: on 15 December I did Upper A. Bench press was planned as 3 sets of 8 at 80 kg, RPE 8; I got 8, 8 and 6, the last one at RPE 9. Pull-ups went exactly as written.

## Principles

1. **It looks like a training notebook.** Someone who lifts can read a file without learning the format.
2. **Plan and log share one grammar.** Sets are written the same way in both.
3. **A symbol means one thing.** `@` is always effort, `m` is always metres.
4. **Mistakes are reported, never guessed at.** A typo must not turn into wrong training data.
5. **It can be typed on a phone.** Indentation and letter case never matter.

## Files

Files are UTF-8 text with the extension `.workout`. The format is line-based: every line stands on its own, and blank lines are ignored.

| Line starts with | Meaning |
|---|---|
| `=` | [block](#blocks), such as a week or a phase |
| `#` | [session](#sessions) |
| `*` | [timed group](#timed-groups), such as an AMRAP |
| `>` | [note](#notes-and-comments) |
| `did:` `warmup:` `progress:` | detail of the exercise above |
| `bodyweight:` | [your weight](#bodyweight) on the day of the session |
| anything else | [exercise](#exercises) |

A file may open with YAML front matter between two `---` lines. All keys are optional, and unknown keys are kept.

| Key | Meaning | Example |
|---|---|---|
| `title` | name of the program or log | `Upper / Lower` |
| `author`, `source` | who wrote it, where it came from | `https://example.com/plan` |
| `description` | free text | `Four days, eight weeks` |
| `tags` | list of labels | `[strength, beginner]` |
| `maxes` | one-rep max per exercise, used by `%`; an exact weight with its unit | `{Squat: 140kg}` |
| `aliases` | other names for an exercise, see [Aliases](#aliases) | `{Bench press: [Bench, Panca piana]}` |

## Blocks

`=` opens a block: a week, a phase, or any other group of sessions. It runs until the next block. Blocks don't nest and are optional.

```
= Week 1
```

A block that is the same every week can be written once. `repeat`, after a comma at the end of the line, says how many times it is done, from 2 to 100:

```
= Weeks 1-4, repeat 4
# Upper
Bench press: 3x5 70kg
  progress: linear +2.5kg
```

A repeated block is only a plan. A date, a mark, `did:` or `bodyweight:` in it is an error, because it wouldn't say which week it is about. Record those weeks in a [separate log](#keeping-a-log). The last part of a block's name can't start with the word `repeat`.

## Sessions

`#` opens a session, which runs until the next session or block. Everything after the `#` is optional, in this order: a [mark](#marks), a date, a time, a name.

```
# Upper A
# 2026-12-15 Upper A
# [x] 2026-12-15 18:30 Upper A
```

Dates are `YYYY-MM-DD` and times are 24-hour `HH:MM`. A date alone does not mean the session happened; it may be scheduled.

A first word made of a day, a month and a four-digit year in any other form, such as `15/12/2026`, is an error rather than a name. Two-digit years are not checked, because `5/3/1` is a training program.

Exercises written before any `#` belong to a session with no name, so a file with nothing but exercises is valid.

### Bodyweight

`bodyweight:` records what you weighed on the day of the session. It can stand anywhere in the session, once.

```
# 2026-12-15 Upper
bodyweight: 78.5kg
Pull-up: 3x6 bw+10kg
```

It holds for later sessions too, until the next one. So the [total load](#total-load) here is 88.5 kg, and the log doubles as a history of your weight.

## Exercises

An exercise is a name, a colon, and its sets.

```
Romanian deadlift: 3x8-10 90kg
```

The name is everything before the first `:`. Two names are the same exercise when they match after ignoring case and repeated spaces; session names match in the same way. The sets may be left out, for work that wasn't planned:

```
Dips:
  did: 12, 10, 8, bw
```

### Aliases

The front matter can list other names for an exercise. All of them then stand for the same exercise, with one history and one entry in `maxes`:

```
---
aliases:
  Bench press: [Bench, Panca piana]
---
Panca piana: 3x5 70kg
```

An entry is one name or a list of names. Aliases match as exercise names do, and hold for all files that are read together, such as a program and its log. An alias can't stand for two exercises, or have aliases itself.

If `maxes` has different weights for the same exercise, under two of its names, none of them is used.

### Sets

Sets are a list of items separated by commas. An item describes one or more identical sets, with its parts separated by spaces:

```
Squat: 1x5 120kg @9, 3x8 100kg
```

**Work** comes first. A number before `x` is the number of sets, from 1 to 100; without it, the item is one set. It can be a range, such as `3-4x8`: the sets above the low end are optional. Since results are matched by position, no other sets can follow them on the line. Numbers have at most nine digits.

| Written | Meaning |
|---|---|
| `3x8` | 3 sets of 8 reps |
| `8` | 1 set of 8 reps |
| `3x8-12` | 8 to 12 reps |
| `3x5+` | 5 reps or more |
| `3xmax` | as many reps as possible |
| `3-4x8` | 3 sets of 8 reps, and a fourth if you like |
| `3x10/side` | 10 reps on each side |
| `10/8` | 10 reps on the left side, 8 on the right |
| `3x30s`, `3x30s+`, `3x30s/side`, `30s/25s` | time instead of reps |
| `6x400m`, `20m/side`, `20m/15m` | distance instead of reps |
| `5km 25min` | distance and time together |

Left always comes first. Both sides are plain numbers, in the same unit if they have one. `10/10` is the same as `10/side`.

**Load, effort and the rest** follow in any order. Each may appear once per item. Work can't come after them: `80kg 30s` is an error.

| Written | Meaning |
|---|---|
| `80kg`, `175lb` | weight, in total; the unit is required |
| `12kg each` | one weight in each hand, so 24 kg in total |
| `80%` | percentage of the one-rep max |
| `bw`, `bw+10kg`, `bw-20kg` | bodyweight, with added weight, with assistance |
| `@8` | RPE, from 1 to 10. For reps in reserve, subtract from 10: 2 RIR is `@8` |
| `rest 90s` | rest after each set |
| `tempo 3010` | lowering, pause, lifting, pause; a digit each, or `X` for explosive |

Weight, percentage, effort, time, distance and rest can also be ranges: `60-70kg`, `70-80%`, `@7-8`, `rest 60-90s`. The second number must be the larger.

A plain weight is always the total. For dumbbells or kettlebells in both hands, write the weight of one and `each`. It only goes after a weight, not after `%` or `bw`.

### Values shared by several sets

An item with no work in it applies to every set on the line that doesn't have that value already. At least one item on the line must have work.

```
Bench press: 1x5 100kg, 3x8 80kg, @8, rest 2min
```

All four sets are at RPE 8 with 2 minutes of rest.

The comma matters. In `8, 8, 6, 80kg` every set is at 80 kg; in `8, 8, 6 80kg` only the last one is. Since the second is usually a slip, tools warn when some sets on a line have a load and others don't.

### Units

| Kind | Units |
|---|---|
| Weight | `kg`, `lb` |
| Time | `s`, `min`, `h`, combined as `1min30s`, or clock form `1:30` and `1:05:00` |
| Distance | `m`, `km`, `mi`, `yd` |

`m` is always metres. Because `rest 2m` is such an easy slip, it is an error with its own message.

A space between number and unit is allowed (`80 kg`), and so are spaces around `x` (`3 x 8`). Repeated spaces count as one. `×` is read as `x`, and `–` as `-`.

Decimals use a point: `82.5kg`. A decimal comma would be dangerous, since `82,5kg` could be read as 82 reps and then 5 kg. So a comma directly between two digits is only accepted in a plain list of reps such as `8,8,6`: the item before it must be a whole number alone, or two with a slash such as `10/8`, and the number after it must have no unit. Anything else is an error.

### Supersets

`+` joins an exercise to the one above it. They are done back to back, one set of each in turn.

```
Incline press: 3x10 60kg
+ Cable row: 3x10 55kg, rest 90s
+ Lateral raise: 3x15 8kg each
```

### Warm-up sets

`warmup:` lists warm-up sets, which tools leave out of volume and progression.

```
Squat: 3x5 120kg
  warmup: 5 60kg, 3 90kg, 1 110kg
```

### Timed groups

`*` opens a group of exercises that are done against the clock. The group runs until the next `*`, `#` or `=`. A `*` alone closes it, and normal exercises can follow.

```
# 2026-12-15 Conditioning
* AMRAP 12min
  did: 7 rounds + 12 reps
Pull-up: 5
Push-up: 10
Air squat: 15
*
Plank: 3x30s
```

| Written | Meaning |
|---|---|
| `* AMRAP 12min` | as many rounds as possible in 12 minutes |
| `* EMOM 10min` | every minute on the minute, for 10 minutes |
| `* For time` | one round, as fast as possible |
| `* 5 rounds for time` | 5 rounds, as fast as possible; from 1 to 100 |
| `* For time, cap 10min` | the same, but stop after 10 minutes; also with rounds |

The exercises say what one round holds, and in an EMOM what each minute holds. A mark goes after the `*`: `* [x] AMRAP 12min`.

The result belongs to the whole group, so `did:` goes right under the `*` line, before the first exercise:

| Written | Meaning | Allowed for |
|---|---|---|
| `did: 7 rounds` | full rounds | all; in an EMOM, the minutes completed |
| `did: 7 rounds + 12 reps` | full rounds, and reps of the next one; the `+` is optional | all |
| `did: 45 reps` | less than one round | all |
| `did: 6:42` | the time it took | for time |

An exercise in a timed group has no `did:`, `warmup:` or `progress:` of its own, and is left out of [progression](#progression). Rep schemes such as 21-15-9 and scaled versions can't be written yet; describe them in a note.

## Recording what you did

### Marks

A mark goes before a session, an exercise or a timed group:

| Mark | Meaning |
|---|---|
| `[x]` | done as written |
| `[-]` | skipped |
| `[ ]` | not done yet |

Anything else in square brackets at that place is an error, so that a slip such as `[ x]` isn't taken for a name.

For a superset line, the mark goes after the `+`: `+ [x] Cable row: 3x10 55kg`.

### Results

`did:` records what actually happened, using the same set notation.

```
Bench press: 3x8 80kg @8
  did: 8, 8, 6 @9
```

- Results are exact: no ranges of any kind, sets and rest included, no `+`, no `max`. A failed set is `0`.
- If a set has no load, it takes the load of the planned set in the same position. Extra sets take it from the last planned set. `/side` carries over in the same way, and so does `each`: if the plan says `12kg each`, `did: 8 14kg` means 14 kg each.
- Nothing else carries over. In particular, the planned effort is a target, not a result.
- If the planned load is a range, there is nothing exact to carry over. The load stays unknown and tools warn about it.

### Status

Every exercise is planned, done or skipped. The first rule that applies decides:

1. It has `did:`: **done**, with those sets.
2. It has its own mark: that mark decides.
3. It is in a timed group: the group decides, by the same rules.
4. Its session has a mark: that mark decides.
5. Otherwise: **planned**.

So the quickest way to log is to mark the session `[x]` and add `did:` only where things went differently. A log with no plan works the same way: mark the session and write what you did.

An exercise that is done as written has its planned sets as its result. If those hold a range or a `+`, the result does too: the target was met, but the exact number isn't known. Optional sets are not part of it. An exercise in a timed group has no result, because the group has it.

## Progression

`progress:` says how the load changes next time. There are two rules:

```
Squat: 3x5 100kg
  progress: linear +2.5kg, deload 10% after 3
Dumbbell curl: 3x8-12 12kg each
  progress: double +2kg
```

| Rule | Load goes up when | A failure is |
|---|---|---|
| `linear` | every set reached its target (the low end, for a range) | any set below that |
| `double` | every set reached the top of its range | any set below the bottom of its range |

The load must be exact, in the same unit as the increase: a weight, or bodyweight with or without added weight. `double` needs a range as the target of every set, such as `3x8-12`. `deload` needs a weight. With `each`, the increase is for each weight, not for the total.

### Judging a session

Planned and done sets are compared in order.

- The target is the planned reps. For work without reps it is the distance, and without that the time.
- A set below its planned load is a failure, whatever the reps. So is a missing set. Optional and extra sets don't count.
- Weights are compared in total: `12kg each` is 24 kg.
- Each side is compared on its own: `10/8` misses a target of `10/side`.
- A set done as written reached its target, but for a range only the low end.
- Units are converted to kilograms, metres and seconds, and rounded to three decimals, before comparing. Some results can't be compared: no readable result, a percentage against a weight, a weight against bodyweight, seconds against reps. Unless another set failed, such a session is neither a success nor a failure.

### The next load

The next load is worked out from the last time the exercise was done, starting from the load that was planned then, not the one that was lifted.

- **Increase:** after a success, the increase is added to the load of every set.
- **Deload:** after enough failures in a row, `deload 10% after 3` takes 10% off the load of every set.
- **Keep:** otherwise, the load stays as it is.

Failures in a row are counted back from the last time. The count stops at the first session that wasn't a failure, or that had different planned loads. So it starts again after a deload.

Loads are rounded to three decimals. Rounding to the plates you own is up to the app.

### Which sessions count

- Sessions with the same name form one history, also across files. Sessions without a name form one together. Names match as exercise names do.
- Within it, an exercise is followed by its name, or by its main name if that is an [alias](#aliases). If it appears twice in a session, the first is compared with the first and the second with the second.
- Sessions are ordered by date and time. Within a date, one with no time comes first. A session with no date goes right after the one above it in its file, or before all dated ones if there is none above. Equal ones stay in file order.
- Planned and skipped exercises are passed over, and those in timed groups don't exist for progression.
- A `progress:` line also holds for later sessions, until another one replaces it. It counts even if its own exercise is only planned, so a log can rely on the rule in the program file.
- If the rule doesn't fit the sets planned the last time, the next load is **blocked**: tools say so instead of giving a load.

### The result

Tools that work out next loads produce a list, in the order in which the exercises first appear once the sessions are sorted. Each entry has `session`, `exercise`, `change` and `loads`:

- `session` and `exercise` are names, written as they first appear. An exercise with aliases has its main name, as written in `aliases`. `session` is left out if it has no name.
- `change` is `increase`, `deload`, `keep` or `blocked`.
- `loads` holds one load per planned set, and is left out when blocked.

Exercises with no rule, or never done, are not listed. Files with errors should be fixed first, because a misread line can lead to a wrong load. If the files contradict each other about an alias, there is no list, only the error `bad-alias`.

Anything more elaborate, such as weekly waves, is written out week by week using blocks.

## Total load

The total load of a set is everything that was lifted, as one weight:

| Load | Total |
|---|---|
| `80kg` | the same: 80 kg |
| `12kg each` | both weights: 24 kg |
| `80%` | that part of the one-rep max: 112 kg if it is 140 kg |
| `bw`, `bw+10kg`, `bw-20kg` | the [bodyweight](#bodyweight) with the added weight, or without the assistance: 88.5 kg for `bw+10kg` at 78.5 kg |

- The bodyweight is the last one written up to that session. One in the session itself counts wherever it stands. Later ones are never used, so before the first one the total is unknown. Sessions are ordered [as for progression](#which-sessions-count), also across files.
- The one-rep max comes from `maxes` in the same file as the set.
- The total is in the unit of the bodyweight or the one-rep max, and otherwise in the unit of the load. It is rounded to three decimals.
- The total is also unknown if the set has no load or a range, or if the assistance is more than the bodyweight.

Tools that work out total loads produce a list with one entry for each exercise that has a result, in the order of the sessions. Planned and skipped exercises, warm-up sets and exercises in timed groups are left out. Each entry has:

- `date` and `session`, if the session has them.
- `exercise`, its name as written, or its main name if it has aliases.
- `loads`, one `{value, unit}` for each set of the result, or `null` if the total is unknown.

As with next loads, files with errors should be fixed first, and files that contradict each other about an alias give only the error `bad-alias`.

## Trends

A trend shows how the loads of one exercise change over time. It has a point for each day, worked out from the [total loads](#total-load) of the sets done that day:

- **The heaviest set**: the highest total load.
- **The estimated one-rep max**: the highest estimate from a set of 1 to 12 reps. One rep is the max itself. With more, it is the total load × (1 + reps ÷ 30), known as the Epley formula. So 6 reps at 95 kg give 114 kg.

A few details:

- Sets with an unknown total are left out, and so are sets with 0 reps, because the lift failed. Sessions without a date are left out too.
- Ranges and open ends, such as `8-12` and `5+`, give no estimate. With a number for each side, the higher one counts.
- The effort isn't used, so an easy set gives a low estimate.
- All points of an exercise are in the unit of its latest set. They are converted from the total load and rounded to three decimals.

Tools that work out trends produce a list with one entry for each exercise that has a point, in the order in which the exercises first got one. Each entry has:

- `exercise`, its name as first written, or its main name if it has aliases.
- `points`, in the order of their dates. Each has a `date`, the `heaviest` set as `{value, unit}`, and the estimate as `one_rep_max`, if there is one.

Files with errors and files that contradict each other are treated as for total loads.

## Notes and comments

`>` is a note. It belongs to the nearest exercise, timed group, session or block above it, or to the file if there is none. Consecutive notes stay separate lines. To comment on a whole session, put the note right under the session line, before the first exercise.

`//` starts a comment, at the start of a line or after a space, and runs to the end of the line. Because of the space rule, links such as `https://example.com` are safe. Comments are not part of the data.

## Keeping a log

These are conventions, not grammar.

- **Fill in the plan.** Mark sessions and add `did:` in the program file itself. Good for a program you run once.
- **Keep a journal.** Leave the program, with its `progress:` lines, untouched and copy each session into a log file with its date. Each entry carries its own copy of the plan, so changing the program later doesn't rewrite history.

Tools recognise a session by its name, so keep names stable.

## Data model

Parsers produce this structure. Empty and absent values are left out.

```
file      metadata, notes, blocks, errors, warnings
block     name, repeat, notes, sessions
session   name, date, time, mark, bodyweight, notes, groups, exercises
group     format, time, rounds, cap, mark, status, result, notes
exercise  name, group, superset, mark, status, sets, warmup, result, progress, notes
set       reps, time, distance, per_side, optional, load, effort, rest, tempo
```

- Sessions before any `=` go in a block with no name.
- `mark` is `done`, `skipped` or `open`. `status` is `planned`, `done` or `skipped`.
- `sets`, `warmup` and `result` hold one entry per set: `3x8` becomes three.
- `optional` is `true` on the sets above the low end of a range of sets.
- `superset` is `true` on an exercise joined to the one above it.
- `name` is as written. Tools find the main name in `metadata`, under `aliases`.
- `repeat` is the number of times. The sessions of a repeated block are listed once.
- `bodyweight` is `{value, unit}`, only on the session it is written in.
- `groups` holds the timed groups. `group` on an exercise is the position of its group in that list, from 0.
- `format` is `amrap`, `emom` or `for-time`. The first two have `time`; the last can have `rounds` and `cap`. `time` and `cap` are in seconds.
- The `result` of a group is `{time}`, or `{rounds, reps}`, where `reps` is left out if not given. `45 reps` is `{rounds: 0, reps: 45}`.
- A number is plain (`8`), a range (`{min: 8, max: 12}`), or open-ended (`{min: 5}` for `5+`, `{min: 0}` for `max`). Work can also differ by side (`{left: 10, right: 8}`); `per_side` is then `true` as well.
- `time` and `rest` are in seconds. `distance` is `{value, unit}`.
- `load` is `{value, unit}`, with `each: true` for one in each hand, `{percent}`, or `{bodyweight: true}` with `value` and `unit` for added weight, negative for assistance.
- `progress` is `{rule, increase: {value, unit}, deload: {percent, after}}`.

## Errors and warnings

A parser reports every problem with its line number and carries on. It skips a faulty line, with these rules so that nothing is attached to the wrong place:

- A faulty exercise line takes its details, its notes and the supersets joined to it along.
- A session with a bad mark, date or time still opens. The text from the faulty part on becomes its name, and a bad time takes the date along.
- A block with a bad `repeat` still opens, with the whole text as its name.
- A faulty `*` line takes its whole group along, up to the next `*`, `#` or `=`.
- In a repeated block, a date and a mark are left out, and a `did:` or `bodyweight:` line is skipped.
- With a bad alias, all aliases of the file are ignored.
- Faulty front matter is left out. If it has no closing `---`, only its first line is.
- An exercise or a timed group with a faulty `did:` is done, with no result.
- A set list is reported once, with its first problem from left to right. Only a decimal comma is looked for before everything else.
- With `conflicting-mark`, `did:` wins.
- With `duplicate-line`, the first one wins.

| Error | When |
|---|---|
| `bad-front-matter` | the front matter isn't closed, or isn't a YAML mapping |
| `missing-colon` | an exercise line has no `:` |
| `bad-name` | an exercise has no name, or a reserved one |
| `bad-mark` | square brackets at the place of a mark hold something else |
| `bad-alias` | `aliases` can't be read, or an alias stands for two exercises or has aliases itself; given once, on line 1 |
| `bad-repeat` | `repeat` isn't followed by a number from 2 to 100 |
| `bad-timed` | a `*` line can't be read, or the group's `did:` can't be read or doesn't suit it |
| `bad-item` | part of a set list can't be read, is repeated, or is out of range; or `bodyweight:` doesn't hold one exact weight above 0 |
| `decimal-comma` | a comma sits between digits outside a plain list of reps, or in `bodyweight:` |
| `minutes-as-m` | a number and `m` stand where a time belongs: after `rest`, `AMRAP`, `EMOM` or `cap`, or in the `did:` of a group |
| `inexact-result` | the `did:` of an exercise holds a range, `+` or `max` |
| `no-exercise` | `did:`, `warmup:`, `progress:` or `+` has no exercise above it in the session or timed group |
| `timed-detail` | an exercise in a timed group has `did:`, `warmup:` or `progress:` |
| `duplicate-line` | a second `did:`, `warmup:` or `progress:` for one exercise, `did:` for one group, or `bodyweight:` for one session |
| `conflicting-mark` | an exercise or a timed group marked `[-]` has `did:` |
| `log-in-repeat` | a repeated block holds a date, a mark, `did:` or `bodyweight:`; once per line |
| `bad-date` | a session starts with a date or time that doesn't exist or isn't written `YYYY-MM-DD` and `HH:MM` |
| `bad-progress` | the rule can't be read, or doesn't fit the sets |

| Warning | When |
|---|---|
| `unknown-max` | `%` is used and `maxes` has no usable entry for the exercise, or different ones |
| `unknown-load` | a result has no load because the planned one is a range, or some sets on a line have a load and others don't |
| `undated-result` | a session with no date has an exercise or a timed group that is done, or `bodyweight:` |

Errors and warnings are listed in line order. Each warning is given once per exercise, on the exercise's line; `undated-result` is given once per session, on the session's line, or if there is none, on the first line it is about. For an exercise in a timed group, that is the `*` line.

## Grammar

Extended Backus–Naur form, applied to one line at a time after removing front matter, comments, and spaces at both ends. Keywords and units match in any letter case.

```ebnf
line      = block | session | timed | note | detail | exercise ;

block     = "=", [ name ], [ ",", "repeat", integer ]
          | "=", "repeat", integer ;
session   = "#", [ mark ], [ date, [ time of day ] ], [ name ] ;
timed     = "*", [ [ mark ], format ] ;
note      = ">", text ;
detail    = ( "did" | "warmup" ), ":", sets
          | "did", ":", score                  (* right under a timed line *)
          | "progress", ":", progress
          | "bodyweight", ":", number, ( "kg" | "lb" ) ;
exercise  = [ "+" ], [ mark ], exercise name, ":", [ sets ] ;

mark      = "[x]" | "[-]" | "[ ]" ;
name      = ? any text ? ;
exercise name = ? any text without ":" ? ;

format    = ( "AMRAP" | "EMOM" ), time
          | [ integer, rounds ], "for time", [ ",", "cap", time ] ;
score     = integer, rounds, [ [ "+" ], integer, reps ]
          | integer, reps
          | time ;
rounds    = "round" | "rounds" ;
reps      = "rep" | "reps" ;
time      = ? a duration with no range ? ;

sets      = item, { ",", item } ;
item      = work, { measure | setting }
          | setting, { setting } ;

work      = [ integer, [ "-", integer ], "x" ], amount, [ "/side" ]
          | [ integer, [ "-", integer ], "x" ], sides ;
sides     = integer, "/", integer
          | duration, "/", duration
          | distance, "/", distance ;
amount    = integer, [ "-", integer | "+" ]
          | "max"
          | duration, [ "+" ]
          | measure ;
measure   = duration | distance ;
setting   = load | effort | rest | tempo ;

load      = number, [ "-", number ], ( "kg" | "lb" ), [ "each" ]
          | number, [ "-", number ], "%"
          | "bw", [ ( "+" | "-" ), number, ( "kg" | "lb" ) ] ;
effort    = "@", number, [ "-", number ] ;
rest      = "rest", duration ;
tempo     = "tempo", 4 * ( digit | "X" ) ;

duration  = number, [ "-", number ], ( "s" | "min" | "h" )
          | [ integer, "h" ], [ integer, "min" ], [ integer, "s" ]   (* at least two *)
          | integer, ":", digit, digit, [ ":", digit, digit ] ;
distance  = number, [ "-", number ], ( "m" | "km" | "mi" | "yd" ) ;

progress  = ( "linear" | "double" ), "+", number, ( "kg" | "lb" ),
            [ ",", "deload", number, "%", "after", integer ] ;

number    = integer, [ ".", digit, { digit } ] ;
integer   = digit, { digit } ;
```

`did`, `warmup`, `progress` and `bodyweight` are reserved and can't be exercise names. For general warm-up work, use a name such as `Easy bike: 10min`.

## Not covered yet

These are left out of 0.2 on purpose.

1. **Referring to another session or file.** `repeat` covers weeks that are the same. A program that changes from week to week is written out.
2. **Rep schemes and scaling in timed groups**, such as 21-15-9, alternating minutes in an EMOM, or a lighter version of a named workout. WODCraft covers more of CrossFit.

## Changes

### 0.2.2

- No new syntax. The spec now says how to work out [trends](#trends).

### 0.2.1

- No new syntax. The spec now says how to work out the [total load](#total-load).
- Different weights in `maxes` for the same exercise are no longer used.

### 0.2

- A plain weight is now the total. `12kg each` is one in each hand. In 0.1 it was up to the writer, so add `each` to dumbbell exercises in older files.
- New: different reps per side (`10/8`), ranges of sets (`3-4x8`), `aliases`, `repeat`, `bodyweight:` and timed groups.
- `bodyweight` is now a reserved name, and a line that starts with `*` is no longer an exercise.
