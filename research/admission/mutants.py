"""Breaks the admission model rule by rule; the sim's promises or scenarios must catch each.

    PYTHONHASHSEED=0 python research/admission/mutants.py [worlds] [seed]

A first run, 30 worlds, caught 23 of 27. The four left alive were a drain that checks bounds on a copy that waits
again, the copies bound off by one, the same bytes kept twice, and the same bytes taking a new account and stamp:
the sim now offers some copies again by another account, checks that a copy not kept for a bound would pass that
bound (P18), and A711 lowers every bound before the drain. With those, 27 of 27 at 300 worlds.
"""
import sys
import model as M
import sim

Ledger, Kernel = M.Ledger, M.Kernel
orig = {name: getattr(cls, name) for cls in (Ledger, Kernel) for name in vars(cls) if callable(getattr(cls, name))}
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
        if 'signature' not in skip and b.under in s.grants and s.grants[b.under] != c.signer: return 'signature'
        return None
    return early


def missing_first(s, c):
    b = c.body
    if not b.bytes_ok: return ('never', 'bytes')
    if not b.ledger_ok: return ('never', 'ledger')
    missing = sorted(x for x in s.references(b) if not s.held(x))
    if missing: return ('missing', missing)
    return orig['try_'](s, c)


def signature_first(s, c):
    b = c.body
    if b.bytes_ok and b.ledger_ok and b.under in s.grants and s.grants[b.under] != c.signer:
        return ('never', 'signature')
    return orig['try_'](s, c)


def all_refs_listed(s, c):
    r = orig['try_'](s, c)
    if r[0] == 'missing': return ('missing', sorted(s.references(c.body)))
    return r


def unsorted_list(s, c):
    r = orig['try_'](s, c)
    if r[0] == 'missing': return ('missing', sorted(r[1], reverse=True))
    return r


def dup_before_signature(s, c):
    if c.body.id in s.events and s.early(c) in (None, 'signature'):
        return ('admitted', c.body.id)
    return orig['try_'](s, c)


def drain_with(ready_all=False, newest=False, once=False, rearrive=False):
    def drain(s):
        admitted, refused = [], []
        passes = 0
        while True:
            held = lambda w: (all if ready_all else any)(s.L.held(x) for x in w.list)
            ready = [w for w in s.waiting if held(w)]
            if not ready or (once and passes): return admitted, refused
            passes += 1
            for w in sorted(ready, key=lambda w: -w.arrival if newest else w.arrival)[:None if once else 1]:
                s.waiting.remove(w)
                was = w.copy.body.id in s.L.events
                r = s.L.try_(w.copy)
                if r[0] == 'admitted':
                    if not was: admitted.append(r[1])
                elif r[0] == 'missing':
                    w.list = r[1]
                    if rearrive: w.arrival = s.next; s.next += 1
                    s.waiting.append(w)
                else:
                    refused.append((w, r))
    return drain


def drain_checks_bounds(s):
    admitted, refused = [], []
    while True:
        ready = [w for w in s.waiting if any(s.L.held(x) for x in w.list)]
        if not ready: return admitted, refused
        w = min(ready, key=lambda w: w.arrival)
        s.waiting.remove(w)
        was = w.copy.body.id in s.L.events
        r = s.L.try_(w.copy)
        if r[0] == 'admitted':
            if not was: admitted.append(r[1])
        elif r[0] == 'missing':
            w.list = r[1]
            if s.full(w.copy, w.account) is None: s.waiting.append(w)
        else:
            refused.append((w, r))


def full_with(strict=False, per_account_copies=False, evict=False):
    def full(s, c, account):
        n = lambda f: sum(f(w) for w in s.waiting)
        same = (lambda w: w.copy.body.id == c.body.id and w.account == account) if per_account_copies else \
            (lambda w: w.copy.body.id == c.body.id)
        over = (lambda a, b: a >= b) if strict else (lambda a, b: a > b)
        if over(n(same) + 1, s.bounds['copies']): return 'copies'
        if n(lambda w: w.copy.size if w.account == account else 0) + c.size > s.bounds['account']: return 'account'
        if len(s.waiting) + 1 > s.bounds['events']: return 'events'
        if n(lambda w: w.copy.size) + c.size > s.bounds['bytes']: return 'bytes'
        return None

    def evicting(s, c, account):
        while s.waiting and orig['full'](s, c, account) in ('events', 'bytes'):
            s.waiting.pop(0)
        return orig['full'](s, c, account)
    return evicting if evict else full


