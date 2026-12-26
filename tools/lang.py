"""訳の過不足を調べ、言語ファイルをソースの出現順に整える。

    python tools/lang.py <言語の置き場> <ソースの置き場>... [--add 追加分.txt]
    python tools/lang.py game/lang game/src crates/si-game/src crates/si-sim/src      (本編)

--add の形式は1行に `原文¦en¦zh¦ko`。使われなくなった訳は消し、訳の無い原文を一覧に出す。
"""
import glob, os, re, sys

JP = re.compile("[\u3041-\u30ff\u4e00-\u9fff]")


def sources(dirs):
    seen = {}
    for d in dirs:
        for f in sorted(glob.glob(d + "/**/*.rs", recursive=True)) if os.path.isdir(d) else [d]:
            if os.path.basename(f) == "tests.rs": continue
            s = open(f, encoding="utf-8").read().split("#[cfg(test)]\nmod tests")[0].split("#[cfg(test)]\npub mod tests")[0]
            s = re.sub(r"'(\\.|[^\\'])'", "' '", s)
            for m in re.finditer(r'//[^\n]*|"((?:\\.|[^"\\])*)"', s):
                k = m.group(1)
                if k and JP.search(k) and k != "日本語": seen.setdefault(k.replace('\\"', '"'))
    return list(seen)


def main():
    a = sys.argv[1:]
    add = {}
    if "--add" in a:
        i = a.index("--add")
        for l in open(a[i + 1], encoding="utf-8").read().split("\n"):
            if l.strip(): q = l.split("¦"); add[q[0]] = dict(zip(["en", "zh", "ko"], q[1:]))
        del a[i:i + 2]
    keys, bad = sources(a[1:]), 0
    for f in sorted(glob.glob(a[0] + "/*.txt")):
        code = os.path.splitext(os.path.basename(f))[0]
        head, tr, k = [], {}, None
        for l in open(f, encoding="utf-8").read().split("\n"):
            if l.startswith("> "): k = l[2:]
            elif l.startswith("< ") and k is not None: tr[k] = l[2:]; k = None
            elif not tr and l: head.append(l)
        tr.update({k: v[code] for k, v in add.items() if code in v})
        miss = [k for k in keys if k not in tr]
        gone = [k for k in tr if k not in keys]
        bad += len(miss)
        with open(f, "w", encoding="utf-8", newline="\n") as h: h.write("\n".join(head) + "\n" + "".join(f"\n> {k}\n< {tr[k]}\n" for k in keys if k in tr))
        print(f"{code}: 原文 {len(keys)}  訳なし {len(miss)}  消した訳 {len(gone)}")
        if code == "en":
            for k in miss: print("   ", k)
    sys.exit(bad > 0)


if __name__ == "__main__": main()
