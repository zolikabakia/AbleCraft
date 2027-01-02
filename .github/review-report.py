#!/usr/bin/env python3
"""Turn `cargo clippy --message-format=json` and `cargo audit --json` output into a Markdown
fix list for this project's own code (vendor/ is skipped).

    python review-report.py clippy.json [audit.json] > report.md

CLIPPY_STATUS: clippy's exit status (when it isn't 0 and no error was found in this project's
own code, the report says clippy failed, not "0 findings"). FULL_REPORT: a file to write
the whole list to when the report has to be cut to fit an issue.
The tests run in the workflow's separate `tests` job; their result is on the run's page, not
in this report.
"""
import collections
import glob
import json
import os
import sys
from urllib.parse import quote

# GitHub issue bodies hold 65536 characters
LIMIT = 60000
# lints that point at likely bugs or dead code rather than style: listed first
FIRST = {"error", "dead_code", "unused_variables", "unused_imports", "unused_mut", "unreachable_code",
         "clippy::neg_cmp_op_on_partial_ord", "clippy::approx_constant", "clippy::drop_non_drop",
         "clippy::excessive_precision", "clippy::int_plus_one", "clippy::manual_clamp",
         "clippy::suspicious_arithmetic_impl", "clippy::float_cmp", "clippy::unwrap_used",
         "clippy::indexing_slicing", "clippy::cast_possible_truncation", "clippy::let_underscore_future",
         "clippy::await_holding_lock", "clippy::mut_from_ref", "clippy::not_unsafe_ptr_arg_deref",
         "clippy::uninit_vec", "clippy::while_immutable_condition", "clippy::never_loop"}


def one_line(text):
    """`text` as an entry of a list holds it: the compiler's has line breaks now and then, which split the
    entry over several (#1871)."""
    return " ".join(str(text).split())


def clippy(path):
    seen, items = set(), []
    for line in open(path, encoding="utf-8", errors="replace"):
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("reason") != "compiler-message":
            continue
        msg = m["message"]
        if msg.get("level") not in ("warning", "error"):
            continue
        spans = [s for s in msg.get("spans", []) if s.get("is_primary")]
        if not spans:
            continue
        s = spans[0]
        f = s["file_name"].replace("\\", "/")
        if f.startswith(("vendor/", "/")) or "/vendor/" in f or "registry/src" in f:
            continue
        code = (msg.get("code") or {}).get("code") or msg["level"]
        key = (code, f, s["line_start"], msg["message"])
        if key in seen:
            continue
        seen.add(key)
        fix = ""
        for c in msg.get("children", []):
            if c.get("level") != "help" or c["message"].startswith(("for further information", "to override", "`#[warn")):
                continue
            sug = [x.get("suggested_replacement") for x in c.get("spans", []) if x.get("suggested_replacement") is not None]
            one = sug[0].strip() if sug else ""
            fix = one_line(c["message"]) + (f": `{one[:100]}`" if one and "\n" not in one and "`" not in one else "")
            break
        items.append({"code": code, "level": msg["level"], "file": f, "line": s["line_start"], "msg": one_line(msg["message"]), "fix": fix})
    return items


def audit(path):
    try:
        d = json.load(open(path, encoding="utf-8"))
    except (OSError, ValueError):
        return None
    out = []
    for v in d.get("vulnerabilities", {}).get("list", []):
        a, p = v["advisory"], v["package"]
        fixed = ", ".join(v.get("versions", {}).get("patched", [])) or "no fixed version yet"
        out.append(f"- [ ] **{p['name']} {p['version']}**: {a['id']} {one_line(a['title'])} (fix: upgrade to {fixed})")
    for kind, lst in (d.get("warnings") or {}).items():
        for w in lst:
            a, p = w.get("advisory") or {}, w.get("package") or {}
            out.append(f"- [ ] **{p.get('name')} {p.get('version')}**: {kind} {a.get('id', '')} {one_line(a.get('title') or '')}".rstrip())
    return out


def open_list():
    """The findings list: ISSUES(N).md, N being how many findings it holds."""
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    found = sorted(os.path.basename(p) for p in glob.glob(os.path.join(here, "ISSUES(*).md")))
    return found[0] if found else "ISSUES(N).md"


