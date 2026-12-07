"""Grows random sets of bytes (events, bad signatures, unknown grants, missing references, both, broken chains,
references to the ledger id, charter verdicts, shares, charter blocks that make seats, and forged copies), offers
them in random orders and in arranged batches under random bounds, drains, releases, prechecks and moves, and checks
formats section 3's promises; then the scenarios A700 to A736 the model can express. Then kept checks (formats
section 3, Kept checks): the same calls given checks and records, right and wrong, against the same calls given none
(P27 to P29), and scenarios A760 to A768 and A771 to A774. Last, `arrange`'s order in A827 to A829.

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
    'P19': 'a copy is tried by drains at most four times while it waits',
    'P20': 'after a drain a copy is signed exactly where its grant is held',
    'P21': 'a move keeps every copy, its arrival, account, stamp, list and charge, in order, the bytes here kept',
    'P22': 'a move into a ledger that lacks an event the other holds is refused, moving nothing',
    'P23': 'after a move each ledger gives arrivals no copy it holds has',
    'P24': 'a precheck answers as trying would up to check 6, and admits nothing',
    'P25': 'offered as arranged, with a drain after an offer that admits what waits, no event of a closed batch waits',
    'P26': 'a drain is due exactly when it would take a reference out of some list; when it is not, a drain does nothing',
    'P27': 'given checks or records, right or wrong, with any call, every answer, what waits and what is admitted are '
           'what giving none gives',
    'P28': 'a copy given a check or record that holds is not checked by that call, by a drain while it waits with it, '
           'moved or not, or when a ledger is rebuilt with it',
    'P29': 'a ledger gives a check, and so a record, only of an event it admitted, of the copy admitted, and only '
           'where it checked the signature or took a check: none where a record stood for it',
}


def world(rng, n):
    """Bodies in an order where each names only earlier ones, ghosts or the ledger id; then copies of each."""
    bodies, chains, shares, made_by = [], {}, {}, {}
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
            elif r < 0.08 and made_by: refs.add(rng.choice(sorted(made_by)))      # a seat a block made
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
        makes = {}
        if share is None and proposal is None and verdict is None and rng.random() < 0.06:
            # A charter block that makes a seat; what is under the seat names the block.
            makes = {'seat-%s' % id: 'k-seat-%s' % id}
        if under in made_by: refs.add(made_by[under])
        # Half the bodies that are no event still read as `[1, body, signature]`, so a check is made of them (A766);
        # which half is fixed by the id, so the worlds a seed makes are draft 16's.
        b = M.Body(id, under, seq, prev, sorted(refs), deep, share, verdict,
                   bytes_ok=odds() > 0.015, ledger_ok=odds() > 0.015, proposal=proposal, makes=makes,
                   envelope=sum(map(ord, id)) % 2 == 0)
        bodies.append(b)
        chains.setdefault(under, []).append(b)
        if share: grants.append(id); shares[id] = share
        for seat, key in makes.items(): grants.append(seat); shares[seat] = key; made_by[seat] = id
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
    charge = c.size + len(account) + 1280 + 160 * len(lst)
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
        if rng.random() < 0.08:
            # The caller rebuilds its ledger and moves what waits: into one that holds the same, more, or less, with
            # the same or tighter bounds, and where the same bytes may wait already.
            kind = rng.choice(('same', 'tight', 'more', 'less', 'dup', 'ahead'))
            data = move_data(rng, K, kind, E)
            K, ok = do_move(K, kind, data, bounds, check, copies)
            calls.append(('move', kind, data))
        if rng.random() < 0.05:
            # A precheck: what trying would say up to check 6; nothing admitted.
            c2 = rng.choice(copies)
            held = (len(K.L.events), len(K.L.grants))
            p = K.precheck(c2)
            t = copying.deepcopy(K.L).try_(c2)
            want = t if t[0] in ('never', 'missing') else None
            if t[0] in ('never',) and K.L.early(c2) is None: want = ('complete', c2.body.id)
            if t[0] in ('admitted', 'held'): want = ('complete', c2.body.id)
            check('P24', p == want and held == (len(K.L.events), len(K.L.grants)), (c2, p, t))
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
        elif call[0] == 'move': K2, _ = do_move(K2, call[1], call[2], bounds, None, copies)
        else: K2.release(lambda w, cut=call[1]: w.stamp >= cut)
    K3 = M.Kernel(SEATS, bounds)
    for call in calls:
        if call[0] == 'offer': K3.offer(byw[call[1]], call[2], call[3])
        elif call[0] == 'drain': K3.drain()
        elif call[0] == 'move': K3, _ = do_move(K3, call[1], call[2], bounds, None, copies)
        else: K3.release(lambda w, cut=call[1]: w.stamp >= cut)
    sig = lambda K: (K.L.order, [(w.copy.wire, w.arrival, sorted(w.list)) for w in K.listing()])
    check('P17', sig(K2) == sig(K3))
    # P25: every event's copy that is one, and some other copies, as one batch in a shuffled order, arranged and
    # offered to a fresh kernel under tight bounds: no event waits, whatever the junk.
    batch = list(E.values()) + rng.sample(copies, min(len(copies), rng.randrange(6)))
    rng.shuffle(batch)
    K5 = M.Kernel(SEATS, {'copies': 2, 'share': 4, 'events': 8, 'bytes': 1 << 30})
    for i in M.arrange(batch):
        r = K5.offer(batch[i], 'peer')
        if r[0] == 'admitted' and K5.drain_due(): K5.drain()
    K5.drain()
    check('P25', set(E) <= set(K5.L.events), sorted(set(E) - set(K5.L.events)))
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


def move_data(rng, K, kind, E):
    """What a move of a kind needs, drawn: events to admit first, one to leave out, or bytes waiting already."""
    if kind == 'more':
        return [c.body.id for c in E.values() if c.body.id not in K.L.events][:rng.randrange(1, 4)]
    if kind == 'less':
        held = [x for x in K.L.order]
        return rng.choice(held) if held else None
    if kind == 'dup':
        return rng.choice(K.listing()).copy.wire if K.waiting else None
    return None


def do_move(K, kind, data, bounds, check, copies):
    """A rebuilt ledger takes K's waiting copies. Returns the kernel to go on with."""
    tight = dict(bounds)
    if kind == 'tight':
        tight = {'copies': 1, 'share': 2, 'events': 2, 'bytes': 4000}
    K2 = M.Kernel(SEATS, tight); K2.L = copying.deepcopy(K.L)
    byw = {c.wire: c for c in copies}
    byid = {c.body.id: c for c in copies}
    if kind == 'more':
        for x in data:
            for c in copies:
                if c.body.id == x: K2.L.try_(c)
    if kind == 'less' and data is not None:
        K2.L.events.pop(data, None); K2.L.grants.pop(data, None)
        if data in K2.L.order: K2.L.order.remove(data)
    if kind == 'ahead':
        # This ledger kept and released copies before: its next arrival is ahead of the other's.
        for j in range(K.next + 3):
            K2.offer(M.Copy(M.Body('ahead-%d' % j, 'nobody-ahead', 0, None), 'x'), 'ahead%d' % j)
        K2.release(lambda w: False)
    if kind == 'dup' and data is not None:
        K2.bounds = {'copies': M.NONE, 'share': 2, 'events': M.NONE, 'bytes': M.NONE}
        K2.offer(byw[data], 'here', 0)
        K2.bounds = tight
    here = [(w.copy.wire, w.arrival, w.account, w.stamp, sorted(w.list), w.charge) for w in K2.listing()]
    was = [(w.copy.wire, w.arrival, w.account, w.stamp, sorted(w.list), w.charge) for w in K.listing()]
    source_next = K.next
    own_next = K2.next
    ok = K2.move(K)
    if check is not None:
        if kind == 'less' and data is not None:
            now = [(w.copy.wire, w.arrival, w.account, w.stamp, sorted(w.list), w.charge) for w in K.listing()]
            check('P22', ok is False and now == was, (kind, ok))
        else:
            check('P22', ok is True, kind)
            got = [(w.copy.wire, w.arrival, w.account, w.stamp, sorted(w.list), w.charge) for w in K2.listing()]
            if not here:
                check('P21', got == was, (kind, was, got))
            else:
                hw = {h[0] for h in here}
                rest = [x for x in was if x[0] not in hw]
                want = here + [(x[0], here[-1][1] + 1 + i) + x[2:] for i, x in enumerate(rest)]
                check('P21', got == want, (kind, want, got))
            check('P23', K.next == source_next and K2.next >= own_next and
                  all(w.arrival < K2.next for w in K2.waiting), kind)
    if kind == 'less' and data is not None and not ok:
        return K, ok
    K2.bounds = dict(bounds)
    K2.moved = True          # a move checks no bound, so what waits may be over one now
    return K2, ok


