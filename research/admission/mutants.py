"""Breaks the admission model rule by rule; the sim's promises or scenarios must catch each.

    PYTHONHASHSEED=0 python research/admission/mutants.py [worlds] [seed]

Draft 1: a first run, 30 worlds, caught 23 of 27. The four left alive were a drain that checks bounds on a copy that
waits again, the copies bound off by one, the same bytes kept twice, and the same bytes taking a new account and
stamp: the sim then offered some copies again by another account, checked that a copy not kept for a bound would pass
that bound (P18), and A711 lowered every bound before the drain. With those, 27 of 27 at 300 worlds.

Draft 2 (round 1's findings) adds mutants of the wake rule (P311), the account's share (P310), the charge (P314),
move (P312), signed (P313), release's order, a verdict's `at` and the genesis entry's order.
Draft 3 (round 2) adds mutants of the move rules (P317), the account's part of the charge, precheck and arrange.
Draft 4 (round 3) adds arrange ignoring seats made in the batch (P320) and putting unreadable bytes last.
Draft 5 (round 4) adds `drain_due` saying due whenever something waits, or only when a list empties.
A first run, 150 worlds, caught 43 of 45: a move that checks bounds and one that takes the newest first, since the
sim moved only into an empty ledger with the same bounds; A719 now also moves into one with tighter bounds that
holds a copy, and catches both.
Draft 6 (kept checks, formats section 3) adds a check or record taken with its key, secret or signature unread, in
place of the early checks, dropped by a drain or a move, not taken by bytes that wait already, or replacing one. 64
of 64 caught at 150 worlds with seed 1; with seed 4242, 63, the precheck that runs the deep checks alive, since no
precheck there met bytes that fail a later check. Draft 7 (round 1 of kept checks) adds A771, which catches it on
every seed, and a ledger that gives a check of an event admitted on a record (B13), and a move that gives bytes
waiting already the moved copy's check.
Draft 8 (round 4 of kept checks) adds three of `arrange` that passed every kernel test and this model's: an item let go
at the first copy placed of what it names, ties by `seq` alone, and a verdict's `at` not named. A827 to A829 catch them.
"""
import sys
import model as M
import sim

Ledger, Kernel = M.Ledger, M.Kernel
orig = {(cls.__name__, name): getattr(cls, name) for cls in (Ledger, Kernel) for name in vars(cls)
        if callable(getattr(cls, name))}
orig_genesis = M.genesis_reason


def early_without(skip):
    def early(s, c):
        b = c.body
        if not b.bytes_ok: return 'bytes'
        if not b.ledger_ok: return 'ledger'
        if 'grant' not in skip and s.held(b.under) and b.under not in s.grants: return 'grant'
        if 'shape' not in skip and (b.prev is None) != (b.seq == 0): return 'chain'
        if 'prev' not in skip and b.prev is not None and s.held(b.prev):
            p = s.events.get(b.prev)
            if p is None or p.body.under != b.under or p.body.seq + 1 != b.seq: return 'chain'
        if 'unheld' in skip and b.under not in s.grants: return 'signature'
        if 'signature' not in skip and b.under in s.grants and not s.signed(c): return 'signature'
        return None
    return early


def try_orig(s, c): return orig[('Ledger', 'try_')](s, c)


def missing_first(s, c):
    b = c.body
    if not b.bytes_ok: return ('never', 'bytes')
    if not b.ledger_ok: return ('never', 'ledger')
    missing = sorted(x for x in s.references(b) if not s.held(x))
    if missing: return ('missing', missing)
    return try_orig(s, c)


def signature_first(s, c):
    b = c.body
    if b.bytes_ok and b.ledger_ok and b.under in s.grants and s.grants[b.under] != c.signer:
        return ('never', 'signature')
    return try_orig(s, c)


def all_refs_listed(s, c):
    r = try_orig(s, c)
    return ('missing', sorted(s.references(c.body))) if r[0] == 'missing' else r


def unsorted_list(s, c):
    r = try_orig(s, c)
    return ('missing', sorted(r[1], reverse=True)) if r[0] == 'missing' else r


def dup_before_signature(s, c):
    if c.body.id in s.events and s.early(c) in (None, 'signature'):
        return ('admitted', c.body.id)
    return try_orig(s, c)


