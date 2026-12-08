"""The rules of docs/formats.md section 3, draft 12 as revised: trying bytes (the order of checks and the reason), and
copies that wait (offer, drain, release, move, bounds); and section 9's reasons a genesis isn't one.

Abstract, as the rules allow. An event's body is the fields the early checks read (`under`, `seq`, `prev`), its other
references, and `deep`: what checks 8 to 13 find once every reference is held. Those read only the bytes and what they
refer to (formats section 3), so a body fixes them. A copy is a body and the key that signed it, and its size. Ids are
names; the ledger id is LEDGER, which no event is. Seats are genesis's, by id, with their keys. A body that is a
proposal says so, and whether it is the charter's; a verdict names its proposal and its `at`.

Kept checks (formats section 3, Kept checks): a check that a key signed a copy is ('checked', key, id, signer), made
only where the signer is the key; a record of one under a secret is its MAC, modeled as the tuple it covers, which a
caller without the secret can't make; a record given is ('recorded', secret, mac). Trying takes either in place of
the signature check only where it is of the grant's key, the copy's id and its signer. A ledger gives a check of an
event it admitted only where it checked the signature or took a check: none where a record stood for it, since that
admission trusted the record's secret and a check trusts nothing."""
LEDGER = 'ledger-id'
# Checks 8 to 13, in their order; 'held' stands for held for a version.
DEEP = ('lines', 'seat', 'honor', 'target', 'version', 'charter', 'held')
BOUNDS = ('copies', 'share', 'events', 'bytes')
NONE = float('inf')
REFERENCE_CHARGE = 160
COPY_CHARGE = 1280


def mac(secret, key, id, signer): return ('mac', secret, key, id, signer)


def check(c, key):
    """A check that `key` signed the copy, or None: the kernel's own, apart from trying. Made of any bytes that read
    as `[1, body, signature]` (`envelope`), a body that is no event included: check 1 refuses those before check 5,
    so such a check stands for nothing (formats section 3, Kept checks; P326, A766)."""
    return ('checked', key, c.body.id, c.signer) if c.body.envelope and c.signer == key else None


def recorded(secret, record): return ('recorded', secret, record)


def record(v, secret):
    """The record of a check under a secret; None for a record or nothing."""
    return mac(secret, *v[1:]) if v is not None and v[0] == 'checked' else None


def holds(v, key, id, signer):
    """Whether a check or record given says that `key` signed the copy `(id, signer)`."""
    if v is None: return False
    if v[0] == 'checked': return v[1:] == (key, id, signer)
    if v[0] == 'recorded': return v[2] == mac(v[1], key, id, signer)
    return False


