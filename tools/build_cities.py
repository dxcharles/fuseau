"""Build assets/cities.tsv from a GeoNames dump (CC-BY 4.0, geonames.org).

Inputs (download from https://download.geonames.org/export/dump/):
  cities15000.txt (from cities15000.zip), admin1CodesASCII.txt, countryInfo.txt

Usage:  python tools/build_cities.py <dir-with-geonames-files>

Output columns (tab separated, one city per line, sorted by population desc):
  name, ascii name ("" if same), region, country, country code,
  latitude, longitude, IANA time zone, population, aliases (comma separated)
"""

import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "assets" / "cities.tsv"

# Well-known former or informal names people still search for.
ALIASES = {
    ("Mumbai", "IN"): ["Bombay"],
    ("Chennai", "IN"): ["Madras"],
    ("Kolkata", "IN"): ["Calcutta"],
    ("Bengaluru", "IN"): ["Bangalore"],
    ("Beijing", "CN"): ["Peking"],
    ("Guangzhou", "CN"): ["Canton"],
    ("Ho Chi Minh City", "VN"): ["Saigon"],
    ("Yangon", "MM"): ["Rangoon"],
    ("New York City", "US"): ["New York", "NYC"],
    ("Los Angeles", "US"): ["LA"],
    ("San Francisco", "US"): ["SF"],
    ("Istanbul", "TR"): ["Constantinople"],
    ("Kyiv", "UA"): ["Kiev"],
    ("Almaty", "KZ"): ["Alma-Ata"],
    ("Astana", "KZ"): ["Nur-Sultan"],
}


def main(src: Path) -> None:
    countries = {}
    for line in (src / "countryInfo.txt").read_text(encoding="utf-8").splitlines():
        if line.startswith("#") or not line.strip():
            continue
        f = line.split("\t")
        countries[f[0]] = f[4]

    regions = {}
    for line in (src / "admin1CodesASCII.txt").read_text(encoding="utf-8").splitlines():
        f = line.split("\t")
        if len(f) >= 3:
            regions[f[0]] = f[1]

    rows = []
    with open(src / "cities15000.txt", encoding="utf-8") as fh:
        for line in fh:
            f = line.rstrip("\n").split("\t")
            name, ascii_name = f[1], f[2]
            cc, admin1, tz = f[8], f[10], f[17]
            if not tz:
                continue
            pop = int(f[14] or 0)
            rows.append(
                (
                    name,
                    "" if ascii_name == name else ascii_name,
                    regions.get(f"{cc}.{admin1}", ""),
                    countries.get(cc, cc),
                    cc,
                    f"{float(f[4]):.3f}",
                    f"{float(f[5]):.3f}",
                    tz,
                    str(pop),
                    ",".join(ALIASES.get((name, cc), [])),
                )
            )

    rows.sort(key=lambda r: -int(r[8]))
    clean = lambda s: s.replace("\t", " ")
    OUT.write_text(
        "".join("\t".join(map(clean, r)) + "\n" for r in rows), encoding="utf-8"
    )
    print(f"wrote {len(rows)} cities to {OUT}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