def references_with(at_ledger=False, any_proposal=False):
    def references(s, b):
        out = {b.under} | set(b.refs) | ({b.prev} if b.prev is not None else set())
        if b.verdict is not None:
            p, at = b.verdict
            out.add(p)
            held = s.held(p) if any_proposal else s.charter_proposal(p)
            if held and (at != M.LEDGER or at_ledger): out.add(at)
        return out
    return references


def drain_with(ready_all=False, ready_any=False, newest=False, once=False, rearrive=False, triggers=None,
               no_shrink=False, bounds=False, stale_signed=False, drop_given=False):
    """The model's drain with one thing changed."""
    def drain(s):
        admitted, refused = [], []
        ready = set()
        passes = [0]
        def trig(w):
            b = w.copy.body
            t = {b.under} | ({b.prev} if b.prev is not None else set()) | ({b.verdict[0]} if b.verdict else set())
            return t if triggers is None else t - triggers(b)
        def settle():
            for w in s.waiting:
                gone = {x for x in w.list if s.L.held(x)}
                if gone:
                    rest = w.list - gone
                    if not no_shrink: w.list = rest
                    if ready_any or not rest or (not ready_all and gone & trig(w)):
                        ready.add(id(w))
        settle()
        steps = 0
        while True:
            pick = [w for w in s.waiting if id(w) in ready]
            if not pick or (once and passes[0]): return admitted, refused
            steps += 1
            if steps > 20000: raise RuntimeError('drain does not end')
            passes[0] += 1
            w = (max if newest else min)(pick, key=lambda w: w.arrival)
            ready.discard(id(w)); s.waiting.remove(w)
            s.tries += 1; w.tried = getattr(w, 'tried', 0) + 1
            was = w.copy.body.id in s.L.events
            r = s.L.try_given(w.copy, None if drop_given else getattr(w, 'verified', None))
            if r[0] == 'admitted':
                if not was: admitted.append(r[1])
            elif r[0] == 'missing':
                w.list = set(r[1])
                if not stale_signed: w.signed = w.copy.body.under in s.L.grants
                if rearrive: w.arrival = s.next; s.next += 1
                if not bounds or s.full(w.copy, w.account, w.charge) is None: s.waiting.append(w)
            else:
                refused.append((w, r))
            settle()
    return drain


def full_with(strict=False, per_account_copies=False, evict=False, absolute=False, no_count=False, no_clamp=False,
              size_only=False):
    def full(s, c, account, charge):
        if size_only: charge = c.size
        n = lambda f: sum(f(w) for w in s.waiting)
        share = s.bounds['share'] if no_clamp else max(s.bounds['share'], 2)
        count, most = s.bounds['events'] / max(share, 1), s.bounds['bytes'] / max(share, 1)
        if absolute: count, most = s.bounds['events'], s.bounds['bytes']
        same = (lambda w: w.copy.body.id == c.body.id and w.account == account) if per_account_copies else \
            (lambda w: w.copy.body.id == c.body.id)
        over = (lambda a, b: a >= b) if strict else (lambda a, b: a > b)
        if over(n(same) + 1, s.bounds['copies']): return 'copies'
        mine = n(lambda w: w.account == account)
        if (not no_count and mine + 1 > count) or n(lambda w: w.charge if w.account == account else 0) + charge > most:
            return 'account'
        if len(s.waiting) + 1 > s.bounds['events']: return 'events'
        if n(lambda w: w.charge) + charge > s.bounds['bytes']: return 'bytes'
        return None

    def evicting(s, c, account, charge):
        while s.waiting and orig[('Kernel', 'full')](s, c, account, charge) in ('events', 'bytes'):
            s.waiting.pop(0)
        return orig[('Kernel', 'full')](s, c, account, charge)
    return evicting if evict else full