def drain_step(K, check, E, kept, done):
    want = drain_ref(K)
    arrivals = {w.copy.wire: (w.arrival, w.account, w.stamp, w.charge) for w in K.waiting}
    due = K.drain_due()
    before = sorted((w.copy.wire, sorted(w.list)) for w in K.waiting)
    admitted, refused = K.drain()
    lists = sorted((w.copy.wire, sorted(w.list)) for w in K.waiting)
    check('P26', due == bool(admitted or refused or lists != before), (due, admitted, refused))
    check('P8', (admitted, [(w.copy.wire, r) for w, r in refused], lists) == want, (admitted, want))
    for w in K.waiting + [w for w, _ in refused]:
        check('P19', getattr(w, 'tried', 0) <= 4, (w.copy, getattr(w, 'tried', 0)))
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
    check('P7', len({w.copy.wire for w in K.waiting}) == len(K.waiting), 'the same bytes twice')
    if getattr(K, 'moved', False): return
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


# ---- kept checks

SECRET, ATTACKER = 'secret', 'attacker'


def holds(v, key, id, signer):
    """Whether a check or record says `key` signed the copy, written apart from the model's."""
    if not v: return False
    if v[0] == 'checked': return (v[1], v[2], v[3]) == (key, id, signer) and key is not None
    return v[0] == 'recorded' and v[2] == ('mac', v[1], key, id, signer) and key is not None


