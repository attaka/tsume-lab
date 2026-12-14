"""#222 §§2–3. Fold accepted evidence only, keyed by exact move history."""

UNKNOWN = "Unknown"


def plus_one(v):
    return (v[0] + 1, v[1]) if v is not None else None


def evaluate(report, replay_line):
    facts = {}

    def fold(path, entries):
        attack = len(path) % 2 == 0
        lo, hi = (1 if attack else 0, 0), None
        children = {}
        covered = False
        finishes = None
        for r, i in entries:
            tree = r["tree"]
            ids = tree[i]["children"]
            if r["kind"] == "refute":
                remaining = r["k"] - len(path)
                lo = max(lo, (remaining + 1, 0))
                covered |= attack and remaining > 0
            else:
                covered |= not attack
            for j in ids:
                children.setdefault(tree[j]["move"], []).append((r, j))
            checks = r["check"]["finishes"].get(str(i))
            if checks is not None:
                if finishes is not None and finishes != checks:
                    raise ValueError("終端観測が矛盾")
                finishes = checks

        edges = {}
        for move, group in children.items():
            a, b = fold(path + (move,), group)
            edges[move] = plus_one(a), plus_one(b)
        if finishes is not None:
            if not children.keys() <= finishes.keys():
                raise ValueError("王手集合が矛盾")
            covered = True
            for move, bit in finishes.items():
                if bit is None:
                    a, b = edges.get(move, ((1, 0), None))
                    edges[move] = max(a, (3, 0)), b
                else:
                    edges[move] = (1, bit), (1, bit)
                    facts[path + (move,)] = ((0, bit), (0, bit), {}, True)

        lows = [a for a, b in edges.values()]
        highs = [b for a, b in edges.values() if b is not None]
        if attack:
            if covered and lows:
                lo = max(lo, min(lows))
            hi = min(highs, default=None)
        elif edges:
            lo = max(lo, max(lows))
            if covered and len(highs) == len(edges):
                hi = max(highs)
        # Empty A has no finite upper proof. M is assigned by its parent.
        if hi is not None and lo > hi:
            raise ValueError("評価値の証明境界が矛盾")
        facts[path] = lo, hi, edges, covered
        return lo, hi

    valid = [(r, 0) for r in report["certificates"] if r["check"]["verified"]]
    if not valid:
        return
    fold((), valid)
    # Traverse only certified optimal edges. Unknown siblings prevent
    # exhaustive enumeration but do not invalidate a witnessed line.
    lines = []

    def collect(path):
        lo, hi, edges, covered = facts[path]
        if lo != hi:
            return False
        if lo[0] == 0:
            lines.append(list(path))
            return True
        complete = covered
        for move, (a, b) in sorted(edges.items()):
            if a == b == lo:
                if not collect(path + (move,)):
                    complete = False
            elif a <= lo and (b is None or lo <= b):
                complete = False
        return complete

    report["optimal_lines_complete"] = collect(())
    report["optimal_lines_known"] = lines
    replays = [report[name] for name in ("pv", "reference", "length_line") if name in report]
    by_moves = {tuple(line["usi"]): line for line in replays}
    report["optimal_lines"] = []
    for moves in lines:
        line = by_moves.get(tuple(moves))
        if line is None:
            line = replay_line(moves)
            replays.append(line)
        report["optimal_lines"].append(line)
    for line in replays:
        for f in line["frames"]:
            path = tuple(line["usi"][:f["ply"]])
            if path not in facts:
                continue
            lo, hi, edges, covered = facts[path]
            legal = {m["usi"]: m for m in f["legal"] if m["L0"]}
            if not edges.keys() <= legal.keys() or (covered and edges.keys() != legal.keys()):
                raise ValueError("L₀ の被覆が不一致")
            best, pending = [], []
            for move, m in legal.items():
                a, b = edges.get(move, (None, None))
                if b is not None and a > b:
                    raise ValueError("着手評価の証明境界が矛盾")
                status = UNKNOWN
                if a == b == lo == hi:
                    best.append(move)
                    status = True
                elif (hi is not None and a is not None and a > hi) or (b is not None and b < lo):
                    status = False
                else:
                    pending.append(move)
                m.update(value_lower=a, value_upper=b, optimal=status,
                         value=a if a == b and a is not None else UNKNOWN)
                if a is not None:
                    m["lower"] = a[0]
                if b is not None:
                    m.update(mate=True, upper=b[0])
            f.update(value_lower=lo, value_upper=hi, value=lo if lo == hi else UNKNOWN,
                     optimal_known=sorted(best), optimal_pending=sorted(pending),
                     optimal_moves=sorted(best) if not pending and lo == hi else UNKNOWN)
    root = report["pv"]["frames"][0]
    report["proof"].update(value=root["value"], optimal_moves=root["optimal_moves"])

    if lines:
        report["proof"]["main_line"] = lines[0]
    if root["value"] != UNKNOWN:
        report["proof"]["surplus"] = root["value"][1] == 0