def offer_with(keep_ledger=False, dup=False, keep_settled=False, keep_held=False, restamp=False, no_refs_charge=False):
    def offer(s, c, account, stamp=0):
        r = s.L.try_(c)
        w = s.same(c)
        if keep_held and r == ('held',):
            s.waiting.append(M.W(c, account, stamp, s.next, [], True, c.size)); s.next += 1
            return r
        if r[0] != 'missing':
            if w and not keep_settled: s.waiting.remove(w)
            return r
        signed = c.body.under in s.L.grants
        if w and not dup:
            w.list = set(r[1]); w.signed = signed
            if restamp: w.account, w.stamp = account, stamp
            return ('waiting', r[1])
        if M.LEDGER in r[1] and not keep_ledger: return ('unkept', 'ledger', r[1])
        charge = c.size + M.COPY_CHARGE + (0 if no_refs_charge else M.REFERENCE_CHARGE * len(r[1]))
        bound = s.full(c, account, charge)
        if bound: return ('unkept', bound, r[1])
        s.waiting.append(M.W(c, account, stamp, s.next, r[1], signed, charge)); s.next += 1
        return ('waiting', r[1])
    return offer


def release_with(keeps=False, by_list=False):
    def release(s, keep):
        out = [w for w in s.waiting if not keep(w)]
        if not by_list: out.sort(key=lambda w: w.arrival)
        if not keeps: s.waiting = [w for w in s.waiting if keep(w)]
        return out
    return release


def move_with(renumber=False, bounds=False, reverse=False, dups=False, any_ledger=False, their_next=False,
              reset_source=False):
    def move(s, other):
        if not any_ledger and not all(x in s.L.events for x in other.L.events): return False
        moved = sorted(other.waiting, key=lambda w: w.arrival, reverse=reverse)
        other.waiting = []
        if reset_source: other.next = 0
        if not dups:
            here = {w.copy.wire for w in s.waiting}
            moved = [w for w in moved if w.copy.wire not in here]
        if renumber or s.waiting:
            for w in moved:
                if bounds and s.full(w.copy, w.account, w.charge): continue
                w.arrival = s.next; s.next += 1; s.waiting.append(w)
        else:
            s.next = other.next if their_next else max(s.next, other.next)
            for w in moved:
                if bounds and s.full(w.copy, w.account, w.charge): continue
                s.waiting.append(w)
        return True
    return move


def offer_no_account_charge(s, c, account, stamp=0):
    r = s.L.try_(c)
    w = s.same(c)
    if r[0] != 'missing':
        if w: s.waiting.remove(w)
        return r
    signed = c.body.under in s.L.grants
    if w:
        w.list = set(r[1]); w.signed = signed
        return ('waiting', r[1])
    if M.LEDGER in r[1]: return ('unkept', 'ledger', r[1])
    charge = c.size + M.COPY_CHARGE + M.REFERENCE_CHARGE * len(r[1])
    bound = s.full(c, account, charge)
    if bound: return ('unkept', bound, r[1])
    s.waiting.append(M.W(c, account, stamp, s.next, r[1], signed, charge)); s.next += 1
    return ('waiting', r[1])


def precheck_deep(s, c):
    """A precheck that runs the deep checks too: what fails them answers not an event."""
    r = copy_ledger(s).try_(c)
    if r[0] == 'admitted' or r[0] == 'held': return ('complete', c.body.id)
    return r


def copy_ledger(s):
    import copy
    return copy.deepcopy(s.L)


def arrange_with(makes=True, unreadable_first=True):
    """The model's arrange with seats made in the batch ignored, or unreadable bytes last."""
    def arrange(copies):
        saved = [c.body.makes for c in copies]
        if not makes:
            for c in copies: c.body.makes = {}
        try:
            out = orig_arrange(copies)
        finally:
            for c, m in zip(copies, saved): c.body.makes = m
        if not unreadable_first:
            bad = [i for i in out if not copies[i].body.bytes_ok]
            out = [i for i in out if copies[i].body.bytes_ok] + bad
        return out
    return arrange


orig_arrange = M.arrange


