#!/usr/bin/env python3
"""English UI text -> the same text in another UI language, for docs-screenshots.

    l10n.py <locales dir> <lang> <english text>...

The shots wait for and click on English labels. For each argument this prints
one line: the candidates to look for on screen, tab-separated, best first,
the argument itself always last (fixture data such as commit messages or
branch names is never translated). The argument can be, in that order of
preference: a whole English message; a message with its placeholders filled
in ("Ignore 'planet.rs'"); the start of a message (a label the UI truncates,
or one with a placeholder after it: the start, or the longest fixed part, of
the translation); the fixed text after a placeholder ("keep their id");
or a label with a decoration around it ("[ ] Changes", "Open in ▾").
Ambiguous English (one text, several messages) gives several candidates.
"""
import re
import sys
import tomllib
import unicodedata
from pathlib import Path

TERM = re.compile(r"\{\$(\^?)([A-Za-z_]+)\}")
DECO = re.compile(r"^((?:\[[ x]\] |// |\+ |✦ |\] |\s+)?)(.*?)((?: ▾| \(|:| /)?\s*)$")
ARG = re.compile(r"\{[a-z_][a-z0-9_]*\}")


def load(path):
    with open(path, "rb") as f:
        return tomllib.load(f)


def term_forms(terms, name):
    """Every spelling of a term (git and local vocabulary, pull/merge host words)."""
    t = terms.get(name.lower())
    if t is None:
        return []
    out = []

    def walk(v):
        if isinstance(v, str):
            out.append(v)
        elif isinstance(v, dict):
            for x in v.values():
                walk(x)

    walk(t.get("git", t) if isinstance(t, dict) else t)
    return list(dict.fromkeys(out))


def expand(s, terms):
    """All renderings of a message (one per term spelling), placeholders kept."""
    outs = [s]
    for _ in range(4):
        nxt = []
        changed = False
        for o in outs:
            m = TERM.search(o)
            if not m:
                nxt.append(o)
                continue
            changed = True
            title, name = m.group(1), m.group(2)
            forms = term_forms(terms, name) or [name]
            for f in forms:
                if title:
                    f = " ".join(w[:1].upper() + w[1:] for w in f.split(" "))
                elif name.isupper() and len(name) > 1:
                    f = f.upper()
                elif name[:1].isupper():
                    f = f[:1].upper() + f[1:]
                nxt.append(o[: m.start()] + f + o[m.end() :])
        outs = nxt
        if not changed:
            break
    return [o.replace("{{", "{").replace("}}", "}") for o in outs]


def flatten(d, prefix=""):
    """key path -> message (str); plural/vocabulary tables become key.variant."""
    for k, v in d.items():
        if k in ("_meta", "term"):
            continue
        p = f"{prefix}.{k}" if prefix else k
        if isinstance(v, str):
            yield p, v
        elif isinstance(v, dict):
            yield from flatten(v, p)


def literal_prefix(s):
    m = ARG.search(s)
    return (s[: m.start()] if m else s).rstrip()


def cut(s, cells):
    """The start of `s` that fits in `cells` terminal cells (CJK takes two)."""
    out, w = "", 0
    for c in s:
        w += 2 if unicodedata.east_asian_width(c) in ("W", "F") else 1
        if w > cells:
            break
        out += c
    return out.rstrip()


def anchor_of(s):
    """The text of a message to look for: its start, or its longest fixed part
    when it starts with a placeholder ("{agent} に送信する内容を確認")."""
    lp = literal_prefix(s).strip()
    if len(lp) >= 2:
        return lp
    parts = sorted((p.strip() for p in ARG.split(s)), key=len, reverse=True)
    return parts[0] if parts else ""


