"""Compares two digest CSVs (`--digest`): prints the first differing row and field, or
"identical N turns". Exit 0 when identical, 1 otherwise.

    python3 compare.py reference.csv candidate.csv
    python3 compare.py reference.csv candidate.csv --sections ref-sections.csv cand-sections.csv
    python3 compare.py --sections ref-sections.csv cand-sections.csv
    python3 compare.py --dump ref-dir cand-dir

`--sections` takes two per-section digests (`--section-digest`) and names the save sections that
differ at the first differing turn (the one the digests differ at, or the first turn whose
sections differ when no digests are given). `--dump` takes two directories written by
`--dump-sections` and gives, for each section file that differs, both lengths and the first
differing byte offset.
"""
import csv
import os
import sys

KEY = ("dataset", "phase", "turn")
FIELDS = ("save_sha256", "events", "events_sha256")
SECTION_FIELDS = ("version", "bytes", "sha256")


def rows(path):
    with open(path, newline="") as f:
        return list(csv.DictReader(f))


def key_of(row):
    return tuple(row[k] for k in KEY)


def compare(a, b):
    """The message and the key of the first difference, or (None, None)."""
    for ra, rb in zip(a, b):
        key = key_of(ra)
        if key != key_of(rb):
            return f"row mismatch: {key} against {key_of(rb)}", key
        for field in FIELDS:
            if ra[field] != rb[field]:
                message = f"first difference: {' '.join(key)} {field}: {ra[field]} != {rb[field]}"
                return message, key
    if len(a) != len(b):
        longer = a if len(a) > len(b) else b
        extra = longer[min(len(a), len(b))]
        message = f"lengths differ ({len(a)} vs {len(b)} rows); first unmatched row: "
        return message + " ".join(key_of(extra)), key_of(extra)
    return None, None


def by_turn(section_rows):
    """Key -> {section: (version, bytes, sha256)}, keys in file order."""
    turns = {}
    for row in section_rows:
        turns.setdefault(key_of(row), {})[row["section"]] = tuple(row[f] for f in SECTION_FIELDS)
    return turns


def section_lines(a, b, key):
    """The sections that differ at `key`; None when a file has no rows for it."""
    if key not in a or key not in b:
        return None
    lines = []
    for name in list(a[key]) + [n for n in b[key] if n not in a[key]]:
        left, right = a[key].get(name), b[key].get(name)
        if left == right:
            continue
        if left is None or right is None:
            lines.append(f"  {name}: only in the {'second' if left is None else 'first'}")
        else:
            lines.append(
                f"  {name}: {left[1]} bytes v{left[0]} {left[2][:12]} != "
                f"{right[1]} bytes v{right[0]} {right[2][:12]}"
            )
    return lines


def sections(path_a, path_b, key):
    """Prints the differing sections at `key` (or at the first differing turn). True if any."""
    a, b = by_turn(rows(path_a)), by_turn(rows(path_b))
    if key is None:
        key = next((k for k in a if k not in b or a[k] != b[k]), None)
        key = key or next((k for k in b if k not in a), None)
        if key is None:
            print(f"sections identical {len(a)} turns")
            return False
    lines = section_lines(a, b, key)
    if lines is None:
        print(f"sections at {' '.join(key)}: no rows in one of the section digests")
    elif not lines:
        print(f"sections at {' '.join(key)}: all identical (the difference is in the events)")
    else:
        print(f"sections differing at {' '.join(key)}:")
        print("\n".join(lines))
    return True


def dump(dir_a, dir_b):
    """Prints the section files that differ between two `--dump-sections` directories."""
    names = sorted(set(os.listdir(dir_a)) | set(os.listdir(dir_b)))
    differing = 0
    for name in names:
        paths = [os.path.join(d, name) for d in (dir_a, dir_b)]
        if not all(os.path.exists(p) for p in paths):
            print(f"{name}: only in the {'first' if os.path.exists(paths[0]) else 'second'}")
            differing += 1
            continue
        with open(paths[0], "rb") as f, open(paths[1], "rb") as g:
            left, right = f.read(), g.read()
        if left == right:
            continue
        differing += 1
        shared = min(len(left), len(right))
        at = next((i for i in range(shared) if left[i] != right[i]), shared)
        print(f"{name}: {len(left)} against {len(right)} bytes, first difference at byte {at}")
    if not differing:
        print(f"dumps identical {len(names)} sections")
    return differing > 0


def main():
    args = sys.argv[1:]
    if len(args) == 3 and args[0] == "--dump":
        sys.exit(1 if dump(args[1], args[2]) else 0)
    if len(args) == 3 and args[0] == "--sections":
        sys.exit(1 if sections(args[1], args[2], None) else 0)
    if len(args) not in (2, 5) or (len(args) == 5 and args[2] != "--sections"):
        sys.exit(__doc__)
    a, b = rows(args[0]), rows(args[1])
    difference, key = compare(a, b)
    if difference:
        print(difference)
        if len(args) == 5:
            sections(args[3], args[4], key)
        sys.exit(1)
    print(f"identical {len(a)} turns")


if __name__ == "__main__":
    main()
