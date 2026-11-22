#!/usr/bin/env python3
"""Convert a DjVu XML text layer to page-marked plain text.

Usage:
    python3 scripts/djvu-to-pages.py INPUT.xml OUTPUT.txt

The page marker is the scan page number from the `PAGE` parameter
(`..._0046.djvu` -> `=== page 46 ===`). A printed page number may also appear
in the OCR line; keep both: the scan marker is stable across editions.
"""

import re
import sys
import xml.etree.ElementTree as ET


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    source, target = sys.argv[1], sys.argv[2]
    root = ET.parse(source).getroot()
    pages = 0
    with open(target, "w", encoding="utf-8") as out:
        for obj in root.findall(".//OBJECT"):
            page = next(
                (param.get("value") for param in obj.findall("PARAM") if param.get("name") == "PAGE"),
                None,
            )
            if not page:
                continue
            match = re.search(r"_(\d+)\.djvu$", page)
            number = int(match.group(1)) if match else pages + 1
            lines = []
            for line in obj.findall(".//LINE"):
                words = [word.text or "" for word in line.findall(".//WORD")]
                if words:
                    lines.append(" ".join(words))
            # `reader::pages` splits on a form feed and then reads the marker.
            out.write(f"\u000c=== page {number} ===\n")
            out.write("\n".join(lines))
            out.write("\n")
            pages += 1
    print(f"djvu-to-pages: {pages} pages -> {target}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
