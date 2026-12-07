#!/usr/bin/env python3
"""Turn `cargo clippy --message-format=json` and `cargo audit --json` output into a Markdown
fix list for this project's own code (vendor/ is skipped).

    python review-report.py clippy.json [audit.json] > report.md
"""
import collections
import json
import os
import sys

LIMIT = 60000
# lints that point at likely bugs or dead code rather than style: listed first
FIRST = {"error", "dead_code", "unused_variables", "unused_imports", "unused_mut", "unreachable_code",
         "clippy::neg_cmp_op_on_partial_ord", "clippy::approx_constant", "clippy::drop_non_drop",
         "clippy::excessive_precision", "clippy::int_plus_one", "clippy::manual_clamp",
         "clippy::suspicious_arithmetic_impl", "clippy::float_cmp", "clippy::unwrap_used",
         "clippy::indexing_slicing", "clippy::cast_possible_truncation", "clippy::let_underscore_future",
         "clippy::await_holding_lock", "clippy::mut_from_ref", "clippy::not_unsafe_ptr_arg_deref",
         "clippy::uninit_vec", "clippy::while_immutable_condition", "clippy::never_loop"}  # GitHub issue bodies hold 65536 characters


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
            fix = c["message"] + (f": `{one[:100]}`" if one and "\n" not in one and "`" not in one else "")
            break
        items.append({"code": code, "level": msg["level"], "file": f, "line": s["line_start"], "msg": msg["message"], "fix": fix})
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
        out.append(f"- [ ] **{p['name']} {p['version']}**: {a['id']} {a['title']} (fix: upgrade to {fixed})")
    for kind, lst in (d.get("warnings") or {}).items():
        for w in lst:
            a, p = w.get("advisory") or {}, w.get("package") or {}
            out.append(f"- [ ] **{p.get('name')} {p.get('version')}**: {kind} {a.get('id', '')} {a.get('title', '')}".rstrip())
    return out


def main():
    items = clippy(sys.argv[1])
    adv = audit(sys.argv[2]) if len(sys.argv) > 2 else None
    repo, sha = os.environ.get("GITHUB_REPOSITORY", ""), os.environ.get("GITHUB_SHA", "")[:7]
    errors = sum(1 for i in items if i["level"] == "error")
    branch = os.environ.get("GITHUB_REF_NAME", "")
    out = ["<!-- automated review -->", f"# Automated review: fix list{f' ({branch})' if branch else ''}", ""]
    out.append(f"Updated by the Review workflow{f' for commit `{sha}`' if sha else ''}{f' on branch `{branch}`' if branch else ''}. "
               f"Manual review findings are in [ISSUES.md](https://github.com/{repo}/blob/{branch or 'main'}/ISSUES.md); fixed and verified ones in [FIXED.md](https://github.com/{repo}/blob/{branch or 'main'}/FIXED.md)." if repo else "Manual review findings are in ISSUES.md; fixed and verified ones in FIXED.md.")
    out.append("")
    out.append(f"**{len(items)} lint findings** ({errors} errors) in this project's own code (checked on Linux: code for Windows or macOS only can show as unused); "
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
    cur, body, cut = None, [], 0
    for i in items:
        if i["code"] != cur:
            cur = i["code"]
            body.append(f"\n### `{cur}`\n")
        loc = f"{i['file']}:{i['line']}"
        link = f"[{loc}]({url}/{i['file']}#L{i['line']})" if url else f"`{loc}`"
        line = f"- [ ] {link}: {i['msg']}" + (f" (fix: {i['fix']})" if i["fix"] else "")
        if sum(map(len, out)) + sum(map(len, body)) + len(line) > LIMIT:
            cut += 1
            continue
        body.append(line)
    out += body
    if cut:
        out += ["", f"... and {cut} more (full list in the run's `review-report` artifact)."]
    print("\n".join(out))


if __name__ == "__main__":
    main()
