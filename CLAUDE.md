# AbleCraft: instructions for Claude

## Code reviews

- Every code review ends with its findings in `REVIEW.md`, following that file's
  "Instructions for code reviews": numbered, a row in its Work list under their category, and a
  section in that category's file under `review/` with a Found date (UTC) and a fix. This covers `/code-review`, background reviews and
  reviews done by hand. Findings left only in the chat are not recorded.
- Run `/code-review` with `--max-findings all`, so no finding is dropped.
- When a review's results arrive, add them to `REVIEW.md` and `review/` before doing anything else
  with them; re-check findings already listed instead of adding them twice.
- Keep `REVIEW.md` itself short (rules, progress, Work list): reviews read only its first 150 KB.
- A review only reads. Change code only when a fix is asked for; then fill in the finding's
  **Fixed** date (in its Work list row and its section) and tick its box.
- **Solved findings are removed.** Once a test, CI run or try-out shows a fix works, delete the
  finding's Work list row and its section in `review/`, update the totals and category counts, and
  name the removed numbers and how each was verified in the commit message. Numbers are never
  reused; a fix not yet verified, or only fixed in part, stays listed.

## Git

- Put work on a branch and open a pull request. Push to `main` only when asked for by name.
