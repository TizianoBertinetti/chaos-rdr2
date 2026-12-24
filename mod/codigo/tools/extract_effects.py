"""Extracts id / name / timed / duration of every effect from the ChaosModRDR source."""
import glob
import json
import os
import re
import sys

root, release_cfg, out = sys.argv[1:4]

classes = {}
for path in glob.glob(os.path.join(root, "src", "Effects", "*.h")):
    text = open(path, encoding="utf-8-sig").read()
    for m in re.finditer(r"class (\w+) : public (\w+)\s*\{(.*?)\n\};", text, re.S):
        body = m.group(3)
        info = {"base": m.group(2)}
        for key, pattern in (("id", r'ID = "([^"]+)"'), ("name", r'name = "([^"]+)"'),
                             ("timed", r"bTimed = (true|false)"), ("duration", r"EffectDuration = (\d+)"),
                             ("fake", r"bIsFake = (true|false)")):
            found = re.search(pattern, body)
            if found:
                info[key] = found.group(1)
        classes[m.group(1)] = info


def resolve(cls, key):
    while cls in classes:
        if key in classes[cls]:
            return classes[cls][key]
        cls = classes[cls]["base"]
    if key == "timed" and cls == "MetaEffect":
        return "true"
    return None


script = open(os.path.join(root, "src", "script.cpp"), encoding="utf-8-sig").read()
block = script[script.index("AllEffects = {"):script.index("EffectsMap.clear();")]
effects = []
for cls in re.findall(r"new (\w+)\(\)", block):
    effects.append({
        "id": resolve(cls, "id"),
        "name": resolve(cls, "name"),
        "timed": resolve(cls, "timed") == "true",
        "duration": int(resolve(cls, "duration") or 0),
        "fake": resolve(cls, "fake") == "true",
        "class": cls,
    })

cfg = json.load(open(release_cfg, encoding="utf-8"))
cfg_by_id = {e["id"]: e for e in cfg["effects"]}
ids = [e["id"] for e in effects]
print("effects:", len(effects), "timed:", sum(e["timed"] for e in effects))
print("missing id:", [e["class"] for e in effects if not e["id"]])
print("not in release config:", [i for i in ids if i not in cfg_by_id])
print("config not in source:", [i for i in cfg_by_id if i not in ids])
print("timed without duration:", [e["id"] for e in effects if e["timed"] and not e["duration"]])
for e in effects:
    c = cfg_by_id.get(e["id"], {})
    e["chance"] = c.get("chance", 1)
    e["enabled"] = c.get("enabled", True)
    if c.get("duration"):
        e["duration"] = c["duration"]
json.dump(effects, open(out, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
