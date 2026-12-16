"""Compares two digest CSVs (`--digest`): prints the first differing row and field, or
"identical N turns". Exit 0 when identical, 1 otherwise.

    python3 compare.py reference.csv candidate.csv
"""
import csv
import sys

KEY = ("dataset", "phase", "turn")
FIELDS = ("save_sha256", "events", "events_sha256")


def rows(path):
    with open(path, newline="") as f:
        return list(csv.DictReader(f))


def compare(a, b):
    for ra, rb in zip(a, b):
        key = tuple(ra[k] for k in KEY)
        if key != tuple(rb[k] for k in KEY):
            return f"row mismatch: {key} against {tuple(rb[k] for k in KEY)}"
        for field in FIELDS:
            if ra[field] != rb[field]:
                return f"first difference: {' '.join(key)} {field}: {ra[field]} != {rb[field]}"
    if len(a) != len(b):
        longer = a if len(a) > len(b) else b
        extra = longer[min(len(a), len(b))]
        return f"lengths differ ({len(a)} vs {len(b)} rows); first unmatched row: " + " ".join(
            extra[k] for k in KEY
        )
    return None


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    a, b = rows(sys.argv[1]), rows(sys.argv[2])
    difference = compare(a, b)
    if difference:
        print(difference)
        sys.exit(1)
    print(f"identical {len(a)} turns")


if __name__ == "__main__":
    main()
