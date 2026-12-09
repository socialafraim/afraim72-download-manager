# Fetch Log — T2-A4 competitor research (session record)

All fetching done via `curl` with a desktop-browser User-Agent (WebSearch/WebFetch tools are not
exposed in this sandbox; curl over HTTPS was the practical equivalent). Raw copies are preserved
in `fetched/` for audit. 10 fetches total — within the ~12-page time-box.

| # | URL | Status | Bytes | Saved as | Used for |
|---|-----|--------|-------|----------|----------|
| 1 | https://qbittorrent.org/ | 200 | 7,050 | fetched/qbittorrent-org.html | qBittorrent identity, features, v5.3.1 |
| 2 | https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/README.md | 200 | 2,261 | fetched/qbittorrent-readme.md | qBittorrent engine (C++/Qt, libtorrent), PGP, DB-IP |
| 3 | https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/COPYING | 200 | 1,056 | fetched/qbittorrent-COPYING | qBittorrent license statement (GPLv2+ source / GPLv3+ binary) |
| 4 | https://misterdownloadmanager.com/ | 200 | 109,232 | fetched/mdm-site.html | MDM site title/meta verification |
| 5 | https://raw.githubusercontent.com/anefzaoui/misterdownloadmanager/main/README.md | 200 | 51,417 | fetched/mdm-readme.md | MDM full feature set, crates, benchmark, license |
| 6 | https://raw.githubusercontent.com/AhmedEzo686/ezoo-download/main/README.md | 200 | 7,365 | fetched/ezoo-readme.md | Ezoo features, behavior, port/cookies/updates |
| 7 | https://raw.githubusercontent.com/AhmedEzo686/ezoo-download/main/LICENSE | 200 | 2,250 | fetched/ezoo-LICENSE | Ezoo proprietary license text (EN+AR) |
| 8 | https://raw.githubusercontent.com/XiaoYouChR/Ghost-Downloader-3/main/README.md | 200 | 20,223 | fetched/ghost-readme.md | Ghost Downloader features, platforms, deps, GPL v3 |
| 9 | https://raw.githubusercontent.com/FortoGraphy/prism-download-manager/main/README.md | 200 | 12,369 | fetched/prism-readme.md | Prism features, engine internals, crates, MIT |
| 10 | https://raw.githubusercontent.com/arvidn/libtorrent/master/COPYING | 200 | 1,524 | fetched/libtorrent-COPYING | libtorrent-rasterbar license (BSD-3-Clause) — corrects the GPL-2.0+ assumption in the task brief |

Inaccessible pages: none. No search-engine queries were needed; all seven references resolved
directly. qBittorrent's site returned 403 to the initial curl probe without a browser UA and 200
with one (method note, not a content claim).

Not fetched (kept out of the time-box; marked UNVERIFIED in the profiles):
- repo LICENSE files for MDM (GPL-3.0 stated in README §Licence) and Ghost (GPL v3 stated in README §License)
- Prism THIRD_PARTY.md, MDM docs/ARCHITECTURE.md, Ghost docs site gd.xychr.com, Ezoo THIRD-PARTY-NOTICES.txt
