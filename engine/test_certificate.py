"""Exercise independent verification using the optional certificate build."""
import contextlib
import json
import os
from pathlib import Path
import unittest
import unittest.mock

import analyze
import test_analyze as base

TOY = "3sks3/9/4+P4/9/9/+B8/9/9/9 b S2rb4gs4n4l17p 1"


class Certificates(unittest.TestCase):
    def run_case(self, name, *args):
        with unittest.mock.patch.object(base, "ENGINE", os.getenv("CERT_YA", "target/ya2/source/YaneuraOu-by-gcc")):
            return base.run(base.ROOTS.get(name, TOY), "--certify", *args)

    def example(self, name, *args):
        ref = ["--reference", base.REFS[name]] if name in base.REFS else []
        r = self.run_case(name, *ref, *args)
        out = Path("target/certificates")
        out.mkdir(exist_ok=True)
        (out / (name + ".json")).write_text(json.dumps(r, ensure_ascii=False, indent=2))
        with (out / (name + ".txt")).open("w") as f, contextlib.redirect_stdout(f):
            analyze.display(r)
        print(name, r["bounds"], r["nodes"], r["wall_ms"], [e["check"]["verified"] for e in r["certificates"]])
        self.assertEqual(r["proof"]["intended"], "Unknown")
        return r

    def test_nine(self):
        r = self.example("z076")
        self.assertEqual(r["proof"]["shortest"], 9)
        self.assertIs(r["proof"]["forced"], True)
        self.assertEqual(r["proof"]["value"], [9, 0])
        self.assertEqual(r["proof"]["optimal_moves"], "Unknown")
        root = r["pv"]["frames"][0]
        self.assertEqual(root["optimal_known"], ["7e7b+"])
        self.assertEqual(len(root["optimal_pending"]), 8)
        self.assertFalse(r["optimal_lines_complete"])
        line = r["length_line"]
        self.assertIn(line["usi"], r["optimal_lines_known"])
        self.assertTrue(line["checked_no_reply"])
        self.assertEqual(len(line["usi"]), 9)
        for ply, move in enumerate(line["usi"]):
            edges = line["frames"][ply]["legal"]
            chosen = [e for e in edges if e["usi"] == move]
            self.assertEqual([(e["lower"], e["upper"]) for e in chosen],
                             [(9 - ply, 9 - ply)])
        replies = r["reference"]["frames"][-1]["legal"]
        self.assertEqual(len(replies), 14)
        self.assertEqual(max(m["upper"] for m in replies), 6)
        self.assertEqual(max(m["lower"] or 0 for m in replies), 6)

    def test_bounded(self):
        r = self.example("z147", "--depth", "7")
        self.assertEqual(r["bounds"], dict(lower=8, upper=None))
        self.assertNotIn("length_line", r)
        self.assertEqual(r["proof"]["value"], "Unknown")
        self.assertEqual(r["optimal_lines_known"], [])
        self.assertEqual(r["proof"]["no_mate"], "Unknown")
        replies = r["reference"]["frames"][-1]["legal"]
        self.assertEqual(len(replies), 36)
        self.assertTrue(all(m["optimal"] == "Unknown" for m in replies))
        comparison = r["reference"]["frames"][-1]["modulo_comparison"]
        self.assertIs(comparison["terminal"], True)
        self.assertEqual(comparison["remaining"], [])
        self.assertEqual(set(comparison["excluded"]), {m["usi"] for m in replies})
        self.assertEqual(comparison["excluded"]["P*2d"], dict(capture="1d2d", strict_mate=False))
        self.assertEqual(comparison["excluded"]["P*7d"], dict(capture="1d7d", strict_mate=True))
        self.assertEqual(sum(m["strict_mate"] for m in comparison["excluded"].values()), 6)
        self.assertEqual(r["after_U"], "Unknown")

    def test_surplus(self):
        with unittest.mock.patch.object(base, "ENGINE", os.getenv("CERT_YA", "target/ya2/source/YaneuraOu-by-gcc")):
            r = base.run("4k4/9/4GS3/9/9/9/9/9/9 b G 1", "--certify")
        self.assertEqual(r["proof"]["value"], [1, 0])
        self.assertEqual(r["proof"]["optimal_moves"], ["4c5b", "4c5b+", "5c5b"])
        drop = next(m for m in r["pv"]["frames"][0]["legal"] if m["usi"] == "G*5b")
        self.assertEqual(drop["value"], [1, 1])
        self.assertIs(drop["optimal"], False)

    def test_missing_reply(self):
        r = self.example("toybox_01", "--reference", "9f5b 4a5b S*4b")
        self.assertTrue(r["reference"]["checked_no_reply"])
        self.assertEqual(r["proof"]["shortest"], 3)
        self.assertEqual(r["proof"]["value"], [3, 1])
        self.assertEqual(r["proof"]["optimal_moves"], ["9f5b"])
        self.assertTrue(r["optimal_lines_complete"])
        self.assertEqual(r["optimal_lines_known"], [
            ["9f5b", "4a5b", "S*4b"], ["9f5b", "6a5b", "S*6b"]])
        self.assertEqual([line["usi"] for line in r["optimal_lines"]],
                         r["optimal_lines_known"])
        self.assertTrue(all(line["checked_no_reply"] for line in r["optimal_lines"]))
        cert = next(e for e in r["certificates"] if e["kind"] == "mate")
        tree = cert["tree"]
        defender = tree[tree[0]["children"][0]]
        defender["children"].pop()
        # Re-index only reachable nodes so rejection requires checking coverage.
        trimmed = []

        def copy(i):
            j = len(trimmed)
            node = dict(tree[i])
            trimmed.append(node)
            node["children"] = [copy(c) for c in node["children"]]
            return j

        copy(0)
        log = ["info string labtree mate 13 " + json.dumps(trimmed)]
        self.assertFalse(analyze.evidence(log, r["normalized_sfen"], 13)[0]["check"]["verified"])

    def test_budget(self):
        r = self.run_case("z076", "--nodes", "1")
        self.assertEqual(r["bounds"], dict(lower=None, upper=None))
        self.assertEqual(r["proof"]["forced"], "Unknown")


if __name__ == "__main__":
    unittest.main()
