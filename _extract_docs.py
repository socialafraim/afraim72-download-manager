import re, sys, zlib, zipfile, os, html

BASE = os.path.dirname(os.path.abspath(__file__))
DOCS = os.path.join(BASE, "Docs")


def docx_text(path):
    with zipfile.ZipFile(path) as z:
        xml = z.read("word/document.xml").decode("utf-8", "replace")
    xml = re.sub(r"</w:p>", "\n", xml)
    xml = re.sub(r"<w:tab[^>]*/>", "\t", xml)
    xml = re.sub(r"<[^>]+>", "", xml)
    return html.unescape(xml)


def pdf_text(path):
    raw = open(path, "rb").read()
    out = []
    for m in re.finditer(rb"stream\r?\n(.*?)endstream", raw, re.S):
        data = m.group(1)
        try:
            data = zlib.decompress(data)
        except Exception:
            continue
        try:
            s = data.decode("latin-1")
        except Exception:
            continue
        # collect text show operators
        chunks = re.findall(r"\((?:[^()\\]|\\.)*\)\s*Tj|\[(?:[^\[\]\\]|\\.)*\]\s*TJ", s)
        line = []
        for c in chunks:
            for t in re.findall(r"\(((?:[^()\\]|\\.)*)\)", c):
                t = t.replace("\\(", "(").replace("\\)", ")").replace("\\\\", "\\")
                line.append(t)
        if line:
            out.append(" ".join(line))
    return "\n".join(out)


targets = [
    ("AFRAIM72-Animations-Catalog.docx", docx_text),
    ("AFRAIM72-Animations-Catalog.pdf", pdf_text),
    ("AFRAIM72-Visual-Guide.pdf", pdf_text),
]

for name, fn in targets:
    p = os.path.join(DOCS, name)
    if not os.path.exists(p):
        print("MISSING", name)
        continue
    try:
        txt = fn(p)
    except Exception as e:
        print("FAIL", name, e)
        continue
    outp = os.path.join(BASE, "_extract_" + name + ".txt")
    if len(txt.strip()) == 0:
        # v2.7 (delta §K12): never write a 0-byte extract — those filenames are
        # banned by verify check J1 (they were failed extractions deleted in v2.6).
        # The kept authoritative text extracts are _extract_anim-catalog.txt and
        # _extract_visual-guide.txt (produced by the original tooling, verified
        # against the PDFs in v2.7 — shingle-identical after normalization).
        print("WARN", name, "-> 0 chars extracted (this stdlib parser cannot decode")
        print("       this PDF's font/encoding). No file written (0-byte extracts are banned).")
        print("       Use the kept extracts: _extract_anim-catalog.txt / _extract_visual-guide.txt")
        continue
    with open(outp, "w", encoding="utf-8") as f:
        f.write(txt)
    print("OK", name, "chars=", len(txt), "->", outp)
    print("---- first 400 ----")
    print(txt[:400].replace("\n\n", "\n"))
