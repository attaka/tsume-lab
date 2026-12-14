"""Replay USI evidence from the pinned YaneuraOu research build."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import threading
import time

if __package__:
    from .values import evaluate
else:
    from values import evaluate

REV = "7db73805414fa3878da948d25e063c60781a3a42"
RT_REV = "17ade61bc1b1dff13c93f2fedb0d809b4a9820ef"
UNKNOWN = "Unknown"


def send(proc, command, end):
    print(command, file=proc.stdin, flush=True)
    lines = []
    for raw in proc.stdout:
        line = raw.rstrip()
        if any(s in line.lower() for s in ("error", "unknown command", "no such option")):
            raise ValueError(line)
        if line:
            lines.append(line)
        if line == end or line.startswith(end + " "):
            return lines
    raise RuntimeError("USI 応答中断 " + end)


def frame(proc, root, prefix):
    cmd = "position sfen " + root
    if prefix:
        cmd += " moves " + " ".join(prefix)
    lines = send(proc, cmd + "\nd\nlabfacts", "labend")
    i = next(i for i, line in enumerate(lines) if line.startswith("sfen "))
    attack = len(prefix) % 2 == 0
    checked = lines[i+1] == "labcheck 1"
    if not attack and not checked:
        raise ValueError("王手の再生失敗")
    moves = []
    for line in lines[i+2:-1]:
        tag, usi, check, block, jp = line.split(maxsplit=4)
        if tag != "labmove" or block not in ("0", "1") or check not in ("0", "1"):
            raise ValueError(line)
        eligible = not attack or check == "1"
        moves.append(dict(usi=usi, jp=jp, check=check == "1", L0=eligible,
                          reason=("応手" if not attack else "王手" if eligible else "非王手"),
                          interposition=not attack and block == "1",
                          mate=UNKNOWN if eligible else None,
                          value=UNKNOWN if eligible else None,
                          optimal=UNKNOWN if eligible else None,
                          value_lower=None, value_upper=None,
                          lower=None, upper=None))
    return dict(ply=len(prefix), side="A" if attack else "D", checked=checked,
                sfen=lines[i][5:], board=lines[i-11:i-2], hands=lines[i-2], legal=moves)


def independent(root, moves):
    rt = subprocess.run(["target/debug/replay", root, *moves], text=True,
                        capture_output=True, timeout=5)
    if rt.returncode:
        raise ValueError(rt.stderr.strip())
    return json.loads(rt.stdout)


def position(sfen):
    board, turn, hands, _ = sfen.split()
    return board, turn, sorted(re.findall(r"\d*[a-zA-Z]", hands))


def replay(proc, root, initial, moves):
    frames = [initial]
    jp = []
    for i, usi in enumerate(moves):
        choice = next((m for m in frames[-1]["legal"] if m["usi"] == usi and m["L0"]), None)
        if choice is None:
            raise ValueError(f"{i+1}手目 {usi} は L₀ 外")
        jp.append(choice["jp"])
        frames.append(frame(proc, root, moves[:i+1]))
    other = independent(root, moves)
    if len(other) != len(frames):
        raise ValueError("再生局面数の不一致")
    for f, rt in zip(frames, other):
        legal = sorted(m["usi"] for m in f["legal"])
        if (position(f["sfen"]) != position(rt["sfen"]) or f["checked"] != rt["checked"]
                or legal != sorted(rt["legal"])):
            diff = sorted(set(legal) ^ set(rt["legal"]))
            raise ValueError(f'{f["ply"]}手後に不一致 {f["sfen"]} / {rt["sfen"]} 合法手差 {diff}')
        f["rt_match"] = True
    last = frames[-1]
    return dict(usi=moves, jp=jp, frames=frames, plies=len(moves),
                checked_no_reply=last["side"] == "D" and not last["legal"])


def compare_terminal(root, line):
    last = line["frames"][-1]
    if last["side"] != "D" or not last["legal"]:
        return
    comparison = dict(revision=RT_REV, terminal=UNKNOWN)
    last["modulo_comparison"] = comparison
    try:
        rt = subprocess.run(["target/debug/replay", "--modulo-terminal", root, *line["usi"]],
                            text=True, capture_output=True, check=True, timeout=5)
    except subprocess.SubprocessError as err:
        comparison["reason"] = type(err).__name__
        return
    result = json.loads(rt.stdout)
    if result["terminal"] is None:
        comparison["reason"] = "rust-tsume の検査上限"
    elif result["terminal"] is False:
        comparison["terminal"] = False
    else:
        captures = result["replies"]
        if (captures.keys() != {m["usi"] for m in last["legal"] if m["interposition"]}
                or len(captures) != len(last["legal"]) or not all(captures.values())):
            comparison["reason"] = "合法応手と捕獲証拠の照合不一致"
            return
        comparison.update(terminal=True, excluded=captures, remaining=[])


def evidence(log, root, depth):
    records = []
    for line in log:
        if not line.startswith("info string labtree "):
            continue
        _, _, _, kind, k, data = line.split(" ", 5)
        if int(k) != depth or kind not in ("mate", "refute"):
            raise ValueError("証拠の探索条件不一致")
        p = subprocess.run(["target/debug/verify", root, kind, k], input=data,
                           capture_output=True, text=True, timeout=10)
        check = (dict(verified=False, reason=p.stderr.strip()) if p.returncode
                 else json.loads(p.stdout))
        records.append(dict(kind=kind, k=depth, tree=json.loads(data), check=check))
    return records


def annotate(line, record):
    # Bounds include the selected edge. No transposition or history merging.
    tree = record["tree"]

    def height(i):
        return max((1 + height(c) for c in tree[i]["children"]), default=0)

    i = 0
    for f in line["frames"]:
        children = {tree[c]["move"]: c for c in tree[i]["children"]}
        for m in f["legal"]:
            if m["usi"] not in children:
                continue
            if record["kind"] == "mate":
                m.update(mate=True, upper=1 + height(children[m["usi"]]))
            else:
                m.update(lower=record["k"] - f["ply"] + 1)
            if m["upper"] is not None and (m["lower"] or 0) > m["upper"]:
                raise ValueError("候補の証明境界が矛盾")
        if f["ply"] == line["plies"]:
            return
        i = children.get(line["usi"][f["ply"]])
        if i is None:
            return


def length_line(proc, root, report, d):
    # Follow the intersection of two independently checked strategies.
    # A supplies one edge in the mate tree, D one in the refutation.
    valid = [r for r in report["certificates"] if r["check"]["verified"]]
    mate = next(r for r in valid if r["kind"] == "mate" and r["check"]["depth"] == d)
    refute = next(r for r in valid if r["kind"] == "refute" and r["k"] == d - 1)
    a, b = mate["tree"], refute["tree"]
    i = j = 0
    moves = []
    for ply in range(d):
        x = {a[c]["move"]: c for c in a[i]["children"]}
        if ply == d - 1:  # W0 is false at this attacker node.
            move, = x
        else:
            y = {b[c]["move"]: c for c in b[j]["children"]}
            move, = x.keys() & y.keys()
            j = y[move]
        moves.append(move)
        i = x[move]
    line = replay(proc, root, report["pv"]["frames"][0], moves)
    if not line["checked_no_reply"]:
        raise ValueError("証明手順の終端が詰みでない")
    annotate(line, mate)
    annotate(line, refute)
    for ply, move in enumerate(moves):
        item = next(m for m in line["frames"][ply]["legal"] if m["usi"] == move)
        if ply == d - 1:
            item["lower"] = 1
        if item["upper"] != d - ply or item["lower"] != d - ply:
            raise ValueError("証明手順の手数境界が一致しない")
    return line


def certify(proc, args, report, records):
    bounds = dict(lower=None, upper=None)
    report.update(bounds=bounds, certificates=records, model="L0, c=1")
    if "certificate" in report:
        bounds.update(lower=1, upper=1)
    if not records:
        report["tree_status"] = "証明木の出力なし"
    # A first mate tree can precede OptimalLine refinement. Use its checked
    # height, never the length of the engine's PV, for the second query.
    for record in list(records):
        if record["kind"] != "mate" or not record["check"]["verified"]:
            continue
        k = record["check"]["depth"] - 1
        if k == 0:
            bounds["lower"] = 1
            break
        go = f"go mate {args.ms} nodes {args.nodes} depth {k}"
        start = time.monotonic()
        log = send(proc, "position sfen " + args.sfen + "\n" + go, "checkmate")
        elapsed = round(1000 * (time.monotonic() - start), 3)
        records.extend(evidence(log, args.sfen, k))
        lines = [x for x in log if not x.startswith("info string labtree ")]
        report["shorter_query"] = dict(go=go, log=lines, wall_ms=elapsed,
            stop=[x for x in lines if x.startswith("info string")] or [lines[-1]],
            **{key: int(v) for key, v in re.findall(r"\b(nodes|time) (\d+)", " ".join(lines))})
        break
    for r in records:
        if not r["check"]["verified"]:
            continue
        if r["kind"] == "mate":
            bounds["upper"] = min(bounds["upper"] or 14, r["check"]["depth"])
            report["proof"].update(forced=True, no_mate=False)
        else:
            bounds["lower"] = max(bounds["lower"] or 0, r["k"] + 1)
        for name in ("pv", "reference"):
            if name in report:
                annotate(report[name], r)
    if bounds["upper"] is not None and bounds["lower"] is not None:
        if bounds["lower"] > bounds["upper"]:
            raise ValueError("根の証明境界が矛盾")
        if bounds["lower"] == bounds["upper"]:
            report["proof"]["shortest"] = bounds["upper"]
            if bounds["upper"] > 1:
                report["length_line"] = length_line(proc, args.sfen, report, bounds["upper"])


def analyze(proc, args):
    options = dict(Threads=1, USI_Hash=64, SolverType="HistoryDfpnSfenExperimental",
                   HistoryDfpnGoal="OptimalLine", HistoryDfpnTreeNodes=args.tree)
    hello = send(proc, "usi", "usiok")
    for name, value in options.items():
        if not any(line.startswith(f"option name {name} ") for line in hello):
            raise ValueError("未対応 " + name)
        print(f"setoption name {name} value {value}", file=proc.stdin)
    send(proc, "isready", "readyok")
    initial = frame(proc, args.sfen, [])
    go = f"go mate {args.ms} nodes {args.nodes} depth {args.depth}"
    start = time.monotonic()
    log = send(proc, go, "checkmate")
    elapsed = round(1000 * (time.monotonic() - start), 3)
    records = evidence(log, args.sfen, args.depth) if args.certify else []
    log = [x for x in log if not x.startswith("info string labtree ")]
    result = log[-1].split()[1:]
    status = result[0]
    found = status not in ("none", "timeout", "nomate", "notimplemented")
    if status == "notimplemented":
        raise ValueError(log[-1])
    metrics = {}
    for line in log:
        metrics.update((k, int(v)) for k, v in re.findall(r"\b(time|nodes) (\d+)", line))
    reasons = [line for line in log if line.startswith("info string")]
    pv = replay(proc, args.sfen, initial, result if found else [])
    if found and not pv["checked_no_reply"]:
        raise ValueError("PV終端に合法応手あり")
    report = dict(options=options, go=go, log=log, wall_ms=elapsed, nodes=metrics.get("nodes"),
                  engine_ms=metrics.get("time"), stop=reasons or [log[-1]],
                  search="MateFound" if found else "Timeout" if status == "timeout" else UNKNOWN,
                  history="h0", valid_init="rust-tsume validate_init passed", pv=pv, candidate=pv["usi"] if found else None,
                  candidate_reason="OptimalLine の出力を合法再生" if found else "探索結果未確定",
                  proof={k: UNKNOWN for k in ("forced", "no_mate", "shortest", "value", "optimal_moves",
                                             "main_line", "intended", "extra_solution", "equal_variation",
                                             "surplus", "complete", "repetition")},
                  after_U=UNKNOWN, U="Unknown（仕様正本の無駄合規約は未確定）")
    # At h0 the attacker is to move, so W0 is false. A verified single
    # check with an empty defence set witnesses W1 without a search tree.
    if found and pv["plies"] == 1:
        report["proof"].update(forced=True, no_mate=False, shortest=1)
        report["certificate"] = dict(model="L0, c=1", W0=False, W1=True,
                                     move=result[0], replies=[], evidence="pv.frames[0:2]")
    if args.reference:
        ref = replay(proc, args.sfen, initial, args.reference.split())
        compare_terminal(args.sfen, ref)
        report["reference"] = ref
        if found and ref["usi"] != result:
            i = next((i for i, (a,b) in enumerate(zip(result, ref["usi"])) if a != b),
                     min(len(result), ref["plies"]))
            report["difference"] = dict(ply=i+1, sfen=pv["frames"][i]["sfen"],
                                        pv=result[i:i+1], reference=ref["usi"][i:i+1])
    if args.certify:
        if "certificate" in report and not any(r["check"]["verified"] and r["kind"] == "mate" for r in records):
            tree = [dict(move="root", children=[1]), dict(move=result[0], children=[])]
            records.extend(evidence(["info string labtree mate 1 " + json.dumps(tree)], args.sfen, 1))
        certify(proc, args, report, records)
        evaluate(report, lambda moves: replay(proc, args.sfen, initial, moves))
    return report


def display(r):
    print(r["search"], r["go"], r["nodes"], "nodes", r["wall_ms"], "ms", *r["stop"])
    print(r["candidate_reason"], r["U"], "強制詰", r["proof"]["forced"],
          "最短", r["proof"]["shortest"], "作意・完全性 Unknown")
    if "optimal_lines_known" in r:
        print("V", r["proof"]["value"], "駒余り", r["proof"]["surplus"],
              "本手順の列挙完了", r["optimal_lines_complete"])
        for moves in r["optimal_lines_known"]:
            print("本手順", *moves)
    if "bounds" in r:
        print("全着手1手", r["bounds"], r.get("tree_status", ""), "検証", [{k:v for k,v in e["check"].items() if k != "finishes"} for e in r["certificates"]])
        if "shorter_query" in r:
            print("短手数の検査", r["shorter_query"])
    for name in ("pv", "length_line", "reference"):
        if name not in r:
            continue
        line = r[name]
        if name == "length_line":
            print("手数で最適な一例（V による最善性は各手を参照）")
        print(name, *line["usi"])
        print(*line["jp"])
        for f in line["frames"]:
            print(f["ply"], f["side"], f["sfen"])
            print(*f["board"], f["hands"], sep="\n")
            comparison = f.get("modulo_comparison", {})
            excluded = comparison.get("excluded", {})
            if comparison:
                print("rust-tsume の無駄合比較", comparison["terminal"],
                      comparison.get("reason", ""), "比較での除外", len(excluded))
            if "optimal_known" in f:
                print("V", f["value"], f["value_lower"], f["value_upper"],
                      "最善確定", f["optimal_known"], "所属未確定", f["optimal_pending"])
            for m in f["legal"]:
                print(m["usi"], m["jp"], m["reason"], "合候補" if m["interposition"] else "",
                      f"評価 {m['value']} [{m.get('value_lower')}, {m.get('value_upper')}] 最善 {m.get('optimal', UNKNOWN)} 手数 [{m['lower'] or '?'}, {m['upper'] or '?'}]" if m["L0"] else "対象外")
                if m["usi"] in excluded:
                    witness = excluded[m["usi"]]
                    print("  比較で除外", witness["capture"],
                          "捕獲後に通常詰み" if witness["strict_mate"] else "捕獲後に再帰判定で詰み")
    if "difference" in r:
        print("初差", r["difference"])


def run(args):
    fields = args.sfen.split()
    if (len(fields) != 4 or args.sfen != " ".join(fields) or not args.sfen.isascii()
            or fields[1] not in ("b", "w") or fields[3] != "1"
            or fields[0].count("k" if fields[1] == "b" else "K") != 1):
        raise ValueError("玉方の玉を含む初形 SFEN（手数1）が必要")
    if not (0 < args.tree <= 10**7 and 0 < args.ms <= 3600000 and
            0 < args.nodes < 2**63 and 0 < args.depth <= 13):
        raise ValueError("探索予算が範囲外")
    root = independent(args.sfen, [])[0]
    if position(args.sfen)[:2] != position(root["sfen"])[:2]:
        raise ValueError("SFEN の正規化失敗")
    original = args.sfen
    args.sfen = root["sfen"]
    binary = args.engine.resolve()
    with subprocess.Popen([str(binary)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf8") as proc:
        expired = threading.Event()

        def watchdog():
            expired.set()
            proc.kill()

        timer = threading.Timer((2 * args.ms / 1000 + 40) if args.certify else args.ms / 1000 + 15, watchdog)
        timer.start()
        try:
            report = analyze(proc, args)
            proc.communicate("quit\n", timeout=5)
            if proc.returncode:
                raise RuntimeError("USI 異常終了")
        finally:
            timer.cancel()
            if expired.is_set():
                raise subprocess.TimeoutExpired("USI watchdog", timer.interval)
            if proc.poll() is None:
                proc.kill()
    report.update(input_sfen=original, normalized_sfen=args.sfen, expected_revision=REV, binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                  patch_sha256=hashlib.sha256(Path(__file__).with_name("facts.patch").read_bytes()).hexdigest(),
                  argv=sys.argv)
    if args.certify:
        report["local_hashes"] = {str(path): hashlib.sha256(path.read_bytes()).hexdigest()
                                  for path in (Path(__file__).with_name("certificates.patch"),
                                               Path("target/debug/verify"))}
    return report


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("sfen")
    p.add_argument("--engine", type=Path, default=Path("target/ya/source/YaneuraOu-by-gcc"))
    p.add_argument("--reference")
    p.add_argument("--certify", action="store_true")
    p.add_argument("--json", action="store_true")
    for key, default in dict(depth=13, ms=1000, nodes=100000, tree=100000).items():
        p.add_argument("--" + key, type=int, default=default)
    args = p.parse_args()
    try:
        report = run(args)
    except subprocess.TimeoutExpired as e:
        print(json.dumps(dict(search="Timeout", reason=str(e))))
        sys.exit(1)
    except (ValueError, RuntimeError, OSError, StopIteration, IndexError, subprocess.SubprocessError) as e:
        print(json.dumps(dict(search="Error", reason=str(e)), ensure_ascii=False))
        sys.exit(1)
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        display(report)
