# AbleCraft: instructions for Claude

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

## Git

- Put work on a branch and open a pull request. Push to `main` only when asked for by name.