class Body:
    def __init__(s, id, under, seq, prev, refs=(), deep=None, share=None, verdict=None, bytes_ok=True, ledger_ok=True,
                 proposal=None, makes=None, envelope=None):
        s.id = id; s.under = under; s.seq = seq; s.prev = prev; s.refs = tuple(refs); s.deep = deep
        s.share = share            # a share: the key its grant has
        s.verdict = verdict        # a verdict: (proposal, at)
        s.proposal = proposal      # a proposal: 'charter', or the commons it is of; None for anything else
        s.bytes_ok = bytes_ok; s.ledger_ok = ledger_ok
        # Whether the bytes read as `[1, body, signature]`: all that do check 1, and some whose body is no event.
        s.envelope = bytes_ok if envelope is None else (bytes_ok or envelope)
        s.makes = dict(makes or {})  # a charter block: the seats its `seat/` rows make, each with its key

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
        s.given = None        # a check or record given with the copy being tried
        s.checked = []        # the copies whose signature trying checked, in order
        s.stood = False       # whether a record stood for the signature of the copy being tried
        s.on_record = set()   # the events admitted on a record, their signature unchecked

    def signed(s, c):
        """Check 5 with the grant held: a check given that holds, or else the signature itself."""
        key = s.grants[c.body.under]
        if holds(s.given, key, c.body.id, c.signer):
            s.stood = s.given[0] == 'recorded'
            return True
        s.checked.append(c.wire)
        return key == c.signer

    def try_given(s, c, v):
        """Trying with a check or record given (formats section 3, Kept checks)."""
        s.given = v
        try: return s.try_(c)
        finally: s.given = None

    def verified(s, x):
        """A check of an admitted event's signature: its grant's key signed the copy admitted. None for one admitted
        on a record, whose signature was never checked."""
        c = s.events.get(x)
        if c is None or x in s.on_record: return None
        return ('checked', s.grants[c.body.under], x, c.signer)

    def record_of(s, x, secret): return record(s.verified(x), secret)

    def held(s, x): return x in s.events or x in s.grants

    def charter_proposal(s, x):
        return x in s.events and s.events[x].body.proposal == 'charter'

    def references(s, b):
        out = {b.under} | set(b.refs) | ({b.prev} if b.prev is not None else set())
        if b.verdict is not None:
            p, at = b.verdict
            out.add(p)
            # A charter verdict's `at` is one once its proposal is held and is a charter proposal, and never the
            # ledger id.
            if s.charter_proposal(p) and at != LEDGER: out.add(at)
        return out

    def keep(s, c):
        s.events[c.body.id] = c; s.order.append(c.body.id)
        if c.body.share is not None: s.grants[c.body.id] = c.body.share
        s.grants.update(c.body.makes)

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
        if b.under in s.grants and not s.signed(c): return 'signature'
        return None

    def deep(s, b):
        """Checks 8 to 13: the body's own, and a verdict's 0 that is held and no proposal is `target`."""
        if b.deep and DEEP.index(b.deep) < DEEP.index('target'): return b.deep
        if b.verdict is not None and b.verdict[0] in s.events and s.events[b.verdict[0]].body.proposal is None:
            return 'target'
        if b.verdict is not None and b.verdict[0] in s.grants: return 'target'
        return b.deep

    def try_(s, c):
        """Trying bytes (formats section 3): ('admitted', id) / ('missing', list) / ('never', reason) / ('held',)."""
        s.stood = False
        why = s.early(c)
        if why: return ('never', why)
        missing = sorted(x for x in s.references(c.body) if not s.held(x))
        if missing: return ('missing', missing)
        if c.body.id in s.events: return ('admitted', c.body.id)
        deep = s.deep(c.body)
        if deep == 'held': return ('held',)
        if deep: return ('never', deep)
        s.keep(c)
        if s.stood: s.on_record.add(c.body.id)
        return ('admitted', c.body.id)


class W:
    """A copy that waits."""
    def __init__(s, copy, account, stamp, arrival, lst, signed, charge):
        s.copy = copy; s.account = account; s.stamp = stamp; s.arrival = arrival; s.list = set(lst)
        s.signed = signed; s.charge = charge

    def triggers(s):
        b = s.copy.body
        return {b.under} | ({b.prev} if b.prev is not None else set()) | ({b.verdict[0]} if b.verdict else set())


