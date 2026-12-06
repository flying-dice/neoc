"""The paired workloads' inputs, generated the same way for every run: two JSON documents (about 4 KB and 512 KB)
and a tree of 50 small Luau modules. Deterministic (seeded), so a run's fixture digests identify its inputs."""
import hashlib
import json
import os
import random

DOCUMENT_SIZES = {"doc-4k.json": 4 * 1024, "doc-512k.json": 512 * 1024}
GROUPS = 5
LEAVES_PER_GROUP = 9  # 5 group modules + 45 leaves = 50 modules under the root

_WORDS = ("alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel", "india", "juliett", "kilo",
          "lima", "mike", "november", "oscar", "papa", "quebec", "romeo", "sierra", "tango", "uniform", "victor")
_TEXT = ("plain ascii", "naïve café", "Zürich straße", "日本語のテキスト", "emoji 🙂 inside", "tab\tand \"quotes\"",
         "back\\slash", "line\nbreak")


def _record(rng, index):
    return {
        "id": index,
        "name": f"{rng.choice(_WORDS)} {rng.choice(_WORDS)}",
        "active": rng.random() < 0.5,
        "score": round(rng.uniform(-1000, 1000), 3),
        "count": rng.randint(0, 1_000_000),
        "note": rng.choice(_TEXT),
        "tags": [rng.choice(_WORDS) for _ in range(rng.randint(0, 4))],
        "parent": None if index % 7 == 0 else index // 2,
        "location": {"lat": round(rng.uniform(-90, 90), 5), "lon": round(rng.uniform(-180, 180), 5),
                     "label": rng.choice(_WORDS)},
        "history": [{"at": 1_700_000_000 + rng.randint(0, 10_000_000), "delta": rng.randint(-50, 50)}
                    for _ in range(rng.randint(0, 3))],
    }


def document(size):
    """A JSON document of records, compact, just over `size` bytes of UTF-8."""
    rng = random.Random(size)
    records = []
    total = len('{"version":1,"records":[]}')
    while total < size:
        record = _record(rng, len(records))
        records.append(record)
        total += len(json.dumps(record, ensure_ascii=False, separators=(",", ":")).encode()) + 1
    return json.dumps({"version": 1, "records": records}, ensure_ascii=False, separators=(",", ":"))


def module_tree():
    """{relative path: source} for `tree/root.luau` and the 50 modules under it."""
    files = {}
    group_names = [f"g{g}" for g in range(1, GROUPS + 1)]
    for g, group in enumerate(group_names, start=1):
        leaves = []
        for leaf in range(1, LEAVES_PER_GROUP + 1):
            value = g * 100 + leaf
            files[f"tree/{group}_leaves/m{leaf}.luau"] = (
                f"local m = {{ value = {value} }}\n"
                f"function m.get(): number\n\treturn m.value\nend\n"
                f"return m\n")
            leaves.append(f'\trequire("./{group}_leaves/m{leaf}"),\n')
        files[f"tree/{group}.luau"] = (
            "local leaves = {\n" + "".join(leaves) + "}\n"
            "local group = { count = #leaves + 1 }\n"
            "function group.total(): number\n"
            "\tlocal sum = 0\n\tfor _, leaf in leaves do\n\t\tsum += leaf.get()\n\tend\n\treturn sum\nend\n"
            "return group\n")
    requires = "".join(f'\trequire("./{group}"),\n' for group in group_names)
    files["tree/root.luau"] = (
        "local groups = {\n" + requires + "}\n"
        "local tree = { count = 0 }\n"
        "for _, group in groups do\n\ttree.count += group.count\nend\n"
        "function tree.total(): number\n"
        "\tlocal sum = 0\n\tfor _, group in groups do\n\t\tsum += group.total()\n\tend\n\treturn sum\nend\n"
        "return tree\n")
    return files


def write(directory):
    """Write every fixture under `directory`; returns {relative path: sha256} of what was written."""
    files = {name: document(size) for name, size in DOCUMENT_SIZES.items()}
    files.update(module_tree())
    digests = {}
    for name, text in sorted(files.items()):
        path = os.path.join(directory, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        data = text.encode()
        with open(path, "wb") as handle:
            handle.write(data)
        digests[name] = hashlib.sha256(data).hexdigest()
    return digests
