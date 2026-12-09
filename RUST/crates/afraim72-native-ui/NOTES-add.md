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