class Kernel:
    def __init__(s, seats, bounds=None):
        s.L = Ledger(seats); s.waiting = []; s.next = 0
        s.bounds = dict(bounds or {'copies': 4, 'share': 4, 'events': 100000, 'bytes': 64 << 20})
        s.tries = 0             # tries a drain made, for its cost

    def admit(s, c): return s.L.try_(c)

    def admit_verified(s, c, v): return s.L.try_given(c, v)

    def offer_verified(s, c, account, stamp, v):
        """An offer with a check or record given: the answers of `offer`; a copy that waits keeps it, and bytes that
        wait already take it if they have none."""
        s.L.given = v
        try: r = s.offer(c, account, stamp)
        finally: s.L.given = None
        w = s.same(c)
        if w is not None and getattr(w, 'verified', None) is None: w.verified = v
        return r

    def same(s, c): return next((w for w in s.waiting if w.copy.wire == c.wire), None)

    def per_account(s):
        share = max(s.bounds['share'], 2)
        return s.bounds['events'] / share, s.bounds['bytes'] / share

    def full(s, c, account, charge):
        n = lambda f: sum(f(w) for w in s.waiting)
        count, most = s.per_account()
        if n(lambda w: w.copy.body.id == c.body.id) + 1 > s.bounds['copies']: return 'copies'
        if (n(lambda w: w.account == account) + 1 > count or
                n(lambda w: w.charge if w.account == account else 0) + charge > most): return 'account'
        if len(s.waiting) + 1 > s.bounds['events']: return 'events'
        if n(lambda w: w.charge) + charge > s.bounds['bytes']: return 'bytes'
        return None

    def offer(s, c, account, stamp=0):
        r = s.L.try_(c)
        w = s.same(c)
        if r[0] != 'missing':
            if w: s.waiting.remove(w)
            return r
        signed = c.body.under in s.L.grants
        if w:
            w.list = set(r[1]); w.signed = signed
            return ('waiting', r[1])
        if LEDGER in r[1]: return ('unkept', 'ledger', r[1])
        charge = c.size + len(account) + COPY_CHARGE + REFERENCE_CHARGE * len(r[1])
        bound = s.full(c, account, charge)
        if bound: return ('unkept', bound, r[1])
        s.waiting.append(W(c, account, stamp, s.next, r[1], signed, charge)); s.next += 1
        return ('waiting', r[1])

    def drain_due(s):
        """Some waiting copy's list names a reference that has been held since it named it: only then does a drain
        do anything."""
        return any(s.L.held(x) for w in s.waiting for x in w.list)

    def drain(s):
        """Held references leave every list; a copy that lost a trigger, or whose list emptied, is ready; the ready
        copy of lowest arrival is tried, again and again."""
        admitted, refused = [], []
        ready = set()
        def settle():
            for w in s.waiting:
                gone = {x for x in w.list if s.L.held(x)}
                if gone:
                    w.list = w.list - gone
                    if not w.list or gone & w.triggers(): ready.add(id(w))
        settle()
        steps = 0
        while True:
            pick = [w for w in s.waiting if id(w) in ready]
            if not pick: return admitted, refused
            # It ends: a copy is ready again only once something it waits for is admitted.
            steps += 1
            if steps > 20000: raise RuntimeError('drain does not end')
            w = min(pick, key=lambda w: w.arrival)
            ready.discard(id(w)); s.waiting.remove(w)
            s.tries += 1; w.tried = getattr(w, 'tried', 0) + 1
            was = w.copy.body.id in s.L.events
            r = s.L.try_given(w.copy, getattr(w, 'verified', None))
            if r[0] == 'admitted':
                if not was: admitted.append(r[1])
            elif r[0] == 'missing':
                w.list = set(r[1]); w.signed = w.copy.body.under in s.L.grants; s.waiting.append(w)
            else:
                refused.append((w, r))
            settle()

    def release(s, keep):
        out = sorted((w for w in s.waiting if not keep(w)), key=lambda w: w.arrival)
        s.waiting = [w for w in s.waiting if keep(w)]
        return out

    def move(s, other):
        """Takes another kernel's waiting copies, in arrival order, checking no bound. Refused (False, nothing moved)
        unless this ledger holds every event the other does. A copy whose bytes wait here already isn't moved. The
        other keeps its next arrival."""
        if not all(x in s.L.events for x in other.L.events): return False
        moved = sorted(other.waiting, key=lambda w: w.arrival)
        other.waiting = []
        here = {w.copy.wire for w in s.waiting}
        moved = [w for w in moved if w.copy.wire not in here]
        if not s.waiting:
            s.next = max(s.next, other.next)
            s.waiting = moved
        else:
            for w in moved:
                w.arrival = s.next; s.next += 1
                s.waiting.append(w)
        return True

    def precheck(s, c):
        """Checks 1 to 6, admitting nothing: ('never', reason), ('missing', list) or ('complete', id)."""
        why = s.L.early(c)
        if why: return ('never', why)
        missing = sorted(x for x in s.L.references(c.body) if not s.L.held(x))
        if missing: return ('missing', missing)
        return ('complete', c.body.id)

    def listing(s): return sorted(s.waiting, key=lambda w: w.arrival)


