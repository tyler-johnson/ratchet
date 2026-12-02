"""Run each executable model on a few worlds and fail if any of them reports a problem.

Most models print what they found rather than exiting nonzero, so this reads their output: every scenarios line must
hold in full, every findings dict must name no failure, and every mismatch count must be zero. The sizes are small
enough for CI; the README's commands run the models, their mutants and the strength report's model at the sizes the
documents cite.

    python3 scripts/models.py           # every run below, at CI's sizes
    python3 scripts/models.py judging   # only the commands whose path contains "judging"
"""
import ast, os, re, subprocess, sys, time

RUNS = [
    ['research/admission/sim.py', '100', '1'],
    ['research/blocks/sim.py', '200'],
    ['research/judging/sim.py', '150', '1'],
    ['research/judging/oracle.py', '150', '1'],
    ['research/judging/oracle.py', '150', '1', 'verdicts'],
    ['research/verdicts/sim.py', '60', '1'],
    ['research/proofs/sim.py', '20', '1'],
]
# Not here: the mutants, which need the README's sizes to catch every one, and the strength report's model, whose
# scenarios alone take longer than CI should wait.

SCENARIOS = re.compile(r'scenarios(?: on this model)?: (\d+) of (\d+) hold')
MISMATCHES = re.compile(r'^(\d+) mismatches')


def problems(out):
    """What a model's output says went wrong, as a list of lines."""
    found = []
    for line in out.splitlines():
        s = line.strip()
        m = SCENARIOS.search(s)
        if m and m.group(1) != m.group(2):
            found.append(s)
        m = MISMATCHES.match(s)
        if m and m.group(1) != '0':
            found.append(s)
        # A findings dict always has 'worlds', the worlds that failed; any other key is a property that broke.
        body = s.split(': ', 1)[1] if s.startswith('judging worlds on this model: ') else s
        if body.startswith('{') and body.endswith('}'):
            try:
                d = ast.literal_eval(body)
            except (ValueError, SyntaxError):
                continue
            if isinstance(d, dict) and 'worlds' in d and (d['worlds'] or len(d) > 1):
                found.append(s[:400])
    return found


def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    only = sys.argv[1:]
    failed = 0
    for run in RUNS:
        if only and not any(o in run[0] for o in only):
            continue
        t = time.time()
        # The models' worlds depend on hash order, so every run uses the same one.
        p = subprocess.run([sys.executable] + run, cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                           universal_newlines=True, env=dict(os.environ, PYTHONHASHSEED='0'))
        bad = problems(p.stdout)
        if p.returncode:
            bad.append('exited %d' % p.returncode)
        print('%-4s %-52s %4.0fs' % ('ok' if not bad else 'FAIL', ' '.join(run), time.time() - t), flush=True)
        if bad:
            failed += 1
            for b in bad:
                print('       ' + b)
            print('     output:\n' + '\n'.join('       ' + x for x in p.stdout.splitlines()[-40:]))
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main()