def main():
    items = clippy(sys.argv[1])
    # (a clippy that failed with nothing to say didn't run: never "0 findings" - #101; nor one
    # whose only errors are outside this project's code - a vendored crate that stopped
    # compiling, a message with no place - which never reached the code: its count isn't one - #691)
    status = os.environ.get("CLIPPY_STATUS", "0").strip()
    ran = status in ("", "0") or any(i["level"] == "error" for i in items)
    adv = audit(sys.argv[2]) if len(sys.argv) > 2 else None
    repo, sha = os.environ.get("GITHUB_REPOSITORY", ""), os.environ.get("GITHUB_SHA", "")[:7]
    errors = sum(1 for i in items if i["level"] == "error")
    branch = os.environ.get("GITHUB_REF_NAME", "")
    issues = open_list()
    # (a # or % in a branch's name ends or changes an address - #1676)
    at = quote(branch or "main")
    out = ["<!-- automated review -->", f"# Automated review: fix list{f' ({branch})' if branch else ''}", ""]
    out.append(f"Updated by the Review workflow{f' for commit `{sha}`' if sha else ''}{f' on branch `{branch}`' if branch else ''}. "
               f"Manual review findings are in [{issues}](https://github.com/{repo}/blob/{at}/{quote(issues)}); fixed and verified ones in [FIXED.md](https://github.com/{repo}/blob/{at}/FIXED.md)." if repo else f"Manual review findings are in {issues}; fixed and verified ones in FIXED.md.")
    out.append("")
    lints = (f"**{len(items)} lint findings** ({errors} errors) in this project's own code (checked on Linux: code for Windows or macOS only can show as unused); "
             if ran else f"**clippy failed** (status {status}) before linting this project's own code, or on errors outside it (a dependency, the toolchain: see the run's log), so there is no lint list this time; ")
    out.append(lints
               + ("**no known vulnerable dependencies**." if adv == [] else
                  f"**{len(adv)} dependency advisories**." if adv else "dependency audit did not run."))
    out.append("")
    if adv:
        out += ["## Dependencies (cargo audit)", ""] + adv + [""]
    by = collections.Counter(i["code"] for i in items)
    if by:
        out += ["## Lints by kind", "", "| Lint | Count |", "|---|---|"]
        out += [(f"| **`{c}`** | {n} |" if c in FIRST else f"| `{c}` | {n} |") for c, n in sorted(by.items(), key=lambda x: (x[0] not in FIRST, -x[1]))]
        out.append("")
        out += ["## Fix list", "", "Likely bugs first (**bold** in the table), then the most frequent kinds. `cargo clippy --fix` applies the machine-fixable ones.", ""]
    rank = [c for c, _ in by.most_common()]
    rank = [c for c in rank if c in FIRST] + [c for c in rank if c not in FIRST]
    order = {c: k for k, c in enumerate(rank)}
    items.sort(key=lambda i: (i["level"] != "error", order[i["code"]], i["file"], i["line"]))
    url = f"https://github.com/{repo}/blob/{os.environ.get('GITHUB_SHA', 'main')}" if repo else ""
    # (cur: the last heading in the cut report; cur_full: in the full one, which has every item -
    # a kind that never fit got a heading above each of its lines there - #564)
    cur, cur_full, body, full, cut = None, None, [], [], 0
    # (each line counted with its newline, and a kind's heading only with its first item that
    # fits: a cut-off list kept empty headings - #108)
    size = sum(len(x) + 1 for x in out)
    for i in items:
        loc = f"{i['file']}:{i['line']}"
        link = f"[{loc}]({url}/{i['file']}#L{i['line']})" if url else f"`{loc}`"
        line = f"- [ ] {link}: {i['msg']}" + (f" (fix: {i['fix']})" if i["fix"] else "")
        if i["code"] != cur_full:
            full.append(f"\n### `{i['code']}`\n")
            cur_full = i["code"]
        full.append(line)
        head = f"\n### `{i['code']}`\n" if i["code"] != cur else None
        need = len(line) + 1 + (len(head) + 1 if head else 0)
        if size + need > LIMIT:
            cut += 1
            continue
        if head:
            body.append(head)
            cur = i["code"]
        body.append(line)
        size += need
    out += body
    if cut:
        # (the whole list is written to its own file, uploaded with the run: the note pointed
        # to a full list that was the same cut-off report - #14)
        where = os.environ.get("FULL_REPORT")
        if where:
            with open(where, "w", encoding="utf-8") as f:
                f.write("\n".join(out[: len(out) - len(body)] + full) + "\n")
            out += ["", f"... and {cut} more: the whole list is `{os.path.basename(where)}` in the run's `review-report` artifact."]
        else:
            out += ["", f"... and {cut} more, left out to fit."]
    print("\n".join(out))


if __name__ == "__main__":
    main()
