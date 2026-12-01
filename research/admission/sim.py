"""Grows random sets of bytes (events, bad signatures, unknown grants, missing references, both, broken chains,
references to the ledger id, charter verdicts, shares and their forged copies), offers them in random orders under
random bounds, and checks formats section 3's promises; then the scenarios A700 to A716.

    PYTHONHASHSEED=0 python research/admission/sim.py [worlds] [seed]
"""
import copy as copying, heapq, random, sys
import model as M

SEATS = {'s0': 'k0', 's1': 'k1'}
PROMISES = {
    'P1': 'with no bounds, offering everything in any order and draining admits exactly the events',
    'P2': 'not an event only for bytes that are none',
    'P3': 'with every reference held, the reason draft 11 gave',
    'P4': 'missing lists exactly the references not held, rising',
    'P5': 'missing only when no check whose inputs are held fails',
    'P6': 'the answer depends only on which references are held, not the order they came',
    'P7': 'no bound is ever passed',
    'P8': "drain admits and refuses what draft 1's drain does, in its order, leaving the same lists",
    'P9': 'after drain each copy waits for exactly what trying it finds missing',
    'P10': 'a copy kept is never lost: it waits, or was admitted, refused, released or settled by an offer',
    'P11': 'not kept is never final: offered again with no bounds, every event is admitted',
    'P12': 'nothing waits for the ledger id',
    'P13': 'an arrival, account and stamp never change while a copy waits',
    'P14': 'admitted only for bytes signed by their grant\'s key',
    'P15': 'an offer that settles bytes takes the same bytes out of waiting',
    'P16': 'release takes out exactly what the test refuses',
    'P17': 'the same calls give the same answers',
    'P18': 'not kept for a bound only where keeping it would pass that bound, the first in order',
    'P19': 'a copy is tried by drains at most five times while it waits',
    'P20': 'after a drain a copy is signed exactly where its grant is held',
    'P21': 'a move keeps every copy, its arrival, account, stamp, list and charge, in order',
}


def world(rng, n):
    """Bodies in an order where each names only earlier ones, ghosts or the ledger id; then copies of each."""
    bodies, chains, shares = [], {}, {}
    scale = rng.choice((0.0, 0.5, 1.0))          # how faulty the world is
    odds = lambda: rng.random() / scale if scale else 1.0
    grants = list(SEATS)
    for i in range(n):
        id = 'e%d' % i
        roll = odds()
        if roll < 0.03: under = 'ghost-share-%d' % rng.randrange(3)
        elif roll < 0.05 and bodies: under = rng.choice(bodies).id                     # maybe no grant
        else: under = rng.choice(grants)
        mine = chains.get(under, [])
        prev, seq = (mine[-1].id, mine[-1].seq + 1) if mine else (None, 0)
        fault = odds()
        if fault < 0.015: prev, seq = None, rng.randrange(1, 4)
        elif fault < 0.03 and prev is not None: seq = 0
        elif fault < 0.045 and bodies: other = rng.choice(bodies); prev, seq = other.id, other.seq + 1
        elif fault < 0.055: prev, seq = rng.choice(list(SEATS)), 1
        elif fault < 0.07: prev, seq = 'ghost-%d' % rng.randrange(5), rng.randrange(1, 3)
        elif fault < 0.08 and mine: seq += 1
        refs = set()
        for _ in range(rng.randrange(3)):
            r = odds()
            if r < 0.03: refs.add('ghost-%d' % rng.randrange(5))
            elif r < 0.045: refs.add(M.LEDGER)
            elif bodies: refs.add(rng.choice(bodies).id)
        deep = rng.choice(M.DEEP) if odds() < 0.04 else None
        share = None
        if rng.random() < 0.2: share = 'k-%s' % id
        verdict = None
        proposal = None
        if share is None and rng.random() < 0.25: proposal = rng.choice(('charter', 'charter', 'main'))
        if share is None and proposal is None and rng.random() < 0.12 and bodies:
            roll = rng.random()
            at = (rng.choice(bodies).id if roll < 0.7 else M.LEDGER if roll < 0.85 else 'ghost-%d' % rng.randrange(5))
            target = rng.choice(bodies).id if rng.random() < 0.9 else rng.choice(list(SEATS))
            verdict = (target, at)
        b = M.Body(id, under, seq, prev, sorted(refs), deep, share, verdict,
                   bytes_ok=odds() > 0.015, ledger_ok=odds() > 0.015, proposal=proposal)
        bodies.append(b)
        chains.setdefault(under, []).append(b)
        if share: grants.append(id); shares[id] = share
    keys = dict(SEATS, **shares)
    copies = []
    for b in bodies:
        honest = keys.get(b.under, 'k-%s' % b.under)
        if rng.random() < 0.93: copies.append(M.Copy(b, honest, rng.randrange(50, 3000)))
        for f in range(rng.choice((0, 0, 0, 1, 2))): copies.append(M.Copy(b, 'evil-%d' % f, rng.randrange(50, 3000)))
    # The shares named but never made: forged and honest copies under them both wait forever.
    return bodies, copies