def keys_of(bodies):
    """Every grant's key, for grants the world makes or genesis has."""
    out = dict(SEATS)
    for b in bodies:
        if b.share is not None: out[b.id] = b.share
        out.update(b.makes)
    return out


def give(rng, c, keys, records, copies):
    """What a caller gives with a copy: nothing, the right record or check, or a wrong one of each kind a caller can
    be handed: a record under another secret, of another event, made by an attacker under its own secret for this
    copy, of the honest copy for a forged one; a check under the forger's key, or of another copy."""
    x, key = c.body.id, keys.get(c.body.under)
    roll = rng.randrange(8)
    if roll == 0: return None
    if roll == 1: return M.recorded(SECRET, records.get(x))
    if roll == 2: return M.check(c, key)
    if roll == 3: return M.recorded(SECRET, M.mac('other', key, x, c.signer))
    if roll == 4: return M.recorded(SECRET, records.get(rng.choice(sorted(records)))) if records else None
    if roll == 5: return M.recorded(SECRET, M.mac(ATTACKER, key, x, c.signer))
    if roll == 6: return M.check(c, c.signer)
    o = rng.choice(copies)
    return M.check(o, keys.get(o.body.under))


def rebuilt(K, records, bounds, with_records):
    """A ledger rebuilt from the events K holds, in its order, given their records or none, taking what waits."""
    K2 = M.Kernel(SEATS, bounds)
    for x in K.L.order:
        c = K.L.events[x]
        if with_records: K2.admit_verified(c, M.recorded(SECRET, records.get(x)))
        else: K2.admit(c)
    K2.move(K)
    return K2


def state(K):
    return (K.L.order, sorted(K.L.grants.items()),
            [(w.copy.wire, w.arrival, w.account, w.stamp, sorted(w.list), w.signed, w.charge) for w in K.listing()])


