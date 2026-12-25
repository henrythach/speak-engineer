"""Checks every answer again and prints how often each way of asking worked.

python evals/score.py      needs Node, and Playwright with Chromium for round 2. Takes about a minute.
The answers are code written by an AI agent, and this runs them.
"""
import collections, concurrent.futures, json, os, subprocess, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ASKED = ["vague", "long", "word"]


def check(n, task, file, code, folder):
    os.makedirs(folder)
    path = os.path.join(folder, file)
    with open(path, "w") as f:
        f.write(code)
    run = subprocess.run(["node", "--no-warnings", os.path.join(HERE, f"check-round-{n}.js"), task, path], capture_output=True, text=True, timeout=120)
    return (run.stdout.strip().splitlines() or ["FAIL " + run.stderr[-200:]])[-1]


total = collections.Counter()
with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(4) as pool:
    for n in (1, 2):
        data = json.load(open(os.path.join(HERE, f"round-{n}.json")))
        tasks, answers = data["tasks"], data["answers"]
        # The checks have to tell good from bad: the untouched file must fail and the reference must pass.
        for kind, want in (("start", False), ("reference", True)):
            got = list(pool.map(lambda t: check(n, t, tasks[t]["file"], tasks[t][kind], f"{tmp}/{n}-{kind}-{t}"), tasks))
            bad = [t for t, g in zip(tasks, got) if (g == "PASS") != want]
            assert not bad, f"round {n}: wrong result for the {kind} of {bad}"
        now = list(pool.map(lambda a: check(n, a["task"], tasks[a["task"]]["file"], a["answer"], f"{tmp}/{n}-{a['run']}-{a['task']}"), answers))
        first, right = collections.Counter(), collections.Counter()
        for a, result in zip(answers, now):
            first[a["asked"]] += a["first_score"] == "PASS"
            right[a["asked"]] += result == "PASS"
            if result != a["first_score"]:
                print(f"  round {n}, run {a['run']}, {a['task']} ({a['asked']}): was {a['first_score']}, now {result}")
            elif result != "PASS":
                print(f"  round {n}, run {a['run']}, {a['task']} ({a['asked']}): {result}")
        total += right
        for asked in ASKED:
            words = sum(len(t[asked].split()) for t in tasks.values()) / len(tasks)
            print(f"round {n}  {asked:6} {right[asked]}/{len(answers) // 3} right, {first[asked]} before the corrections, {words:.1f} words on average")
print("both rounds:", ", ".join(f"{a} {total[a]}/96" for a in ASKED))
