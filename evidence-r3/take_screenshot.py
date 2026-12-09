#!/usr/bin/env python3
"""R3-WAKE evidence: headless screenshot of the live WebUI (the woken program surface)."""
import sys
from playwright.sync_api import sync_playwright

URL = "http://127.0.0.1:8095/"
OUT = "/home/z/my-project/afraim/WORK/evidence-r3/07-webui-8095.png"

with sync_playwright() as p:
    b = p.chromium.launch(headless=True)
    page = b.new_page(viewport={"width": 1440, "height": 900})
    page.goto(URL, wait_until="networkidle", timeout=30000)
    title = page.title()
    page.screenshot(path=OUT, full_page=False)
    # also capture the visible text summary as textual proof
    text = page.inner_text("body")
    with open("/home/z/my-project/afraim/WORK/evidence-r3/07-webui-text.txt", "w") as f:
        f.write(f"url={URL}\ntitle={title}\n\n{text[:4000]}\n")
    print(f"title: {title}")
    print(f"screenshot saved: {OUT}")
    print("--- first 1200 chars of visible text ---")
    print(text[:1200])
    b.close()