def arrange(copies):
    """A batch's order (formats section 3, Offering a batch): each after every copy of what it names in the batch, a
    seat counting as the charter block that makes it; then by `under` and `seq`, then as given. Bytes that don't
    read go first, as given, and nothing names them. Each id is waited on once, whatever its copies."""
    reads = lambda c: c.body.bytes_ok
    stands = lambda c: {c.body.id} | set(c.body.makes)
    left = {}
    for c in copies:
        if reads(c):
            for x in stands(c): left[x] = left.get(x, 0) + 1
    names = lambda c: ({c.body.under} | set(c.body.refs) | ({c.body.prev} if c.body.prev is not None else set())
                       | (set(c.body.verdict) if c.body.verdict else set()))
    waits, users = [0] * len(copies), {}
    for i, c in enumerate(copies):
        if not reads(c): continue
        for r in names(c) - stands(c):
            if r in left:
                waits[i] += 1; users.setdefault(r, []).append(i)
    key = lambda i: (0, i) if not reads(copies[i]) else (1, str(copies[i].body.under), copies[i].body.seq, i)
    ready = sorted((i for i in range(len(copies)) if waits[i] == 0), key=key)
    out = []
    while ready:
        i = ready.pop(0); out.append(i)
        if not reads(copies[i]): continue
        for x in stands(copies[i]):
            left[x] -= 1
            if left[x]: continue
            for u in users.pop(x, []):
                waits[u] -= 1
                if waits[u] == 0: ready.append(u); ready.sort(key=key)
    placed = set(out)
    return out + sorted((i for i in range(len(copies)) if i not in placed), key=key)


def drain_draft1(K):
    """Draft 1's drain: every copy whose list holds something held now is tried, lowest arrival first. Kept to show
    draft 2's admits and refuses the same, in the same order."""
    admitted, refused = [], []
    while True:
        ready = [w for w in K.waiting if any(K.L.held(x) for x in w.list)]
        if not ready: return admitted, refused
        w = min(ready, key=lambda w: w.arrival)
        K.waiting.remove(w)
        K.tries += 1
        was = w.copy.body.id in K.L.events
        r = K.L.try_(w.copy)
        if r[0] == 'admitted':
            if not was: admitted.append(r[1])
        elif r[0] == 'missing':
            w.list = set(r[1]); w.signed = w.copy.body.under in K.L.grants; K.waiting.append(w)
        else:
            refused.append((w, r))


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
    deep = L.deep(b)
    if deep == 'held': return ('held',)
    if deep: return ('never', deep)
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
            if b.verdict is not None:
                p, at = b.verdict
                refs.add(p)
                if p in E and E[p].body.proposal == 'charter' and at != LEDGER: refs.add(at)
            if not all(r in E or r in grants for r in refs): continue
            if b.verdict is not None and (b.verdict[0] in seats or E[b.verdict[0]].body.proposal is None): continue
            if b.prev is None and b.seq != 0: continue
            if b.prev is not None:
                p = E.get(b.prev)
                if p is None or p.body.under != b.under or p.body.seq + 1 != b.seq: continue
            E[b.id] = c; grew = True
            if b.share is not None: grants[b.id] = b.share
            grants.update(b.makes)
        if not grew: return E


# ---- section 9: why a genesis isn't one. A genesis here is the set of checks it fails, each with the entries it
# fails on; the reason is the first check's, with its lowest entry name as bytes.
GENESIS = ('bytes', 'parent', 'protocol', 'hash', 'versions', 'nonce', 'entry', 'kernel', 'root', 'reads',
           'rule', 'order', 'propose', 'waive', 'open')
SEALED_SKIPS = ('rule', 'order', 'propose', 'waive', 'open')


def genesis_reason(fails, sealed=False):
    """`fails`: check -> entry names failing it (empty for checks without one), names as bytes. 'entry' covers
    formats' 7 and 8, by entry: each entry fails as 'entry' or 'ended' (7 first within one entry), and the lowest
    name as bytes names the reason."""
    for check in GENESIS:
        if sealed and check in SEALED_SKIPS: continue
        if check not in fails: continue
        names = fails[check]
        if check == 'entry':
            low = min(n for _, n in names)
            why = [w for w, n in names if n == low]
            return ('entry' if 'entry' in why else 'ended', low)
        if names:
            return (check, min(names))
        return (check,)
    return None