def kept(rng, check, n, bounded):
    """The same calls to two kernels, one given checks and records and one given none."""
    bodies, copies = world(rng, n)
    E = M.events_of(SEATS, copies)
    keys = keys_of(bodies)
    unbounded = {'copies': M.NONE, 'share': 2, 'events': M.NONE, 'bytes': M.NONE}
    # A first run, in its own order: the records it makes of what it admitted.
    first = M.Kernel(SEATS, unbounded)
    order = list(copies); rng.shuffle(order)
    for c in order: first.offer(c, 'a')
    first.drain()
    records = {x: first.L.record_of(x, SECRET) for x in first.L.events}
    for x, r in records.items():
        c = E.get(x)
        check('P29', c is not None and r == M.mac(SECRET, keys[c.body.under], x, c.signer), x)
    check('P29', all(first.L.record_of(b.id, SECRET) is None for b in bodies if b.id not in first.L.events))
    # Some records lost, as a cache cut short.
    for x in rng.sample(sorted(records), len(records) // 4): del records[x]
    bounds = unbounded
    if bounded:
        bounds = {'copies': rng.choice((1, 2, 4)), 'share': rng.choice((1, 2, 3, 8)),
                  'events': rng.choice((3, 8, 24, 1 << 30)), 'bytes': rng.choice((8000, 30000, 90000, 1 << 30))}
    K = {'A': M.Kernel(SEATS, bounds), 'B': M.Kernel(SEATS, bounds)}
    order = list(copies); rng.shuffle(order)
    for _ in range(len(order) // 4):
        order.insert(rng.randrange(len(order) + 1), rng.choice(copies))
    byw = {c.wire: c for c in copies}
    holding = lambda c, v: holds(v, keys.get(c.body.under), c.body.id, c.signer)
    # The events each ledger admitted on a record that stood, so whose signature it never checked.
    on_record = {'A': set(), 'B': set()}

    def stood(k, c, v, was):
        x = c.body.id
        if not was and x in K[k].L.events and v is not None and v[0] == 'recorded' and holding(c, v):
            on_record[k].add(x)

    def vouches(what):
        for k in ('A', 'B'):
            L = K[k].L
            for x, c in L.events.items():
                v = L.verified(x)
                want = None if x in on_record[k] else ('checked', keys[c.body.under], x, c.signer)
                check('P29', v == want and (v is None or c.signer == keys[c.body.under]), (what, k, x, v, want))
    # What each copy that waits was given, as the rules have it: the check given with the offer that kept it, or,
    # where that was none, the first given with the same bytes since.
    tokens = {}

    def watch(what, a, b):
        check('P27', a == b and state(K['A']) == state(K['B']), (what, a, b))

    def no_checks(since, wires, what):
        bad = set(K['B'].L.checked[since:]) & set(wires)
        check('P28', not bad, (what, sorted(bad)))

    def settle_tokens():
        waiting = {w.copy.wire for w in K['B'].waiting}
        for w in list(tokens):
            if w not in waiting: del tokens[w]

    def drain():
        trusted = [w for w, v in tokens.items() if holding(byw[w], v)]
        given = dict(tokens)
        since = len(K['B'].L.checked)
        drained = lambda d: (d[0], [(w.copy.wire, r) for w, r in d[1]])
        db = K['B'].drain()
        watch('drain', drained(K['A'].drain()), drained(db))
        for x in db[0]:
            c = K['B'].L.events[x]
            stood('B', c, given.get(c.wire), False)
        no_checks(since, trusted, 'drain')
        settle_tokens()
        vouches('drain')

    for step, c in enumerate(order):
        A, B = K['A'], K['B']
        v = give(rng, c, keys, records, copies)
        acct = rng.choice(('a', 'b'))
        since = len(B.L.checked)
        was = c.body.id in B.L.events
        if rng.random() < 0.15:
            # Trying alone.
            watch('admit', A.admit(c), B.admit_verified(c, v))
        else:
            ra = A.offer(c, acct, step)
            rb = B.offer_verified(c, acct, step, v) if v is not None else B.offer(c, acct, step)
            watch('offer', ra, rb)
            if B.same(c) is not None and tokens.get(c.wire) is None: tokens[c.wire] = v
        stood('B', c, v, was)
        if holding(c, v): no_checks(since, [c.wire], 'the call')
        settle_tokens()
        if rng.random() < 0.3: drain()
        if rng.random() < 0.06:
            # Both rebuild, the one given checks with the records, and take what waits, their checks with them.
            K['A'] = rebuilt(A, records, bounds, False)
            K['B'] = rebuilt(B, records, bounds, True)
            given = [B.L.events[x] for x in B.L.order]
            on_record['A'] = set()
            on_record['B'] = {c.body.id for c in given if holding(c, M.recorded(SECRET, records.get(c.body.id)))}
            vouches('rebuild')
            no_checks(0, [c.wire for c in given if holding(c, M.recorded(SECRET, records.get(c.body.id)))], 'rebuild')
            watch('rebuild', None, None)
        if bounded and rng.random() < 0.08:
            cut = rng.randrange(step + 1)
            keep = lambda w, cut=cut: w.stamp >= cut
            watch('release', [w.copy.wire for w in K['A'].release(keep)], [w.copy.wire for w in K['B'].release(keep)])
            settle_tokens()
    drain()
    # Everything offered again with no bounds and drained: exactly the events, in both.
    for k in ('A', 'B'):
        K[k].bounds = dict(unbounded)
        for c in copies: K[k].offer(c, 'again')
    drain()
    check('P27', set(K['B'].L.events) == set(E), sorted(set(K['B'].L.events) ^ set(E)))
    vouches('end')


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
    # Each copy waits for one reference: a charge of its size, 1,280 and 160. A share of 2 of 4,000: 2,000 an account.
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
    # A717, the tries bound reached: a verdict under a share, before its share, prev, proposal and what it names.
    sh = M.Body('sh', 's0', 0, None, share='ks'); n1 = M.Body('n1', 'sh', 0, None)
    cp = M.Body('cp', 's0', 1, 'sh', proposal='charter'); x3 = M.Body('x3', 's1', 0, None); x4 = M.Body('x4', 's1', 1, 'x3')
    vv = M.Body('vv', 'sh', 1, 'n1', ['x3'], verdict=('cp', 'x4'))
    K = k(); K.offer(M.Copy(vv, 'ks'), 'a')
    w = K.waiting[0]
    for b, key in ((sh, 'k0'), (n1, 'ks'), (cp, 'k0')):
        K.offer(M.Copy(b, key), 'a'); K.drain()
    K.offer(M.Copy(x3, 'k1'), 'a'); K.offer(M.Copy(x4, 'k1'), 'a'); ad, _ = K.drain()
    out['A717'] = out['A717'] and ad == ['vv'] and w.tried == 4
    # A726: a catch-up from one peer under a share of 8, the batch offered each after what it names: one pass.
    H, last = [], {}
    for i in range(300):
        for me, other in (('s0', 's1'), ('s1', 's0')):
            prev = last.get(me)
            b = M.Body('%s-%05d' % (me, i), me, i, prev.id if prev else None, [last[other].id] if other in last else [])
            last[me] = b; H.append(M.Copy(b, SEATS[me], 200))
    K = k({'copies': 3, 'share': 8, 'events': 800, 'bytes': 512 << 20})
    batch = sorted(H, key=lambda c: (c.body.under, c.body.seq))
    for i in M.arrange(batch): K.offer(batch[i], 'peer')
    K.drain()
    out['A726'] = len(K.L.events) == 600 and not K.waiting
    # A728: the same bytes wait in both ledgers at a move: the one here keeps waiting.
    h = M.Copy(M.Body('h', 's0', 1, 'ghost-p'), 'k0')
    new, old = k(), k(); new.offer(h, 'b'); old.offer(h, 'a'); ok = new.move(old)
    new.release(lambda w: w.account != 'a'); r = new.offer(h, 'c')
    out['A728'] = ok and [(w.copy.body.id, w.account) for w in new.listing()] == [('h', 'b')] and r[0] == 'waiting'
    # A729: refused into a ledger that lacks an event; the other ledger's next arrival goes on from its own.
    old = k(); old.offer(M.Copy(M.Body('p0', 's1', 0, None), 'k1'), 'a'); old.offer(h, 'a')
    new = k(); r1 = new.move(old); w_before = [w.arrival for w in old.listing()]
    new.L.try_(M.Copy(M.Body('p0', 's1', 0, None), 'k1')); r2 = new.move(old)
    old.offer(M.Copy(M.Body('q', 's0', 1, 'ghost-q'), 'k0'), 'a')
    out['A729'] = r1 is False and w_before == [0] and r2 is True and [w.arrival for w in old.listing()] == [1]
    # A721: the charge is the bytes, the account's length, 1,280 and 160 for each reference.
    K = k(); K.offer(M.Copy(M.Body('cg', 's0', 1, 'gx', ['gy']), 'k0', 300), 'account7')
    out['A721'] = K.waiting[0].charge == 300 + len('account7') + 1280 + 160 * 2
    # A734: a block that makes seat c, and an event that names c (in `seen`, not the block), before it: arranged,
    # the block first.
    # The block's chain sorts after the event's, so only what the block makes puts it first.
    blk = M.Body('blk', 's1', 0, None, makes={'seat-c': 'kc'})
    under_c = M.Body('uc', 's0', 0, None, ['seat-c'])
    batch = [M.Copy(under_c, 'k0'), M.Copy(blk, 'k1')]
    order = M.arrange(batch)
    K = k({'copies': 3, 'share': 2, 'events': 2, 'bytes': 1 << 30})
    rs = [K.offer(batch[i], 'p') for i in order]
    out['A734'] = order == [1, 0] and [r[0] for r in rs] == ['admitted', 'admitted']
    # Bytes that don't read go first, as given, and nothing names them.
    junk = M.Body('jj', 's0', 0, None, bytes_ok=False)
    out['A734'] = out['A734'] and M.arrange([M.Copy(under_c, 'k0'), M.Copy(blk, 'k1'), M.Copy(junk, 'k0')])[0] == 2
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
    out.update(kept_scenarios())
    out.update(arrange_scenarios())
    return out


def arrange_scenarios():
    """A827 to A829: `arrange`'s order (formats section 3, Offering a batch), which round 4 found no test pinned."""
    out = {}
    # A827: an item goes after every copy of what it names, not the first placed: a forged copy of `x` and the honest
    # one, in either order, then `y` under the seat that sorts first, naming `x`. Offered so, nothing waits.
    x = M.Body('x', 's1', 0, None); y = M.Body('y', 's0', 0, None, ['x'])
    ok = True
    for batch in ([M.Copy(x, 'evil'), M.Copy(x, 'k1'), M.Copy(y, 'k0')],
                  [M.Copy(x, 'k1'), M.Copy(x, 'evil'), M.Copy(y, 'k0')]):
        order = M.arrange(batch)
        K = M.Kernel(SEATS)
        rs = [K.offer(batch[i], 'p') for i in order]
        ok &= order[2] == 2 and not K.waiting and sorted(K.L.events) == ['x', 'y'] and all(r[0] != 'waiting' for r in rs)
    out['A827'] = ok
    # A828: ties go by `under`, then `seq`, then as they came.
    h = M.Body('h', 's1', 0, None); w = M.Body('w', 's0', 0, None)
    w0 = M.Body('w0', 's0', 0, None); w1 = M.Body('w1', 's0', 1, 'w0')
    out['A828'] = (M.arrange([M.Copy(h, 'k1'), M.Copy(w, 'k0')]) == [1, 0]
                   and M.arrange([M.Copy(w, 'k0'), M.Copy(h, 'k1')]) == [0, 1]
                   and M.arrange([M.Copy(h, 'k1'), M.Copy(w1, 'k0'), M.Copy(w0, 'k0')]) == [2, 1, 0])
    # A829: a verdict's `at` counts as named: a verdict under the seat that sorts first whose `at` is `x`, which it
    # names nowhere else, goes after `x`.
    v = M.Body('v', 's0', 0, None, verdict=('cp', 'x'))
    out['A829'] = (M.arrange([M.Copy(v, 'k0'), M.Copy(x, 'k1')]) == [1, 0]
                   and M.arrange([M.Copy(x, 'k1'), M.Copy(v, 'k0')]) == [0, 1])
    return out


def kept_scenarios():
    """A760 to A768: kept checks (formats section 3, Kept checks)."""
    out = {}
    k = lambda: M.Kernel(SEATS, {'copies': M.NONE, 'share': 2, 'events': M.NONE, 'bytes': M.NONE})
    x = M.Body('x', 's0', 0, None)
    honest, evil = M.Copy(x, 'k0'), M.Copy(x, 'evil')
    # A760: a forger's check of its own copy under its own key is passed over.
    K = k(); r = K.admit_verified(evil, M.check(evil, 'evil'))
    out['A760'] = r == ('never', 'signature') and not K.L.events
    # A761: a record of the honest copy stands for no forged copy of the same id.
    first = k(); first.admit(honest); rec = first.L.record_of('x', SECRET)
    K = k(); r1 = K.admit_verified(evil, M.recorded(SECRET, rec)); r2 = K.admit_verified(honest, M.recorded(SECRET, rec))
    out['A761'] = r1 == ('never', 'signature') and r2 == ('admitted', 'x') and K.L.checked == [evil.wire]
    # A762: a record under another secret, or one an attacker made under its own, is passed over.
    K = k(); r1 = K.admit_verified(evil, M.recorded(SECRET, M.mac(ATTACKER, 'k0', 'x', 'evil')))
    r2 = K.admit_verified(honest, M.recorded('other', rec))
    out['A762'] = r1 == ('never', 'signature') and r2 == ('admitted', 'x') and K.L.checked == [evil.wire, honest.wire]
    # A763: a copy that waits keeps its check, and the drain takes it; a forged one waits and is refused.
    sh = M.Body('sh', 's0', 0, None, share='ks'); ev = M.Body('ev', 'sh', 0, None)
    good_ev, bad_ev = M.Copy(ev, 'ks'), M.Copy(ev, 'evil')
    first = k(); first.admit(M.Copy(sh, 'k0')); first.admit(good_ev); rev = first.L.record_of('ev', SECRET)
    K = k()
    r1 = K.offer_verified(bad_ev, 'p', 0, M.check(bad_ev, 'evil'))
    r2 = K.offer_verified(good_ev, 'p', 1, M.recorded(SECRET, rev))
    K.offer(M.Copy(sh, 'k0'), 'p', 2); ad, rf = K.drain()
    out['A763'] = (r1 == r2 == ('waiting', ['sh']) and ad == ['ev'] and [r for _, r in rf] == [('never', 'signature')]
                   and good_ev.wire not in K.L.checked)
    # A764: a rebuilt ledger takes what waits with its checks.
    y = M.Body('y', 's1', 0, None, ['x'])
    first = k(); first.admit(honest); first.admit(M.Copy(y, 'k1'))
    ry, rx = first.L.record_of('y', SECRET), first.L.record_of('x', SECRET)
    old = k(); old.offer_verified(M.Copy(y, 'k1'), 'p', 0, M.recorded(SECRET, ry))
    new = k(); new.admit_verified(honest, M.recorded(SECRET, rx)); new.move(old); ad, _ = new.drain()
    out['A764'] = ad == ['y'] and not new.L.checked
    # A765: records only of events admitted.
    K = k(); K.admit(evil)
    out['A765'] = K.L.record_of('x', SECRET) is None and K.L.verified('x') is None
    # A766: a check only where the key signed the copy.
    # Bytes that read as `[1, body, signature]` whose body is no event: a check where the key signed them, which
    # stands for nothing, since check 1 refuses them first; none of bytes that don't read so.
    no_event = M.Copy(M.Body('nb', 's0', 0, None, bytes_ok=False, envelope=True), 'k0')
    no_envelope = M.Copy(M.Body('nv', 's0', 0, None, bytes_ok=False, envelope=False), 'k0')
    K = k()
    out['A766'] = (M.check(honest, 'k0') is not None and M.check(honest, 'k1') is None and M.check(evil, 'k0') is None
                   and M.check(no_event, 'k0') is not None and M.check(no_event, 'k1') is None
                   and M.check(no_envelope, 'k0') is None
                   and K.admit_verified(no_event, M.check(no_event, 'k0')) == ('never', 'bytes'))
    # A767: records cut short cost only checks; A768: records of a first run hold in any order.
    z = M.Body('z', 's0', 1, 'x')
    copies = [honest, M.Copy(y, 'k1'), M.Copy(z, 'k0')]
    first = k()
    for c in copies: first.admit(c)
    records = {c.body.id: first.L.record_of(c.body.id, SECRET) for c in copies}
    plain, short = k(), k()
    for c in reversed(copies):
        plain.offer(c, 'p')
        short.offer_verified(c, 'p', 0, M.recorded(SECRET, None if c.body.id == 'y' else records[c.body.id]))
    plain.drain(); short.drain()
    out['A767'] = plain.L.order == short.L.order and set(short.L.checked) == {M.Copy(y, 'k1').wire}
    every = k()
    for c in reversed(copies): every.offer_verified(c, 'p', 0, M.recorded(SECRET, records[c.body.id]))
    every.drain()
    out['A768'] = every.L.order == plain.L.order and not every.L.checked
    # A771: a precheck runs checks 1 to 6 only: bytes whose every reference is held and that fail a later check are
    # complete to it, and not an event to trying.
    bad = M.Copy(M.Body('bad', 's0', 0, None, deep='honor'), 'k0')
    K = k()
    out['A771'] = K.precheck(bad) == ('complete', 'bad') and K.admit(bad) == ('never', 'honor')
    # A772: whoever holds the secret admits a forged copy with a record of it; the ledger then gives no check or
    # record of that event, nor of one admitted on an honest record; one checked, or given a check or a record
    # that doesn't hold, has the kernel's check.
    K = k(); r = K.admit_verified(evil, M.recorded(SECRET, M.mac(SECRET, 'k0', 'x', 'evil')))
    a772 = r == ('admitted', 'x') and K.L.verified('x') is None and K.L.record_of('x', SECRET) is None
    first = k(); first.admit(honest); rec = first.L.record_of('x', SECRET)
    K = k(); K.admit_verified(honest, M.recorded(SECRET, rec)); a772 = a772 and K.L.verified('x') is None
    for v in (M.check(honest, 'k0'), M.recorded(SECRET, M.mac('other', 'k0', 'x', 'k0')), None):
        K = k(); K.admit_verified(honest, v)
        a772 = a772 and K.L.verified('x') == ('checked', 'k0', 'x', 'k0') and K.L.record_of('x', SECRET) == rec
    out['A772'] = a772
    # A774: a move onto bytes that wait already keeps the copy here, which has no check, and the moved one's check
    # goes with the moved copy: the drain checks the signature.
    old = k(); old.offer_verified(good_ev, 'p', 0, M.recorded(SECRET, rev))
    new = k(); new.offer(good_ev, 'q', 0)
    moved = new.move(old)
    new.offer(M.Copy(sh, 'k0'), 'q', 1); ad, _ = new.drain()
    out['A774'] = moved and ad == ['ev'] and good_ev.wire in new.L.checked
    return out


def run(worlds, seed, quiet=False):
    rng = random.Random(seed)
    check = Check()
    for i in range(worlds):
        one(rng, check, rng.randrange(6, 26), bounded=i % 2 == 1)
    # Kept checks, from a stream of their own, so the worlds above are as they were.
    krng = random.Random(seed * 7919 + 1)
    for i in range(worlds):
        kept(krng, check, krng.randrange(6, 26), bounded=i % 2 == 1)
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
