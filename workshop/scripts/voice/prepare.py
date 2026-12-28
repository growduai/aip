import argparse
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from workshopkit import model
from pronunciation import apply_substitutions

parser = argparse.ArgumentParser(description="按人物读音表生成试读文本，保留原稿")
parser.add_argument("source", type=Path)
parser.add_argument("--out", type=Path)
args = parser.parse_args()
rules = model.load().voice.get("pronunciation", {})
spoken = apply_substitutions(args.source.read_text(encoding="utf-8"), rules)
if args.out:
    with args.out.open("x", encoding="utf-8") as f:
        f.write(spoken)
else:
    print(spoken, end="")
