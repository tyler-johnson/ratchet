"""The rules of docs/formats.md section 3, draft 12: trying bytes (the order of checks and the reason), and copies that
wait (offer, drain, release, bounds); and section 9's reasons a genesis isn't one.

Abstract, as the rules allow. An event's body is the fields the early checks read (`under`, `seq`, `prev`), its other
references, and `deep`: what checks 8 to 13 find once every reference is held. Those read only the bytes and what they
refer to (formats section 3), so a body fixes them. A copy is a body and the key that signed it. Ids are names; the
ledger id is LEDGER, which no event is. Seats are genesis's, by id, with their keys."""
LEDGER = 'ledger-id'
# Checks 8 to 13, in their order; 'held' stands for held for a version.
DEEP = ('lines', 'seat', 'honor', 'target', 'version', 'charter', 'held')
BOUNDS = ('copies', 'account', 'events', 'bytes')
NONE = float('inf')


class Body:
    def __init__(s, id, under, seq, prev, refs=(), deep=None, share=None, verdict=None, bytes_ok=True, ledger_ok=True):
        s.id = id; s.under = under; s.seq = seq; s.prev = prev; s.refs = tuple(refs); s.deep = deep
        s.share = share            # a share: the key its grant has
        s.verdict = verdict        # a verdict: (proposal, at); `at` is a reference once the proposal is held
        s.bytes_ok = bytes_ok; s.ledger_ok = ledger_ok

    def __repr__(s): return 'Body(%s)' % s.id


class Copy:
    def __init__(s, body, signer, size=100):
        s.body = body; s.signer = signer; s.size = size

    @property
    def wire(s): return (s.body.id, s.signer)

    def __repr__(s): return 'Copy(%s,%s)' % s.wire


class Ledger:
    """What a kernel holds: events by id, as the copy admitted, and grants by id, as their keys."""
    def __init__(s, seats):
        s.events = {}; s.grants = dict(seats); s.order = []

    def held(s, x): return x in s.events or x in s.grants

    def references(s, b):
        out = {b.under} | set(b.refs) | ({b.prev} if b.prev is not None else set())
        if b.verdict is not None:
            out.add(b.verdict[0])
            if b.verdict[0] in s.events: out.add(b.verdict[1])
        return out

    def keep(s, c):
        s.events[c.body.id] = c; s.order.append(c.body.id)
        if c.body.share is not None: s.grants[c.body.id] = c.body.share

    def early(s, c):
        """Checks 1 to 5, as far as what is held lets them run: the reason, or None."""
        b = c.body
        if not b.bytes_ok: return 'bytes'
        if not b.ledger_ok: return 'ledger'
        if s.held(b.under) and b.under not in s.grants: return 'grant'
        if (b.prev is None) != (b.seq == 0): return 'chain'
        if b.prev is not None and s.held(b.prev):
            p = s.events.get(b.prev)
            if p is None or p.body.under != b.under or p.body.seq + 1 != b.seq: return 'chain'
        if b.under in s.grants and s.grants[b.under] != c.signer: return 'signature'
        return None

    def try_(s, c):
        """Trying bytes (formats section 3): ('admitted', id) / ('missing', list) / ('never', reason) / ('held',)."""
        why = s.early(c)
        if why: return ('never', why)
        missing = sorted(x for x in s.references(c.body) if not s.held(x))
        if missing: return ('missing', missing)
        if c.body.id in s.events: return ('admitted', c.body.id)
        if c.body.deep == 'held': return ('held',)
        if c.body.deep: return ('never', c.body.deep)
        s.keep(c)
        return ('admitted', c.body.id)


class W:
    """A copy that waits."""
    def __init__(s, copy, account, stamp, arrival, lst):
        s.copy = copy; s.account = account; s.stamp = stamp; s.arrival = arrival; s.list = lst