def arrange_variant(first_copy=False, seq_first=False, no_at=False):
    """The model's arrange with an item let go at the first copy placed of what it names, ties by `seq` alone (as
    they came otherwise), or a verdict's `at` not named: each a kernel mutant round 4 found alive."""
    def arrange(copies):
        reads = lambda c: c.body.bytes_ok
        stands = lambda c: {c.body.id} | set(c.body.makes)
        left = {}
        for c in copies:
            if reads(c):
                for x in stands(c): left[x] = left.get(x, 0) + 1
        verdict = lambda c: set(c.body.verdict[:1] if no_at else c.body.verdict) if c.body.verdict else set()
        names = lambda c: ({c.body.under} | set(c.body.refs) | ({c.body.prev} if c.body.prev is not None else set())
                           | verdict(c))
        waits, users = [0] * len(copies), {}
        for i, c in enumerate(copies):
            if not reads(c): continue
            for r in names(c) - stands(c):
                if r in left:
                    waits[i] += 1; users.setdefault(r, []).append(i)
        def key(i):
            if not reads(copies[i]): return (0, i)
            return (1, '', copies[i].body.seq, i) if seq_first else (1, str(copies[i].body.under), copies[i].body.seq, i)
        ready = sorted((i for i in range(len(copies)) if waits[i] == 0), key=key)
        out = []
        while ready:
            i = ready.pop(0); out.append(i)
            if not reads(copies[i]): continue
            for x in stands(copies[i]):
                left[x] -= 1
                if left[x] and not first_copy: continue
                for u in users.pop(x, []):
                    waits[u] -= 1
                    if waits[u] == 0: ready.append(u); ready.sort(key=key)
        placed = set(out)
        return out + sorted((i for i in range(len(copies)) if i not in placed), key=key)
    return arrange


def arrange_by_chain(copies):
    return sorted(range(len(copies)), key=lambda i: (str(copies[i].body.under), copies[i].body.seq, i))


def genesis_parent_late(fails, sealed=False):
    g = M.GENESIS
    rest = tuple(x for x in g if x != 'parent')
    M.GENESIS = rest[:rest.index('nonce') + 1] + ('parent',) + rest[rest.index('nonce') + 1:]
    try: return orig_genesis(fails, sealed)
    finally: M.GENESIS = g


def genesis_unsealed(fails, sealed=False): return orig_genesis(fails, False)


def genesis_entry_last(fails, sealed=False):
    if 'entry' in fails:
        n = max(n for _, n in fails['entry'])
        return ('entry', n)
    return orig_genesis(fails, sealed)


def genesis_map_order(fails, sealed=False):
    """The first entry in the encoded map's order: shorter names first."""
    if 'entry' in fails:
        w, n = min(fails['entry'], key=lambda e: (len(e[1]), e[1]))
        return (w, n)
    return orig_genesis(fails, sealed)


def genesis_ended_first(fails, sealed=False):
    if 'entry' in fails:
        low = min(n for _, n in fails['entry'])
        why = [w for w, n in fails['entry'] if n == low]
        return ('ended' if 'ended' in why else 'entry', low)
    return orig_genesis(fails, sealed)


def holds_with(any_key=False, any_secret=False, any_signer=False):
    """Kept checks (formats section 3): a check or record taken with one thing it is of left unread."""
    def holds(v, key, id, signer):
        if v is None: return False
        if v[0] == 'checked':
            k, i, g = v[1:]
            return (any_key or k == key) and i == id and (any_signer or g == signer)
        if v[0] == 'recorded' and v[2] is not None:
            _, sec, k, i, g = v[2]
            return ((any_secret or sec == v[1]) and (any_key or k == key) and i == id and (any_signer or g == signer))
        return False
    return holds


def early_given_first(s, c):
    """A check that holds taken in place of the grant and chain checks too."""
    b = c.body
    if b.bytes_ok and b.ledger_ok and b.under in s.grants and M.holds(s.given, s.grants[b.under], b.id, c.signer):
        return None
    return orig[('Ledger', 'early')](s, c)


def offer_verified_with(first_only=False, replace=False):
    def offer_verified(s, c, account, stamp, v):
        was = s.same(c) is not None
        s.L.given = v
        try: r = s.offer(c, account, stamp)
        finally: s.L.given = None
        w = s.same(c)
        if w is not None and (replace or (getattr(w, 'verified', None) is None and not (first_only and was))):
            w.verified = v
        return r
    return offer_verified


def check_of_events_only(c, key):
    """A check made only of bytes whose body is an event, as draft 16's model had it (round 2's D1)."""
    return ('checked', key, c.body.id, c.signer) if c.body.bytes_ok and c.signer == key else None


def verified_any(s, x):
    """A ledger that gives a check of every event it admitted, on a record or not."""
    c = s.events.get(x)
    return ('checked', s.grants[c.body.under], x, c.signer) if c is not None else None


