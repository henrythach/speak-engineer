"""Temporary: closes a word opened from a topic link many times in WebKit, on the code before and after the fix, and logs what happens to the address."""
import concurrent.futures, os, subprocess, sys
import check

LOG = """window.log = []; const t0 = performance.now(), say = (...a) => log.push(Math.round(performance.now() - t0) + ' ' + a.join(' '));
for (const k of ['pushState', 'replaceState', 'go']) { const f = history[k].bind(history); history[k] = (...a) => { say(k, JSON.stringify(a)); return f(...a); }; }
addEventListener('popstate', () => say('popstate', location.href, JSON.stringify(history.state)), true);
for (const k of ['animationend', 'cancel', 'click', 'hashchange']) addEventListener(k, e => { const t = e.target; if (k !== 'animationend' || t.id === 'l-word') say(k, t.id || t.localName, t.className, e.animationName || '', e.pseudoElement || '', JSON.stringify(history.state)); }, true);"""


def once(base, n):
    b = check.launch("webkit")
    c = b.new_context(**{k: v for k, v in check.playwright().devices["iPhone 15"].items() if k != "default_browser_type"})
    c.add_init_script(check.SEED); c.add_init_script(LOG)
    p = c.new_page()
    try:
        p.goto(base + "words/#topic-security"); check.settle(p)
        wrong = list(check.closed_in_topic(p, "Phone"))
        return wrong, p.evaluate("log")
    except Exception as e:
        return [str(e)[:200]], []
    finally:
        c.close()


def main():
    subprocess.run(["git", "worktree", "add", "-q", "--detach", "/tmp/before", "9b87ffe"], check=True)
    for name, root in (("before", "/tmp/before"), ("after", check.ROOT)):
        base = check.build(root, f"/tmp/out-{name}")
        with concurrent.futures.ProcessPoolExecutor(os.cpu_count()) as pool:
            res = list(pool.map(once, [base] * 60, range(60)))
        bad = [r for r in res if r[0]]
        print(f"PROBE {name}: {len(bad)} of 60 wrong", flush=True)
        for w, l in bad[:3] + [r for r in res if not r[0]][:1]:
            print("PROBE", w, *l, sep="\nPROBE   ", flush=True)


if __name__ == "__main__":
    main()