class Kernel:
    def __init__(s, seats, bounds=None):
        s.L = Ledger(seats); s.waiting = []; s.next = 0
        s.bounds = dict(bounds or {'copies': 4, 'account': 16 << 20, 'events': 100000, 'bytes': 64 << 20})

    def admit(s, c): return s.L.try_(c)

    def same(s, c): return next((w for w in s.waiting if w.copy.wire == c.wire), None)

    def full(s, c, account):
        n = lambda f: sum(f(w) for w in s.waiting)
        if n(lambda w: w.copy.body.id == c.body.id) + 1 > s.bounds['copies']: return 'copies'
        if n(lambda w: w.copy.size if w.account == account else 0) + c.size > s.bounds['account']: return 'account'
        if len(s.waiting) + 1 > s.bounds['events']: return 'events'
        if n(lambda w: w.copy.size) + c.size > s.bounds['bytes']: return 'bytes'
        return None

    def offer(s, c, account, stamp=0):
        r = s.L.try_(c)
        w = s.same(c)
        if r[0] != 'missing':
            if w: s.waiting.remove(w)
            return r
        if w:
            w.list = r[1]
            return ('waiting', r[1])
        if LEDGER in r[1]: return ('unkept', 'ledger', r[1])
        bound = s.full(c, account)
        if bound: return ('unkept', bound, r[1])
        s.waiting.append(W(c, account, stamp, s.next, r[1])); s.next += 1
        return ('waiting', r[1])

    def drain(s):
        admitted, refused = [], []
        steps = 0
        while True:
            ready = [w for w in s.waiting if any(s.L.held(x) for x in w.list)]
            if not ready: return admitted, refused
            # It ends: a copy is tried again only once something it waits for is admitted.
            steps += 1
            if steps > 100000: raise RuntimeError('drain does not end')
            w = min(ready, key=lambda w: w.arrival)
            s.waiting.remove(w)
            was = w.copy.body.id in s.L.events
            r = s.L.try_(w.copy)
            if r[0] == 'admitted':
                if not was: admitted.append(r[1])
            elif r[0] == 'missing':
                w.list = r[1]; s.waiting.append(w)
            else:
                refused.append((w, r))

    def release(s, keep):
        out = [w for w in s.waiting if not keep(w)]
        s.waiting = [w for w in s.waiting if keep(w)]
        return out

    def listing(s): return sorted(s.waiting, key=lambda w: w.arrival)


# ---- draft 11's kernel, for comparison: missing first, then grant, chain and signature.
def try_old(L, c):
    b = c.body
    if not b.bytes_ok: return ('never', 'bytes')
    if not b.ledger_ok: return ('never', 'ledger')
    missing = sorted(x for x in L.references(b) if not L.held(x))
    if missing: return ('missing', missing)
    if b.under not in L.grants: return ('never', 'grant')
    p = L.events.get(b.prev) if b.prev is not None else None
    if b.prev is None:
        if b.seq != 0: return ('never', 'chain')
    elif p is None or p.body.under != b.under or p.body.seq + 1 != b.seq: return ('never', 'chain')
    if L.grants[b.under] != c.signer: return ('never', 'signature')
    if b.id in L.events: return ('admitted', b.id)
    if b.deep == 'held': return ('held',)
    if b.deep: return ('never', b.deep)
    L.keep(c)
    return ('admitted', b.id)


def events_of(seats, copies):
    """What is an event, independent of any order (formats section 3): the least set closed under the rules."""
    E = {}; grants = dict(seats)
    while True:
        grew = False
        for c in copies:
            b = c.body
            if b.id in E or not (b.bytes_ok and b.ledger_ok) or b.deep: continue
            if grants.get(b.under) != c.signer: continue
            refs = {b.under} | set(b.refs) | ({b.prev} if b.prev is not None else set())
            if b.verdict is not None: refs |= {b.verdict[0], b.verdict[1]}
            if not all(r in E or r in seats for r in refs): continue
            if b.prev is None and b.seq != 0: continue
            if b.prev is not None:
                p = E.get(b.prev)
                if p is None or p.body.under != b.under or p.body.seq + 1 != b.seq: continue
            E[b.id] = c; grew = True
            if b.share is not None: grants[b.id] = b.share
        if not grew: return E


# ---- section 9: why a genesis isn't one. A genesis here is the set of checks it fails, each with the entries it
# fails on in the map's order; the reason is the first check's, with its first entry.
GENESIS = ('bytes', 'parent', 'protocol', 'hash', 'versions', 'nonce', 'entry', 'kernel', 'root', 'reads',
           'rule', 'order', 'propose', 'waive', 'open')
SEALED_SKIPS = ('rule', 'order', 'propose', 'waive', 'open')


def genesis_reason(fails, entries_order, sealed=False):
    """`fails`: check -> entry names failing it (empty for checks without one). 'entry' covers formats' 7 and 8, by
    entry: each entry fails as 'entry' or 'ended', and the first in the map's order names the reason."""
    for check in GENESIS:
        if sealed and check in SEALED_SKIPS: continue
        if check not in fails: continue
        names = fails[check]
        if check == 'entry':
            first = min(names, key=lambda n: entries_order.index(n[1]))
            return first
        if names:
            return (check, min(names, key=entries_order.index))
        return (check,)
    return None