def good(E, c):
    return E.get(c.body.id) is not None and E[c.body.id].signer == c.signer


def snapshot(L):
    s = M.Ledger({}); s.events = dict(L.events); s.grants = dict(L.grants); s.order = list(L.order)
    return s


def drain_ref(K):
    """Draft 1's drain, event-driven and written apart from the model's: a heap by arrival, every copy woken by
    anything in its list that becomes held."""
    K = copying.deepcopy(K)
    by = {}
    for w in K.waiting:
        for x in w.list: by.setdefault(x, []).append(w)
    heap = [(w.arrival, id(w), w) for w in K.waiting if any(K.L.held(x) for x in w.list)]
    heapq.heapify(heap); out_a, out_r, gone = [], [], set()
    while heap:
        _, _, w = heapq.heappop(heap)
        if id(w) in gone or w not in K.waiting: continue
        K.waiting.remove(w); gone.add(id(w))
        before = set(K.L.events) | set(K.L.grants)
        was = w.copy.body.id in K.L.events
        r = K.L.try_(w.copy)
        if r[0] == 'admitted':
            if not was: out_a.append(r[1])
        elif r[0] == 'missing':
            w.list = set(r[1]); K.waiting.append(w); gone.discard(id(w))
            for x in w.list: by.setdefault(x, []).append(w)
        else: out_r.append((w.copy.wire, r))
        for x in (set(K.L.events) | set(K.L.grants)) - before:
            for v in by.get(x, []):
                if v in K.waiting: heapq.heappush(heap, (v.arrival, id(v), v))
    # Lists as they then are: what trying each finds missing.
    lists = sorted((w.copy.wire, sorted(x for x in w.list if not K.L.held(x))) for w in K.waiting)
    return out_a, out_r, lists


class Check:
    def __init__(s): s.fails = {}; s.counts = {}

    def __call__(s, name, ok, what=''):
        s.counts[name] = s.counts.get(name, 0) + 1
        if not ok: s.fails.setdefault(name, what)


def early_ok(L, c):
    """Checks 1 to 5 written apart from the model's."""
    b = c.body
    if not (b.bytes_ok and b.ledger_ok): return False
    if b.under in L.events and b.under not in L.grants: return False
    if b.prev is None and b.seq != 0: return False
    if b.prev is not None and b.seq == 0: return False
    if b.prev is not None and (b.prev in L.events or b.prev in L.grants):
        p = L.events.get(b.prev)
        if not p or (p.body.under, p.body.seq + 1) != (b.under, b.seq): return False
    return not (b.under in L.grants and L.grants[b.under] != c.signer)