def move_giving_checks(s, other):
    """A move whose copies not moved, since the same bytes wait here, give theirs their check where they have none."""
    here = {w.copy.wire: w for w in s.waiting}
    for w in other.waiting:
        h = here.get(w.copy.wire)
        if h is not None and getattr(h, 'verified', None) is None: h.verified = getattr(w, 'verified', None)
    return orig[('Kernel', 'move')](s, other)


def move_dropping_checks(s, other):
    moved = list(other.waiting)
    ok = orig[('Kernel', 'move')](s, other)
    if ok:
        for w in moved: w.verified = None
    return ok


def due_when_anything_waits(s):
    return bool(s.waiting)


def due_when_a_list_empties(s):
    return any(w.list and all(s.L.held(x) for x in w.list) for w in s.waiting)


MUTANTS = [
    ('missing answered before grant, chain and signature (draft 11)', Ledger, 'try_', missing_first),
    ('the signature before grant and chain', Ledger, 'try_', signature_first),
    ('no grant check before missing', Ledger, 'early', early_without({'grant'})),
    ('no chain shape before missing', Ledger, 'early', early_without({'shape'})),
    ('no chain check against a held prev', Ledger, 'early', early_without({'prev'})),
    ('no signature check before missing', Ledger, 'early', early_without({'signature'})),
    ('a grant not held taken for a bad signature', Ledger, 'early', early_without({'unheld'})),
    ('missing lists every reference', Ledger, 'try_', all_refs_listed),
    ('missing not rising', Ledger, 'try_', unsorted_list),
    ('a held id admitted before its signature is checked', Ledger, 'try_', dup_before_signature),
    ('a verdict waits on an `at` that is the ledger id', Ledger, 'references', references_with(at_ledger=True)),
    ('a verdict waits on its `at` once any proposal is held', Ledger, 'references', references_with(any_proposal=True)),
    ('drain tries only copies whose list is all held', Kernel, 'drain', drain_with(ready_all=True)),
    ('drain wakes every copy anything in its list is held for (draft 1)', Kernel, 'drain', drain_with(ready_any=True)),
    ('no trigger: under', Kernel, 'drain', drain_with(triggers=lambda b: {b.under})),
    ('no trigger: prev', Kernel, 'drain', drain_with(triggers=lambda b: {b.prev})),
    ('no trigger: a verdict\'s proposal', Kernel, 'drain', drain_with(triggers=lambda b: {b.verdict[0]} if b.verdict else set())),
    ('held references stay in lists', Kernel, 'drain', drain_with(no_shrink=True)),
    ('drain takes the newest first', Kernel, 'drain', drain_with(newest=True)),
    ('drain makes one pass', Kernel, 'drain', drain_with(once=True)),
    ('a copy that waits again gets a new arrival', Kernel, 'drain', drain_with(rearrive=True)),
    ('drain checks bounds on a copy that waits again', Kernel, 'drain', drain_with(bounds=True)),
    ('a copy tried again keeps its old signed', Kernel, 'drain', drain_with(stale_signed=True)),
    ('copies bound off by one', Kernel, 'full', full_with(strict=True)),
    ('copies of one id bounded per account', Kernel, 'full', full_with(per_account_copies=True)),
    ('the oldest put out to make room', Kernel, 'full', full_with(evict=True)),
    ('an account bounded by the totals, not its share', Kernel, 'full', full_with(absolute=True)),
    ('an account\'s copies not counted', Kernel, 'full', full_with(no_count=True)),
    ('a share below 2 not taken as 2', Kernel, 'full', full_with(no_clamp=True)),
    ('a copy\'s charge its bytes alone', Kernel, 'offer', offer_with(no_refs_charge=True)),
    ('a copy waiting for the ledger id kept', Kernel, 'offer', offer_with(keep_ledger=True)),
    ('the same bytes kept twice', Kernel, 'offer', offer_with(dup=True)),
    ('bytes an offer settles left waiting', Kernel, 'offer', offer_with(keep_settled=True)),
    ('a charter block held for a version kept waiting', Kernel, 'offer', offer_with(keep_held=True)),
    ('the same bytes offered again take the new account and stamp', Kernel, 'offer', offer_with(restamp=True)),
    ('release keeps what it gives back', Kernel, 'release', release_with(keeps=True)),
    ('release in list order, not arrival', Kernel, 'release', release_with(by_list=True)),
    ('move numbers the copies anew', Kernel, 'move', move_with(renumber=True)),
    ('move checks bounds', Kernel, 'move', move_with(bounds=True)),
    ('move takes the newest first', Kernel, 'move', move_with(reverse=True)),
    ('move keeps the same bytes twice', Kernel, 'move', move_with(dups=True)),
    ('move into a ledger that holds less', Kernel, 'move', move_with(any_ledger=True)),
    ('move takes the next arrival of the other ledger', Kernel, 'move', move_with(their_next=True)),
    ('move starts the arrivals of the other ledger again', Kernel, 'move', move_with(reset_source=True)),
    ('a charge that leaves out the account', Kernel, 'offer', offer_no_account_charge),
    ('a precheck that runs the deep checks', Kernel, 'precheck', precheck_deep),
    ('a batch arranged by chain alone', None, 'arrange', arrange_by_chain),
    ('arrange ignores the seats a block in the batch makes', None, 'arrange', arrange_with(makes=False)),
    ('arrange puts bytes that don\x27t read last', None, 'arrange', arrange_with(unreadable_first=False)),
    ('arrange lets an item go at the first copy of what it names', None, 'arrange', arrange_variant(first_copy=True)),
    ('arrange ties by seq alone', None, 'arrange', arrange_variant(seq_first=True)),
    ("arrange names no verdict's at", None, 'arrange', arrange_variant(no_at=True)),
    ('a drain due whenever something waits', Kernel, 'drain_due', due_when_anything_waits),
    ('a drain due only when a list empties', Kernel, 'drain_due', due_when_a_list_empties),
    ('kept: a check taken under any key', None, 'holds', holds_with(any_key=True)),
    ('kept: a record taken under any secret', None, 'holds', holds_with(any_secret=True)),
    ('kept: a check or record taken for any signature of its id', None, 'holds', holds_with(any_signer=True)),
    ('kept: a check taken in place of the grant and chain checks', Ledger, 'early', early_given_first),
    ("kept: a drain drops a waiting copy's check", Kernel, 'drain', drain_with(drop_given=True)),
    ('kept: bytes that wait already take no check offered with them', Kernel, 'offer_verified',
     offer_verified_with(first_only=True)),
    ("kept: a later check replaces a waiting copy's", Kernel, 'offer_verified', offer_verified_with(replace=True)),
    ("kept: a move drops what waits' checks", Kernel, 'move', move_dropping_checks),
    ('kept: a ledger gives a check of an event admitted on a record', Ledger, 'verified', verified_any),
    ("kept: a move gives bytes that wait already the moved copy's check", Kernel, 'move', move_giving_checks),
    ('kept: no check of bytes whose body is no event', None, 'check', check_of_events_only),
    ('genesis: parent after the nonce', None, 'genesis_reason', genesis_parent_late),
    ('genesis: sealed runs adoption anyway', None, 'genesis_reason', genesis_unsealed),
    ('genesis: the last bad entry named', None, 'genesis_reason', genesis_entry_last),
    ('genesis: the first entry in the map\'s order', None, 'genesis_reason', genesis_map_order),
    ('genesis: 8 before 7 within one entry', None, 'genesis_reason', genesis_ended_first),
]


if __name__ == '__main__':
    worlds = int(sys.argv[1]) if len(sys.argv) > 1 else 300
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    base, sc = sim.run(worlds, seed)
    assert not base.fails and all(sc.values()), 'the model fails its own promises'
    caught = 0
    for what, cls, name, f in MUTANTS:
        keep = getattr(M, name, None) if cls is None else None
        if cls is None: setattr(M, name, f)
        else: setattr(cls, name, f)
        try:
            check, sc = sim.run(worlds, seed)
            by = sorted(check.fails, key=lambda p: int(p[1:])) + sorted(s for s, ok in sc.items() if not ok)
        except Exception as e:
            by = ['crash: %s' % type(e).__name__]
        finally:
            if cls is None: setattr(M, name, keep)
            else: setattr(cls, name, orig[(cls.__name__, name)])
        caught += bool(by)
        print('%-8s %-66s %s' % ('caught' if by else 'ALIVE', what, ' '.join(by)), flush=True)
    print('%d of %d caught' % (caught, len(MUTANTS)))
    sys.exit(0 if caught == len(MUTANTS) else 1)
