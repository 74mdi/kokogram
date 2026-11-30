#!/usr/bin/env python3
"""Builds design/gallery/index.html (+ tokens.css, font) from template.html and generated tokens."""
import pathlib, re, shutil, subprocess, sys
D = pathlib.Path(__file__).resolve().parent.parent
subprocess.run([sys.executable, str(D / "tools/gen.py")], check=True)
G = D / "gallery"
t = (G / "template.html").read_text()
t = t.replace("{{SPRITE}}", (D / "generated/icons-sprite.svg").read_text())
t = re.sub(r"\{\{i:([a-z-]+)\}\}", lambda m: f'<svg class="i" aria-hidden="true"><use href="#i-{m.group(1)}"/></svg>', t)
out = G / "dist"
(out / "fonts").mkdir(parents=True, exist_ok=True)
(out / "index.html").write_text(t)
for f in ("gallery.css", "gallery.js"):
    shutil.copy(G / f, out / f)
shutil.copy(D / "generated/tokens.css", out / "tokens.css")
shutil.copy(D / "fonts/PaperMono-var.subset.woff2", out / "fonts/")
print("built", out)
