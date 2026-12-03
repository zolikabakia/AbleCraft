# AbleCraft: instructions for Claude

## Code reviews

- Every code review ends with its findings in `REVIEW.md`, following that file's
  "Instructions for code reviews": numbered, in the Work list under their category, each with a
  section, a Found date (UTC) and a fix. This covers `/code-review`, background reviews and
  reviews done by hand. Findings left only in the chat are not recorded.
- Run `/code-review` with `--max-findings all`, so no finding is dropped.
- When a review's results arrive, add them to `REVIEW.md` before doing anything else with them;
  re-check findings already listed instead of adding them twice.
- A review only reads. Change code only when a fix is asked for; then fill in the finding's
  **Fixed** date and tick its box, and its **Verified** date once a test, CI run or try-out shows
  it works.

## Git

- Put work on a branch and open a pull request. Push to `main` only when asked for by name.
