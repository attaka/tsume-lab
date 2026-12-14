"""Local integration tests. Reference strings are observations, not oracles."""
import contextlib
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest

import analyze

ENGINE = os.getenv("YA", "target/ya/source/YaneuraOu-by-gcc")
ROOTS = {
    "z076": "9/9/3pp4/+r2k1p3/2L1+p4/2+R6/B8/B8/9 b 4g4s4n3l14p 1",
    "z147": "9/9/np7/pk4+BR1/4n4/2R6/+p1L6/9/9 b b4g4s2n3l15p 1",
    "z086": "8+B/6l2/5p1p1/6k2/9/5PK2/9/6RLL/9 b Nrb4g4s3nl15p 1",
    "z010": "9/9/9/1lll5/2S1+rSL2/4pk1S1/4N1N2/2gB2G2/1N1+R+B4 b 2gsn17p 1",
    "z206": "l3S1nb1/g3S4/2g3kSr/2+P1n3+P/1+pPn1L+p2/2n1+P+P3/2KGGs3/R2+p+p4/B2L5 b l9p 1",
}
REFS = {
    "z076": "7e7b+ 6d5d 7f5f",
    "z147": "3d6g 8d8e 7f1f 5e6g+ 2d2e 8e8d 1f1d",
    "z086": "3f2f N*3g 3h3g 3d2d N*1f 2d1d 3g3d 3b3d 1f2d 1d2d N*3f 3d3f 2f3f 2d3d L*3e",
}
ONE = "4k4/9/4S4/9/9/9/9/9/9 b G 1"


def run(root, *opts, error=False):
    cmd = [sys.executable, "engine/analyze.py", "--json", "--engine", ENGINE, root, *opts]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=22)
    if proc.returncode != int(error):
        raise AssertionError((proc.stdout[:300], proc.stderr[:300]))
    return json.loads(proc.stdout)


class Integration(unittest.TestCase):
    def test_examples(self):
        out = Path("target/reports")
        out.mkdir(exist_ok=True)
        for name, root in ROOTS.items():
            with self.subTest(name=name):
                r = run(root, *(["--reference", REFS[name]] if name in REFS else []))
                (out / (name + ".json")).write_text(json.dumps(r, ensure_ascii=False, indent=2))
                with (out / (name + ".txt")).open("w") as f, contextlib.redirect_stdout(f):
                    analyze.display(r)
                print(name, r["search"], r["nodes"], r["wall_ms"], r["stop"])
                self.assertEqual(set(r["proof"].values()), {"Unknown"})
                for line in (r["pv"], r.get("reference", r["pv"])):
                    self.assertTrue(all(f["rt_match"] and len(f["board"]) == 9 for f in line["frames"]))
                if name == "z076":
                    self.assertEqual(r["difference"]["ply"], 4)
                    self.assertTrue(r["pv"]["checked_no_reply"])
                    self.assertEqual([len(f["legal"]) for f in r["pv"]["frames"][1::2]],
                                     [12, 14, 9, 4, 0])
                if name == "z147":
                    self.assertEqual(r["search"], "Unknown")
                    self.assertIn("tree limit", str(r["stop"]))
                    replies = r["reference"]["frames"][-1]["legal"]
                    self.assertEqual(len(replies), 36)
                    self.assertTrue(all(m["interposition"] for m in replies))

    def test_limit(self):
        self.assertEqual(run(ROOTS["z076"], "--nodes", "1")["search"], "Unknown")

    def test_initial_and_reference(self):
        for bad in [ONE.replace(" G ", " 5G "), ONE.replace("4S4", "4P4/4P4", 1).replace("/9 b", " b"),
                    ONE.replace("4S4", "4R4")]:
            self.assertEqual(run(bad, error=True)["search"], "Error")
        self.assertEqual(run(ONE, "--reference", "G*9i", error=True)["search"], "Error")

    def test_one(self):
        r = run(ONE)
        self.assertNotEqual(r["input_sfen"], r["normalized_sfen"])
        self.assertTrue(r["pv"]["checked_no_reply"])
        self.assertEqual(r["pv"]["plies"], 1)
        self.assertIs(r["proof"]["forced"], True)
        self.assertEqual(r["proof"]["shortest"], 1)
        self.assertEqual(r["proof"]["intended"], "Unknown")

    def test_rules(self):
        self.assertEqual(run(ONE[:-1] + "2", error=True)["search"], "Error")
        for board, allowed in [("3lkl3", False), ("4k4", True)]:
            r = run(f"{board}/9/4S4/9/9/9/9/9/9 b P 1", "--nodes", "1")
            moves = {m["usi"] for m in r["pv"]["frames"][0]["legal"]}
            self.assertEqual("P*5b" in moves, allowed)
        root = run(ROOTS["z076"])["pv"]["frames"][0]
        self.assertTrue({"7e7b+", "7e7b"} <= {m["usi"] for m in root["legal"]})


if __name__ == "__main__":
    unittest.main()