def bound_due(K, c, account, lst):
    """The first bound keeping `c` would pass, from what waits, written apart from the model's."""
    charge = c.size + 1024 + 160 * len(lst)
    share = max(2, K.bounds['share'])
    same = [w for w in K.waiting if w.copy.body.id == c.body.id]
    mine = [w for w in K.waiting if w.account == account]
    for name, over in (('copies', len(same) + 1 > K.bounds['copies']),
                       ('account', len(mine) + 1 > K.bounds['events'] / share or
                        sum(w.charge for w in mine) + charge > K.bounds['bytes'] / share),
                       ('events', len(K.waiting) + 1 > K.bounds['events']),
                       ('bytes', sum(w.charge for w in K.waiting) + charge > K.bounds['bytes'])):
        if over: return name
    return None


def watch(K, check, E, c, r, account=None):
    """What every answer to trying `c` must be, given the ledger as it was before."""
    L = K.L
    fresh = not any(w.copy.wire == c.wire for w in K.waiting)
    if r[0] == 'unkept' and r[1] != 'ledger': check('P18', r[1] == bound_due(K, c, account, r[2]), (c, r))
    if r[0] == 'waiting' and fresh and M.LEDGER not in r[1]:
        check('P18', bound_due(K, c, account, r[1]) is None, (c, r))
    if r[0] == 'never': check('P2', not good(E, c), (c, r))
    if r[0] == 'admitted': check('P14', good(E, c), (c, r))
    if r[0] in ('missing', 'waiting', 'unkept'):
        lst = r[-1]
        want = sorted(x for x in L.references(c.body) if not L.held(x))
        check('P4', lst == want, (c, lst, want))
        check('P5', early_ok(L, c), (c, r))


