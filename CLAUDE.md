# AbleCraft: instructions for Claude

## Say what is happening and why (briefly)

- Before each step, one line: what you are doing and why.
- When waiting (a build, tests, a check), say what is running and roughly how long it takes.
- End each turn with at most 10 lines: what changed, how it was verified, what is next or blocked.
- The builder conversation is cleared now and then to keep jobs starting fast. Keep the state in
  files (`ISSUES(N).md`, `FIXED.md`, `review/`, the handoff), not in the chat: read them first each turn.

## Goal: completely onto CraftLibs

- Work through "Task list: completely onto craft-libs" at the end of
  `docs/CRAFT-LIBS-REFACTOR.md`, top down, when no other task is given. The look may become
  CraftLibs'; the sound may not change. Why: one library for everything, shared with the other Craft apps.

## CraftLibs progress

- End each job's summary with one CraftLibs line: the pinned commit, what moved onto it this job,
  and what is left (from `docs/CRAFT-LIBS-REFACTOR.md`). Keep that file and the README's
  "How it's built" section current. Why: the person follows the move onto CraftLibs.

## Screenshots on GitHub

- `README.md` shows the main views (Session, Arrangement, devices, browser) in `docs/images/`,
  each both empty (no Set loaded) and with a Set loaded (the Feature Showcase demo). Take them
  from AbleCraft itself (`--screenshot`) and retake them when what they show changes.
  Why: GitHub visitors judge the project by them.

## Keep the project folder small (clear up what is no longer needed)

Why: Craft Anything reads the project folder before every job, so extra build output and leftovers
slow every start (AudioCraft's ~50 GB of `target-*` folders made it take 7-14 minutes).

- Only `target/` may hold build output inside this folder. Any other build dir goes to
  `../AbleCraft-build/`; never create a `target-*` folder here.
- Scratch scripts (`target/e*.py`, `m*.json`, `how*.json`, `*.bak`), test outputs and screenshots are
  deleted at the end of the turn once nothing needs them.
- When `target/` passes 30 GB, run `cargo clean` at the end of a turn and say so (the next build is a full one).

## Code reviews

- Every code review ends with its findings in `ISSUES(N).md` (N: how many findings it holds;
  renamed with `git mv` whenever that changes, its links in `FIXED.md` and `review/` with it), following that file's
  "Instructions for code reviews": numbered, a row in its Work list under their category, and a
  section in that category's file under `review/` with a Found date (UTC) and a fix. This covers `/code-review`, background reviews and
  reviews done by hand. Findings left only in the chat are not recorded.
- Run `/code-review` with `--max-findings all`, so no finding is dropped.
- When a review's results arrive, add them to `ISSUES(N).md` and `review/` before doing anything else
  with them; re-check findings already listed instead of adding them twice.
- Keep `ISSUES(N).md` itself short (rules, progress, Work list): reviews read only its first 150 KB.
- A review only reads. Change code only when a fix is asked for; then fill in the finding's
  **Fixed** date (in its Work list row and its section) and tick its box.
- **Two lists: `ISSUES(N).md` and `FIXED.md`.** Only fixed and verified findings go in `FIXED.md`.
  Once a test, CI run or try-out shows a fix works (reading the code is not enough), delete the
  finding's Work list row in `ISSUES(N).md` and its section in `review/`, add its row to `FIXED.md`
  with how it was verified, update the counts in both files, and name the moved numbers and how
  each was verified in the commit message. Numbers are never reused; a fix not yet verified, or
  only fixed in part, stays in `ISSUES(N).md`.
- **Whoever fixes a finding never validates it** (the person, 2026-12-18). The builder making a
  fix only marks it Fixed (date, box ticked) and names the test that should prove it in a
  "To verify" line; it never moves the finding to `FIXED.md`. Only a separate review, or the
  person, checks the proof and moves it.

## Git

- Commit every finished change and push it to `main` straight away, so GitHub always matches this
  folder (the person's decision, 2026-12-13). No branches or pull requests.
- Commit only when the build and tests pass. Never commit secrets, `craft.json.bak`, `attachments/`
  or `questions.json`.