def offer_with(keep_ledger=False, dup=False, keep_settled=False, keep_held=False):
    def offer(s, c, account, stamp=0):
        r = s.L.try_(c)
        w = s.same(c)
        if keep_held and r == ('held',):
            s.waiting.append(M.W(c, account, stamp, s.next, [])); s.next += 1
            return r
        if r[0] != 'missing':
            if w and not keep_settled: s.waiting.remove(w)
            return r
        if w and not dup:
            w.list = r[1]
            return ('waiting', r[1])
        if M.LEDGER in r[1] and not keep_ledger: return ('unkept', 'ledger', r[1])
        bound = s.full(c, account)
        if bound: return ('unkept', bound, r[1])
        s.waiting.append(M.W(c, account, stamp, s.next, r[1])); s.next += 1
        return ('waiting', r[1])
    return offer


def offer_restamps(s, c, account, stamp=0):
    w = s.same(c)
    r = orig['offer'](s, c, account, stamp)
    if w and w in s.waiting: w.account, w.stamp = account, stamp
    return r


def release_keeps(s, keep):
    return [w for w in s.waiting if not keep(w)]


def genesis_parent_late(fails, order, sealed=False):
    g = M.GENESIS
    M.GENESIS = tuple(x for x in g if x != 'parent')
    M.GENESIS = M.GENESIS[:M.GENESIS.index('nonce') + 1] + ('parent',) + M.GENESIS[M.GENESIS.index('nonce') + 1:]
    try: return orig_genesis(fails, order, sealed)
    finally: M.GENESIS = g


def genesis_unsealed(fails, order, sealed=False):
    return orig_genesis(fails, order, False)


def genesis_entry_last(fails, order, sealed=False):
    if 'entry' in fails:
        return max(fails['entry'], key=lambda n: order.index(n[1]))
    return orig_genesis(fails, order, sealed)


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
    ('drain tries only copies whose list is all held', Kernel, 'drain', drain_with(ready_all=True)),
    ('drain takes the newest first', Kernel, 'drain', drain_with(newest=True)),
    ('drain makes one pass', Kernel, 'drain', drain_with(once=True)),
    ('a copy that waits again gets a new arrival', Kernel, 'drain', drain_with(rearrive=True)),
    ('drain checks bounds on a copy that waits again', Kernel, 'drain', drain_checks_bounds),
    ('copies bound off by one', Kernel, 'full', full_with(strict=True)),
    ('copies of one id bounded per account', Kernel, 'full', full_with(per_account_copies=True)),
    ('the oldest put out to make room', Kernel, 'full', full_with(evict=True)),
    ('a copy waiting for the ledger id kept', Kernel, 'offer', offer_with(keep_ledger=True)),
    ('the same bytes kept twice', Kernel, 'offer', offer_with(dup=True)),
    ('bytes an offer settles left waiting', Kernel, 'offer', offer_with(keep_settled=True)),
    ('a charter block held for a version kept waiting', Kernel, 'offer', offer_with(keep_held=True)),
    ('the same bytes offered again take the new account and stamp', Kernel, 'offer', offer_restamps),
    ('release keeps what it gives back', Kernel, 'release', release_keeps),
    ('genesis: parent after the nonce', None, 'genesis_reason', genesis_parent_late),
    ('genesis: sealed runs adoption anyway', None, 'genesis_reason', genesis_unsealed),
    ('genesis: the last bad entry named', None, 'genesis_reason', genesis_entry_last),
]


if __name__ == '__main__':
    worlds = int(sys.argv[1]) if len(sys.argv) > 1 else 300
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    base, sc = sim.run(worlds, seed)
    assert not base.fails and all(sc.values()), 'the model fails its own promises'
    caught = 0
    for what, cls, name, f in MUTANTS:
        if cls is None: setattr(M, name, f)
        else: setattr(cls, name, f)
        try:
            check, sc = sim.run(worlds, seed)
            by = sorted(check.fails, key=lambda p: int(p[1:])) + sorted(s for s, ok in sc.items() if not ok)
        except Exception as e:
            by = ['crash: %s' % type(e).__name__]
        finally:
            if cls is None: M.genesis_reason = orig_genesis
            else: setattr(cls, name, orig[name])
        caught += bool(by)
        print('%-8s %-62s %s' % ('caught' if by else 'ALIVE', what, ' '.join(by)), flush=True)
    print('%d of %d caught' % (caught, len(MUTANTS)))
    sys.exit(0 if caught == len(MUTANTS) else 1)
