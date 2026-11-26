import os, subprocess, sys

MAX_PART = 120_000  # caratteri per file di output
SKIP_DIRS = {"target", "node_modules", ".git", "corpus", "artifacts"}
SKIP_EXT = {".wasm", ".stl", ".png", ".jpg", ".lock", ".bin", ".zip", ".pdf", ".gz"}

def list_files():
    try:
        out = subprocess.check_output(["git", "ls-files"], text=True, encoding="utf-8")
        files = [l.strip() for l in out.splitlines() if l.strip()]
    except Exception:
        files = []
        for root, dirs, fs in os.walk("."):
            dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
            files += [os.path.join(root, f) for f in fs]
    ok = []
    for f in files:
        parts = set(f.replace("\\", "/").split("/"))
        if parts & SKIP_DIRS or os.path.splitext(f)[1].lower() in SKIP_EXT:
            continue
        if os.path.isfile(f):
            ok.append(f)
    return ok

def main():
    files = list_files()
    with open("forma_tree.txt", "w", encoding="utf-8") as t:
        t.write("\n".join(files))
    part, size, out = 1, 0, open("forma_dump_01.txt", "w", encoding="utf-8")
    for f in files:
        try:
            with open(f, encoding="utf-8") as fh:
                body = fh.read()
        except Exception:
            continue  # binario o non UTF-8
        block = f"\n===== {f} =====\n{body}\n"
        if size + len(block) > MAX_PART and size > 0:
            out.close(); part += 1; size = 0
            out = open(f"forma_dump_{part:02d}.txt", "w", encoding="utf-8")
        out.write(block); size += len(block)
    out.close()
    print(f"{len(files)} file, {part} parti: forma_tree.txt + forma_dump_01..{part:02d}.txt")

main()