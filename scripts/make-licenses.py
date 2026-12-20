#!/usr/bin/env python3
"""Genera scripts/portatile/Licenze/Componenti-di-terzi.txt: elenco e testi di licenza dei componenti Rust e npm
che finiscono dentro Cobalto.exe (solo dipendenze «normali» per Windows: niente strumenti di sviluppo o di compilazione).

Uso (dalla cartella del progetto, con cargo e npm e le dipendenze già scaricate):
    python3 scripts/make-licenses.py
I testi si leggono dai file LICENSE/COPYING/NOTICE dentro ogni pacchetto: nulla è scritto a mano.
"""
import hashlib, json, os, re, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "scripts", "portatile", "Licenze", "Componenti-di-terzi.txt")
LIC_RE = re.compile(r"^(licen[sc]e|copying|unlicense|notice)", re.I)


def license_files(d):
    found = []
    for n in sorted(os.listdir(d)):
        p = os.path.join(d, n)
        if os.path.isfile(p) and LIC_RE.match(n):
            try:
                found.append((n, open(p, encoding="utf-8", errors="replace").read().strip()))
            except OSError:
                pass
    return found


def rust():
    raw = subprocess.run(["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc",
                          "--manifest-path", os.path.join(ROOT, "src-tauri", "Cargo.toml")], capture_output=True, text=True, check=True).stdout
    m = json.loads(raw)
    by_id = {p["id"]: p for p in m["packages"]}
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    todo, seen = list(m["workspace_members"]), set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            if any(k["kind"] is None for k in d["dep_kinds"]):  # solo dipendenze normali
                todo.append(d["pkg"])
    ws = set(m["workspace_members"])
    return [by_id[i] for i in sorted(seen, key=lambda x: by_id[x]["name"]) if i not in ws and by_id[i].get("source")]


def npm():
    out = subprocess.run(["npm", "ls", "--omit=dev", "--all", "--parseable", "--long"], cwd=ROOT, capture_output=True, text=True).stdout
    res = []
    for line in out.splitlines():
        path = line.split(":")[0]
        pj = os.path.join(path, "package.json")
        if path != ROOT and os.path.isfile(pj):
            j = json.load(open(pj, encoding="utf-8"))
            lic = j.get("license") or "; ".join(l.get("type", "") for l in j.get("licenses", [])) or "non dichiarata"
            res.append({"name": j["name"], "version": j["version"], "license": lic if isinstance(lic, str) else str(lic), "dir": path})
    return sorted({r["name"]: r for r in res}.values(), key=lambda r: r["name"])


def main():
    comps = [(p["name"], p["version"], p.get("license") or p.get("license_file") or "non dichiarata", os.path.dirname(p["manifest_path"]), "Rust") for p in rust()]
    comps += [(r["name"], r["version"], r["license"], r["dir"], "npm") for r in npm()]
    groups, nolic = {}, []
    for name, ver, lic, d, kind in comps:
        files = license_files(d)
        if not files:
            nolic.append(f"{name} {ver} ({lic})")
        for fn, text in files:
            groups.setdefault(hashlib.sha256(text.encode()).hexdigest(), {"text": text, "who": []})["who"].append(f"{name} {ver}")
    lines = ["COMPONENTI DI TERZI DENTRO COBALTO.EXE", "=" * 40, "",
             "Cobalto usa le librerie qui sotto (Rust per il nucleo e il guscio Tauri, npm per l'interfaccia).",
             "Elenco e testi sono generati con scripts/make-licenses.py dai file dentro ogni pacchetto.",
             "Le due componenti esterne incluse a parte (PresentMon, LibreHardwareMonitor) hanno le loro cartelle qui accanto.", "",
             f"ELENCO ({len(comps)} componenti): nome versione, licenza dichiarata", "-" * 40]
    lines += [f"{n} {v}  [{k}]  {l}" for n, v, l, _, k in comps]
    if nolic:
        lines += ["", "Pacchetti senza un file di licenza dentro il pacchetto (vale la licenza dichiarata sopra; il testo è nel loro repository):"] + [f"  {x}" for x in nolic]
    lines += ["", "", "TESTI DELLE LICENZE (raggruppati: un testo identico compare una volta sola)", "=" * 40]
    for g in sorted(groups.values(), key=lambda g: (-len(g["who"]), g["who"][0])):
        lines += ["", "-" * 40, "Vale per: " + ", ".join(g["who"]), "-" * 40, g["text"]]
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    open(OUT, "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
    print(f"{len(comps)} componenti, {len(groups)} testi distinti, {len(nolic)} senza file di licenza -> {os.path.relpath(OUT, ROOT)} ({os.path.getsize(OUT)//1024} KB)")


if __name__ == "__main__":
    sys.exit(main())