def main():
    locales, lang, wanted = Path(sys.argv[1]), sys.argv[2], sys.argv[3:]
    en = load(locales / "en.toml")
    xx = load(locales / f"{lang}.toml") if lang != "en" else en
    en_terms, xx_terms = en.get("term", {}), xx.get("term", {})
    xx_flat = dict(flatten(xx))
    pairs = []  # (english rendering, [translated renderings])
    for key, ev in flatten(en):
        # a plain message in one catalog can be a vocabulary (git/local) or
        # plural (one/other...) table in the other
        base = key.rsplit(".", 1)[0]
        tried = [key, key + ".git", key + ".other", key + ".one", base, base + ".git", base + ".other"]
        xvs = [xx_flat[k] for k in tried if k in xx_flat]
        if not xvs:
            continue
        # the git vocabulary (default) first, the local one too
        xv = xvs[0]
        if key + ".local" in xx_flat and key + ".git" in xx_flat:
            xvs.append(xx_flat[key + ".local"])
        xs = [x for v in dict.fromkeys(xvs) for x in expand(v, xx_terms)]
        for e in expand(ev, en_terms):
            pairs.append((e, xs))
    def upcase(x):
        # Turkish dotted capitals, and the plain upper() some headings use
        if lang == "tr":
            return [x.replace("i", "İ").replace("ı", "I").upper(), x.upper()]
        return [x.upper()]

    def translate(want):
        cands = []
        exact = [xs for e, xs in pairs if e == want]
        upper = False
        if not exact and want.isupper():
            # headings the UI upper-cases ("OPEN REPOSITORIES")
            exact = [xs for e, xs in pairs if e.upper() == want]
            upper = True
        for xs in exact:
            for x in xs:
                x = anchor_of(x) if ARG.search(x) else x
                cands.extend(upcase(x) if upper else [x])
        if not exact:
            # a message with its placeholders filled in ("Ignore 'planet.rs'")
            for e, xs in pairs:
                if "{" not in e or not ARG.search(e):
                    continue
                lit = len(ARG.sub("", e).strip())
                if lit < 4 or len(e) > 3 * len(want):
                    continue
                names = ARG.findall(e)
                rx = "".join(
                    re.escape(part) + ("(.+?)" if i < len(names) else "")
                    for i, part in enumerate(ARG.split(e))
                )
                up = want.isupper()
                m = re.fullmatch(rx, want, re.I if up else 0)
                if not m:
                    continue
                # values with spaces only when the fixed text carries the match
                if lit < len(want) // 2 and any(" " in g for g in m.groups()):
                    continue
                vals = dict(zip(names, m.groups()))
                for x in xs:
                    x = ARG.sub(lambda a: vals.get(a.group(0), a.group(0)), x)
                    cands.extend(upcase(x) if up else [x])
        if not exact and len(want) >= 4:
            # the English label is the start of a longer message
            pre = [xs for e, xs in pairs if e.startswith(want) and ARG.sub("", e) != ""]
            for xs in pre[:6]:
                for x in xs:
                    lp = anchor_of(x.split("|")[0])
                    if lp:
                        cands.append(cut(lp, max(len(want), 3)))
        if not cands and len(want) >= 6:
            # the fixed text after a placeholder ("keep their id" of
            # "..., {same} keep their id."): the text after the same
            # placeholder in the translation
            for e, xs in pairs:
                if want not in e or not ARG.search(e):
                    continue
                parts, names = ARG.split(e), ARG.findall(e)
                at = next((i for i, p in enumerate(parts) if want in p), None)
                if at is None or at == 0:
                    continue
                for x in xs:
                    xp, xn = ARG.split(x), ARG.findall(x)
                    if names[at - 1] in xn:
                        seg = xp[xn.index(names[at - 1]) + 1].strip(" .,:;")
                        if seg:
                            cands.append(seg)
                if len(cands) > 6:
                    break
        if not cands:
            # a placeholder's value and the text after it ("1 CONFLICTED" of
            # "... - {conflicts} CONFLICTED ")
            m = re.fullmatch(r"(\S+)(\s.+)", want)
            for e, xs in pairs if m else []:
                parts, names = ARG.split(e), ARG.findall(e)
                for k, name in enumerate(names):
                    rest = m.group(2)
                    if not parts[k + 1].startswith(rest) or len(rest.strip()) < 4:
                        continue
                    for x in xs:
                        xp, xn = ARG.split(x), ARG.findall(x)
                        if name in xn:
                            seg = xp[xn.index(name) + 1].rstrip(" .,:;")
                            if seg.strip():
                                cands.append(m.group(1) + seg)
                            else:
                                # the value ends the translation ("конфликтов: {n}"):
                                # the words before it, from the last " - " on
                                pre = xp[xn.index(name)].split(" - ")[-1].lstrip()
                                if len(pre.strip()) >= 4:
                                    cands.append(pre + m.group(1))
                if len(cands) > 6:
                    break
        return cands

    for want in wanted:
        cands = []
        if lang != "en":
            cands = translate(want)
            # a label drawn with a decoration: "[ ] Changes", "Open in ▾"
            m = DECO.match(want)
            if m and m.group(2) and m.group(2) != want:
                cands += [m.group(1) + c + m.group(3) for c in translate(m.group(2))]
        cands = [c for c in dict.fromkeys(cands) if c and c != want]
        cands.append(want)
        print("\t".join(cands))


if __name__ == "__main__":
    main()
