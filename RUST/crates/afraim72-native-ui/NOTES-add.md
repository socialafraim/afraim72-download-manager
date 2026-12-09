# Add URL dialog: what the reference shows

Sources: `e48-add_rtl-06154fc5.png` (1440x1000) and `e48-add_ltr-12559705.png`
(1440x1000), both from the old app. The RTL twin is the authority for edges; the
LTR twin supplies the un-mirrored reading order and the exact strings.

## Structure, read off the RTL reference
- A modal card over the dimmed downloads screen, rounded, with a soft shadow.
  Header: close control on the LEFT edge, title "Download File Info" and its
  subtitle on the right.
- Left column: an icon tile (file type, "MP4" in the reference) inside a bordered
  panel, with a state chip under it ("not fetched yet") and a dash placeholder
  under that.
- Right column, each row a label on the right and a control filling the rest:
  URL, then a hint line, then Queue and Category on one row, then Save As with
  the browse button on the OUTER (left) edge, then a bordered panel holding the
  remember-this-path checkbox (checkbox on the outer edge) and the path box,
  then Description, then three collapsible sections: Connections & speed,
  Login, Cookies & referrer.
- Footer: Cancel, Start download, Download later reading left to right, with the
  engine warning text on the right.
- Strings in the reference are English because the prototype has no catalog;
  in the port every one of them comes from the catalog keys.

## Not yet done
- Exact pixel numbers for the card bounds, row heights, field widths and the
  icon tile; the white-over-dim measurement needs the card's border colour, not
  a white threshold.
- Which catalog keys cover this dialog. Several do not exist yet (Queue,
  Category, Save As, Description, Connections & speed, Login, Cookies &
  referrer, the three footer buttons, the hint lines). Needs a key request to
  the i18n owner before the screen can be called Arabic.

## Strings the dialog needs, taken from index.html lines 1318-1415
Suggested keys, named in the catalog's existing dotted style. English exactly as
the old app writes it.

add.title            Download File Info
add.subtitle         Probed link · destination · category · engine
add.url              URL
add.url_hint         Paste a link above — AFRAIM72 probes the server the moment you do.
add.category         Category
add.queue            Queue
add.save_as          Save As
add.remember_path    Remember this path for "{category}" category     ({category})
add.description      Description
add.connections      Connections & speed
add.dynamic_split    Dynamic split — finished parts redivide their range automatically.
add.no_limits        Unlimited — no silent limits
add.global_limit     Global limit
add.login            Login
add.login_note       Stored encrypted with Windows DPAPI — never written to logs
add.cookies          Cookies & referrer
add.size_note        Size and type come from the real probe
add.disk_note        Disk space is read live from the engine before the download starts
btn.download_later   Download later
btn.start_download   Start download
btn.cancel           Cancel

Queue names: Main download queue, Synchronization queue, Video queue,
Nightly backups. Category names: Video, Programs, Music, Documents, Games,
Compressed, Unspecified.

Open question for the catalog owner: are the category and queue names data
from the engine, or catalog strings? The dashboard's category panel already
prints them and they are Latin in the Arabic render, so today they are data.
If they are meant to be translated, they need keys and the panel changes too.

## Decision: built-in names translate, user names do not
From the owner, 10:20. The seven built-in categories and four default queues
are catalog strings, translated by their stable id. Names the user created show
as typed. This applies to the dashboard's BY CATEGORY panel and to the dialog's
Category and Queue selects, so both go through one lookup.

Shape to implement:
- `builtin_name(id)` returns the catalog string for a known id and the id itself
  otherwise. Category ids: video, programs, music, documents, games, compressed,
  unspecified. Queue ids: main, sync, video, nightly.
- A test that a built-in id translates and a custom name comes back unchanged.
- Open: the engine's actual id shape. `Source::categories()` currently returns
  display names, so the trait needs the id (or the engine must return ids) before
  this is final. Confirm against the engine's categories RPC / source.rs, do not
  assume the ids are the lowercase names.
- Keys needed for the eleven names, sent with the Add URL request.