def one(rng, check, n, bounded):
    bodies, copies = world(rng, n)
    E = M.events_of(SEATS, copies)
    bounds = None
    if bounded:
        bounds = {'copies': rng.choice((1, 2, 4)), 'share': rng.choice((1, 2, 3, 8)),
                  'events': rng.choice((3, 8, 24, 1 << 30)), 'bytes': rng.choice((8000, 30000, 90000, 1 << 30))}
    else:
        bounds = {'copies': M.NONE, 'share': 2, 'events': M.NONE, 'bytes': M.NONE}
    K = M.Kernel(SEATS, bounds)
    order = list(copies); rng.shuffle(order)
    # Some copies offered again, by another account, later.
    for _ in range(len(order) // 8):
        order.insert(rng.randrange(len(order) + 1), rng.choice(copies))
    accounts = ('a', 'b', 'c')
    kept, done = {}, set()       # wire -> arrival of each copy kept; wires accounted for
    calls = []
    for step, c in enumerate(order):
        # Reasons against draft 11's, where every reference is held.
        if all(K.L.held(x) for x in K.L.references(c.body)):
            old, new = M.try_old(snapshot(K.L), c), copying.deepcopy(K.L).try_(c)
            check('P3', old == new, (c, old, new))
        acct, stamp = rng.choice(accounts), step
        before = {w.copy.wire: (w.arrival, w.account, w.stamp, w.charge) for w in K.waiting}
        Lb = copying.deepcopy(K)
        r = K.offer(c, acct, stamp)
        calls.append(('offer', c.wire, acct, stamp))
        watch(Lb, check, E, c, r, acct)
        if r[0] == 'waiting' and c.wire not in kept: kept[c.wire] = True
        if r[0] == 'waiting' and c.wire in before:
            w = K.same(c)
            check('P13', w is not None and (w.arrival, w.account, w.stamp, w.charge) == before[c.wire], c)
        if r[0] in ('admitted', 'never', 'held'):
            check('P15', all(w.copy.wire != c.wire for w in K.waiting), c)
            done.add(c.wire)
        check('P12', all(M.LEDGER not in w.list for w in K.waiting))
        for w in K.waiting:
            if w.copy.wire in before:
                check('P13', before[w.copy.wire] == (w.arrival, w.account, w.stamp, w.charge), w.copy)
        bound_check(K, check)
        if rng.random() < 0.3:
            drain_step(K, check, E, kept, done)
            calls.append(('drain',))
        if rng.random() < 0.05:
            # The caller rebuilds its ledger and moves what waits.
            K2 = M.Kernel(SEATS, bounds); K2.L = copying.deepcopy(K.L)
            was = [(w.copy.wire, w.arrival, w.account, w.stamp, sorted(w.list), w.charge) for w in K.listing()]
            K2.move(K); K = K2
            now = [(w.copy.wire, w.arrival, w.account, w.stamp, sorted(w.list), w.charge) for w in K.listing()]
            check('P21', was == now, (was, now))
            calls.append(('move',))
        if bounded and rng.random() < 0.1:
            cut = rng.randrange(step + 1)
            keep = lambda w, cut=cut: w.stamp >= cut
            want = [w.copy.wire for w in K.listing() if not keep(w)]
            out = K.release(keep)
            calls.append(('release', cut))
            check('P16', [w.copy.wire for w in out] == want and all(keep(w) for w in K.waiting)
                  and [w.arrival for w in out] == sorted(w.arrival for w in out), cut)
            done.update(want)
    drain_step(K, check, E, kept, done)
    # P10: everything kept is waiting, admitted, refused, released, or settled by an offer.
    waiting = {w.copy.wire for w in K.waiting}
    for wire in kept:
        check('P10', wire in waiting or wire in done or wire[0] in K.L.events, wire)
    if not bounded:
        check('P1', set(K.L.events) == set(E), (sorted(set(K.L.events) ^ set(E))))
        # Draft 11's kernel, retried to a fixpoint, admits the same.
        L, rest = M.Ledger(SEATS), list(order)
        while True:
            nxt = [c for c in rest if M.try_old(L, c)[0] == 'missing']
            if len(nxt) == len(rest): break
            rest = nxt
        check('P1', set(L.events) == set(E), 'draft 11 differs')
    else:
        # P11: lift the bounds, offer everything again, drain: exactly the events.
        K.bounds = {'copies': M.NONE, 'share': 2, 'events': M.NONE, 'bytes': M.NONE}
        for c in order: K.offer(c, 'again')
        K.drain()
        check('P11', set(K.L.events) == set(E), sorted(set(K.L.events) ^ set(E)))
    # P17: the same calls again.
    byw = {c.wire: c for c in copies}
    K2 = M.Kernel(SEATS, bounds)
    for call in calls:
        if call[0] == 'offer': K2.offer(byw[call[1]], call[2], call[3])
        elif call[0] == 'drain': K2.drain()
        elif call[0] == 'move':
            fresh = M.Kernel(SEATS, bounds); fresh.L = copying.deepcopy(K2.L); fresh.move(K2); K2 = fresh
        else: K2.release(lambda w, cut=call[1]: w.stamp >= cut)
    K3 = M.Kernel(SEATS, bounds)
    for call in calls:
        if call[0] == 'offer': K3.offer(byw[call[1]], call[2], call[3])
        elif call[0] == 'drain': K3.drain()
        elif call[0] == 'move':
            fresh = M.Kernel(SEATS, bounds); fresh.L = copying.deepcopy(K3.L); fresh.move(K3); K3 = fresh
        else: K3.release(lambda w, cut=call[1]: w.stamp >= cut)
    sig = lambda K: (K.L.order, [(w.copy.wire, w.arrival, sorted(w.list)) for w in K.listing()])
    check('P17', sig(K2) == sig(K3))
    # P6: one copy, tried on two ledgers holding the same events admitted in different orders.
    held = [E[b.id] for b in bodies if b.id in E]
    if held:
        keep = set(rng.sample(range(len(held)), rng.randrange(len(held) + 1)))
        sub = [c for i, c in enumerate(held) if i in keep]
        def build(seq):
            L = M.Ledger(SEATS); rest = list(seq)
            while rest:
                nxt = [c for c in rest if L.try_(c)[0] == 'missing']
                if len(nxt) == len(rest): break
                rest = nxt
            return L
        a = sub[:]; rng.shuffle(a); b = sub[:]; rng.shuffle(b)
        La, Lb = build(a), build(b)
        if set(La.events) == set(Lb.events):
            for c in rng.sample(copies, min(5, len(copies))):
                ra, rb = copying.deepcopy(La).try_(c), copying.deepcopy(Lb).try_(c)
                check('P6', ra == rb, (c, ra, rb))


def drain_step(K, check, E, kept, done):
    want = drain_ref(K)
    arrivals = {w.copy.wire: (w.arrival, w.account, w.stamp, w.charge) for w in K.waiting}
    admitted, refused = K.drain()
    lists = sorted((w.copy.wire, sorted(w.list)) for w in K.waiting)
    check('P8', (admitted, [(w.copy.wire, r) for w, r in refused], lists) == want, (admitted, want))
    for w in K.waiting + [w for w, _ in refused]:
        check('P19', getattr(w, 'tried', 0) <= 5, (w.copy, getattr(w, 'tried', 0)))
    for w in K.waiting:
        check('P20', w.signed == (w.copy.body.under in K.L.grants), w.copy)
    for w, r in refused:
        done.add(w.copy.wire)
        check('P2', r[0] == 'held' or not good(E, w.copy), (w.copy, r))
    for a in admitted: done.add((a, E[a].signer) if a in E else (a, None))
    for w in K.waiting:
        check('P13', arrivals.get(w.copy.wire, (w.arrival, w.account, w.stamp, w.charge))
              == (w.arrival, w.account, w.stamp, w.charge), w.copy)
        check('P9', all(not K.L.held(x) for x in w.list), w.copy)
        check('P9', copying.deepcopy(K.L).try_(w.copy) == ('missing', sorted(w.list)), w.copy)
    check('P12', all(M.LEDGER not in w.list for w in K.waiting))
    bound_check(K, check)


def bound_check(K, check):
    b = K.bounds
    share = max(2, b['share'])
    ids, accts, counts = {}, {}, {}
    for w in K.waiting:
        ids[w.copy.body.id] = ids.get(w.copy.body.id, 0) + 1
        accts[w.account] = accts.get(w.account, 0) + w.charge
        counts[w.account] = counts.get(w.account, 0) + 1
    check('P7', all(v <= b['copies'] for v in ids.values()), ids)
    check('P7', all(v <= b['bytes'] / share for v in accts.values()), accts)
    check('P7', all(v <= b['events'] / share for v in counts.values()), counts)
    check('P7', len(K.waiting) <= b['events'])
    check('P7', sum(w.charge for w in K.waiting) <= b['bytes'])
    check('P7', len({w.copy.wire for w in K.waiting}) == len(K.waiting), 'the same bytes twice')


# ---- scenarios
def scenarios():
    out = {}
    S = SEATS
    def k(bounds=None): return M.Kernel(S, bounds)
    x = M.Body('x', 's1', 0, None)
    # A700, A701
    a = M.Body('a', 's0', 0, None, ['x'])
    K = k(); r = K.offer(M.Copy(a, 'evil'), 'p')
    out['A700'] = r == ('never', 'signature') and not K.waiting
    K = k(); r1 = K.offer(M.Copy(a, 'k0'), 'p'); r2 = K.offer(M.Copy(x, 'k1'), 'p'); ad, _ = K.drain()
    out['A701'] = r1 == ('waiting', ['x']) and r2 == ('admitted', 'x') and ad == ['a']
    # A702, in both orders; A715
    sh = M.Body('sh', 's0', 0, None, share='ks')
    ev = M.Body('ev', 'sh', 0, None)
    ok = True
    for first in ('ks', 'evil'):
        K = k(); second = 'evil' if first == 'ks' else 'ks'
        K.offer(M.Copy(ev, first), 'p'); K.offer(M.Copy(ev, second), 'q'); w = len(K.waiting)
        K.offer(M.Copy(sh, 'k0'), 'p'); ad, rf = K.drain()
        ok &= w == 2 and ad == ['ev'] and [r for _, r in rf] == [('never', 'signature')] and K.L.events['ev'].signer == 'ks'
    out['A702'] = ok
    ev2 = M.Body('ev2', 'sh', 0, None, ['ghost'])
    K = k(); K.offer(M.Copy(ev2, 'evil'), 'p'); K.offer(M.Copy(sh, 'k0'), 'p'); ad, rf = K.drain()
    out['A715'] = [r for _, r in rf] == [('never', 'signature')] and not K.waiting
    # A703
    out['A703'] = (k().offer(M.Copy(M.Body('c', 's0', 3, None, ['x']), 'k0'), 'p') == ('never', 'chain') and
                   k().offer(M.Copy(M.Body('c', 's0', 0, 'x'), 'k0'), 'p') == ('never', 'chain'))
    # A704
    p = M.Body('p', 's1', 0, None)
    bad = M.Copy(M.Body('d', 's0', 1, 'p', ['ghost']), 'evil')
    K = k(); K.offer(M.Copy(p, 'k1'), 'p'); r_both = K.offer(bad, 'p')
    r_grant = k().offer(bad, 'p')
    nog = M.Copy(M.Body('d', 'shz', 1, 'pz', ['ghost']), 'evil')
    r_none = k().offer(nog, 'p')
    out['A704'] = r_both == ('never', 'chain') and r_grant == ('never', 'signature') and r_none[0] == 'waiting'
    # A705
    K = k(); K.offer(M.Copy(x, 'k1'), 'p')
    out['A705'] = K.offer(M.Copy(M.Body('g', 'x', 0, None, ['ghost']), 'k1'), 'p') == ('never', 'grant')
    # A707
    # Each copy waits for one reference: a charge of its size, 1,024 and 160. A share of 2 of 4,000: 2,000 an account.
    K = k({'copies': 4, 'share': 2, 'events': 100, 'bytes': 4000})
    y1, y2 = M.Copy(M.Body('y1', 's0', 1, 'gh'), 'k0', 200), M.Copy(M.Body('y2', 's1', 1, 'gh'), 'k1', 100)
    y3 = M.Copy(M.Body('y3', 's1', 2, 'gh2'), 'k1', 50)
    r1 = K.offer(y1, 'p'); r2 = K.offer(y2, 'p'); r3 = K.offer(y2, 'q')
    K.release(lambda w: w.account != 'p'); r4 = K.offer(y2, 'p'); r5 = K.offer(y3, 'p')
    owner = {w.copy.body.id: w.account for w in K.waiting}
    out['A707'] = (r1[0] == 'waiting' and r2 == ('unkept', 'account', ['gh']) and r3[0] == 'waiting' and
                   r4[0] == 'waiting' and r5[0] == 'waiting' and owner == {'y2': 'q', 'y3': 'p'})
    # A708
    chain = [M.Body('c%d' % i, 's0', i, 'c%d' % (i - 1) if i else None) for i in range(50)]
    K = k()
    for b in reversed(chain[1:]): K.offer(M.Copy(b, 'k0'), 'p')
    K.offer(M.Copy(chain[0], 'k0'), 'p'); ad, _ = K.drain()
    out['A708'] = ad == ['c%d' % i for i in range(1, 50)] and len(K.L.events) == 50
    # A709
    out['A709'] = k().offer(M.Copy(M.Body('l', 's0', 0, None, [M.LEDGER]), 'k0'), 'p')[:2] == ('unkept', 'ledger')
    # A710
    K = k(); r = K.offer(M.Copy(M.Body('h', 's0', 0, None, deep='held'), 'k0'), 'p')
    out['A710'] = r == ('held',) and not K.waiting
    # A711
    pr = M.Body('pr', 's1', 0, None, proposal='charter'); at = M.Body('at', 's1', 1, 'pr')
    v = M.Body('v', 's0', 0, None, verdict=('pr', 'at'))
    K = k(); r1 = K.offer(M.Copy(v, 'k0'), 'p'); K.offer(M.Copy(pr, 'k1'), 'p'); a1, _ = K.drain()
    l1 = K.waiting[0].list if K.waiting else None
    K.offer(M.Copy(at, 'k1'), 'p'); a2, _ = K.drain()
    K2 = k(); K2.offer(M.Copy(v, 'k0'), 'p'); K2.bounds = {'copies': 0, 'share': 2, 'events': 0, 'bytes': 0}
    K2.offer(M.Copy(pr, 'k1'), 'p'); K2.drain()
    out['A711'] = (r1 == ('waiting', ['pr']) and a1 == [] and l1 == {'at'} and a2 == ['v'] and
                   [w.list for w in K2.waiting] == [{'at'}])
    # A716
    K = k(); w = M.Copy(a, 'k0'); K.offer(w, 'p'); K.admit(M.Copy(x, 'k1')); r = K.offer(w, 'q')
    out['A716'] = r == ('admitted', 'a') and not K.waiting
    # A713: genesis reasons
    out['A713'] = (M.genesis_reason({'waive': ['oblige/x'], 'open': []}) == ('waive', 'oblige/x') and
                   M.genesis_reason({'parent': [], 'protocol': [], 'nonce': []}) == ('parent',) and
                   M.genesis_reason({'protocol': [], 'nonce': []}) == ('protocol',) and
                   M.genesis_reason({'entry': [('ended', 'seat/a'), ('entry', 'oblige/x')], 'kernel': []})
                   == ('entry', 'oblige/x') and
                   M.genesis_reason({'entry': [('ended', 'ended/x'), ('entry', 'ended/x')]}) == ('entry', 'ended/x') and
                   M.genesis_reason({'rule': [], 'waive': ['oblige/x']}, sealed=True) is None)
    # A725: the lowest name as bytes, though `seat/c` comes first in the encoded map.
    out['A725'] = M.genesis_reason({'entry': [('entry', 'seat/c'), ('entry', 'seat/bb')]}) == ('entry', 'seat/bb')
    # A717: junk naming a chain is tried by no drain while its grant is missing.
    chain = [M.Body('c%d' % i, 's0', i, 'c%d' % (i - 1) if i else None) for i in range(60)]
    K = k({'copies': M.NONE, 'share': 2, 'events': M.NONE, 'bytes': M.NONE})
    for j in range(30): K.offer(M.Copy(M.Body('j%d' % j, 'nobody-%d' % j, 0, None, [b.id for b in chain]), 'x'), 'e')
    for b in reversed(chain[1:]): K.offer(M.Copy(b, 'k0'), 'e')
    K.offer(M.Copy(chain[0], 'k0'), 'e'); K.tries = 0; ad, _ = K.drain()
    out['A717'] = len(ad) == 59 and K.tries == 59 and all(w.list == {'nobody-%s' % w.copy.body.id[1:]}
                                                         for w in K.waiting if w.copy.body.id.startswith('j'))
    # A718: one account stops at its share; another's copies are still kept.
    K = k({'copies': 4, 'share': 4, 'events': 40, 'bytes': 10 ** 9})
    n = 0
    while K.offer(M.Copy(M.Body('f%d' % n, 'nobody-%d' % n, 0, None), 'x', 10), 'evil')[0] == 'waiting': n += 1
    last = K.offer(M.Copy(M.Body('f%d' % n, 'nobody-%d' % n, 0, None), 'x', 10), 'evil')
    other = K.offer(M.Copy(M.Body('g', 'nobody-g', 0, None), 'x', 10), 'honest')
    out['A718'] = n == 10 and last[:2] == ('unkept', 'account') and other[0] == 'waiting'
    # A719: a move keeps the oldest; a newer copy is refused when a bound is reached.
    B = {'copies': 3, 'share': 2, 'events': 4, 'bytes': 10 ** 9}
    old = k(B); old.offer(M.Copy(M.Body('h', 's0', 1, 'nh'), 'k0'), 'honest', 1)
    for j in range(3): old.offer(M.Copy(M.Body('lo%d' % j, '\x00low%d' % j, 0, None), 'x'), 'evil2' if j else 'evil', 2 + j)
    new = k(B); new.move(old)
    r = new.offer(M.Copy(M.Body('lo9', '\x00low9', 0, None), 'x'), 'evil3', 9)
    # Into a ledger with tighter bounds that already holds a copy: none put out, numbered on in their order.
    old2 = k(B)
    for j in range(3): old2.offer(M.Copy(M.Body('m%d' % j, 'nobody-m%d' % j, 0, None), 'x'), 'e%d' % j, j)
    tight = k({'copies': 1, 'share': 2, 'events': 2, 'bytes': 10 ** 9})
    tight.offer(M.Copy(M.Body('t', 'nobody-t', 0, None), 'x'), 'e', 0)
    tight.move(old2)
    out['A719'] = ([w.copy.body.id for w in new.listing()] == ['h', 'lo0', 'lo1', 'lo2'] and
                   [w.arrival for w in new.listing()] == [0, 1, 2, 3] and r[:2] == ('unkept', 'events') and
                   [(w.copy.body.id, w.arrival) for w in tight.listing()] == [('t', 0), ('m0', 1), ('m1', 2), ('m2', 3)])
    # A722: a charter verdict whose `at` is the ledger id never waits on it.
    cp = M.Body('cp', 's1', 0, None, proposal='charter')
    vl = M.Body('vl', 's0', 0, None, verdict=('cp', M.LEDGER))
    K = k(); r1 = K.offer(M.Copy(vl, 'k0'), 'p'); K.offer(M.Copy(cp, 'k1'), 'p'); ad, _ = K.drain()
    out['A722'] = r1 == ('waiting', ['cp']) and ad == ['vl'] and not K.waiting
    # A723: no `at` for another commons' proposal; `target` on a held event that is no proposal.
    xp = M.Body('xp', 's1', 0, None, proposal='main'); vx = M.Body('vx', 's0', 0, None, verdict=('xp', 'ghost-9'))
    K = k(); K.offer(M.Copy(xp, 'k1'), 'p'); r1 = K.offer(M.Copy(vx, 'k0'), 'p')
    nn = M.Body('nn', 's1', 0, None); vn = M.Body('vn', 's0', 0, None, verdict=('nn', 'ghost-9'))
    K = k(); K.offer(M.Copy(nn, 'k1'), 'p'); r2 = K.offer(M.Copy(vn, 'k0'), 'p')
    out['A723'] = r1 == ('admitted', 'vx') and r2 == ('never', 'target')
    # A724: release by arrival after a drain put a copy back.
    x0 = M.Body('x0', 's1', 0, None); a_ = M.Body('a_', 's0', 0, None, ['x0', 'ghost-1']); b_ = M.Body('b_', 's0', 1, 'a_')
    K = k(); K.offer(M.Copy(a_, 'k0'), 'p', 0); K.offer(M.Copy(b_, 'k0'), 'p', 1); K.offer(M.Copy(x0, 'k1'), 'p', 2)
    K.drain(); out['A724'] = [w.copy.body.id for w in K.release(lambda w: False)] == ['a_', 'b_']
    return out


def run(worlds, seed, quiet=False):
    rng = random.Random(seed)
    check = Check()
    for i in range(worlds):
        one(rng, check, rng.randrange(6, 26), bounded=i % 2 == 1)
    sc = scenarios()
    return check, sc


if __name__ == '__main__':
    worlds = int(sys.argv[1]) if len(sys.argv) > 1 else 400
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    check, sc = run(worlds, seed)
    for name in PROMISES:
        print('%-4s %-6s %7d  %s' % (name, 'FAIL' if name in check.fails else 'ok', check.counts.get(name, 0), PROMISES[name]))
        if name in check.fails: print('      e.g.', check.fails[name])
    bad = [s for s, ok in sc.items() if not ok]
    print('scenarios: %d of %d hold%s' % (len(sc) - len(bad), len(sc), (', failing: ' + ' '.join(bad)) if bad else ''))
    sys.exit(1 if check.fails or bad else 0)
