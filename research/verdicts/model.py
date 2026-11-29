"""The rules of docs/verdicts.md, draft 24: verdicts, certificates and the `certified` term. Built on
research/judging/model.py, loaded as it is into a private copy (which loads the blocks model the same way), so nothing
there changes. Five of its plain functions learn the new term and kind in that copy only.

A verdict is an event of kind 'verdict' with body dict(p=proposal, at=the block it judges the change onto (for the
charter, the last charter block that changed an entry, or G; otherwise a block id of the proposal's commons), rule=digest of the rule entry or None, kernel=version,
result='open' or 'closed'), and nothing else: it signs the outcome, never marks or bare results, which anyone who
may give evidence could flip without changing it. Its cut is its own reach. A rule
may hold ('certified',scope,t,apart,rule), which docs/verdicts.md writes certified(by, at-least, rule, apart). The kernel version in force is the charter's 'kernel' entry, ('kernel',n),
and the first of the ledger's versions (kernels=, genesis's list) when there is none; an entry outside the list doesn't
read. A model built with impl=a set of versions is a kernel that implements only those: it holds, by refusing, a charter
block it can't judge, gives a report it can't judge the status 'held', and leaves such a verdict's truth unknown."""
import os, types
_p=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','judging','model.py')
J=types.ModuleType('judging'); J.__file__=_p; exec(compile(open(_p).read(),_p,'exec'),J.__dict__)
B=J.B
G,Ev,bits,digest,root_of,apply,inr,ob,oid,D,ALL=J.G,J.Ev,J.bits,J.digest,J.root_of,J.apply,J.inr,J.ob,J.oid,J.D,J.ALL
UNK,UNKLINE,AND,OR,NOT=J.UNK,J.UNKLINE,J.AND,J.OR,J.NOT
KERNEL=1
# ---- the judging model's plain functions, taught the new term, in this copy only
_rule_ok,_counted,_nones,_shape,_need=J.rule_ok,J.counted,J.nones,J.shape,J.need
def scope_ok(sc): return sc=='subjects' or isinstance(sc,tuple) and len(sc)==2 and J.rng_ok(*sc)
def rule_ok(r,d=0):
    if isinstance(r,tuple) and r and r[0]=='certified':
        a=r[1:]
        return d<=7 and len(a)==4 and scope_ok(a[0]) and isinstance(a[1],int) and a[1]>=1 and isinstance(a[2],tuple) and set(a[2])<=J.FLAGS and rule_ok(a[3],d+1)
    return _rule_ok(r,d)
def counted(r): return counted(r[4]) if r[0]=='certified' else _counted(r)      # verdicts sponsor nobody
def nones(r,nm): return nones(r[4],nm) if r[0]=='certified' else _nones(r,nm)
def need(e): return 'verdict' if e.kind=='verdict' else _need(e)
def kernel_ok(v): return isinstance(v,tuple) and len(v)==2 and v[0]=='kernel' and isinstance(v[1],int) and v[1]>=1
def shape(new,old):
    # a kernel entry is checked against the ledger's list where a charter block is judged (Model.charter_block)
    return _shape(new,old)
J.rule_ok,J.counted,J.nones,J.need,J.shape,B.adoptable=rule_ok,counted,nones,need,shape,shape
J.EXACT=J.EXACT+('kernel',)                                                           # never a free name
def strip(r):
    """The judged rule: every certified term replaced by its rule."""
    if r[0] in('all','any'): return (r[0],)+tuple(strip(x) for x in r[1:])
    if r[0]=='changes': return r[:3]+(strip(r[3]),)
    return strip(r[4]) if r[0]=='certified' else r
def cterms(r):
    """Every certified term of a rule, nested ones and those inside a changes included, in order."""
    if r[0] in('all','any'): return [t for x in r[1:] for t in cterms(x)]
    if r[0]=='changes': return cterms(r[3])
    return [r]+cterms(r[4]) if r[0]=='certified' else []
def has_cert(r):
    if r[0] in('all','any'): return any(has_cert(x) for x in r[1:])
    if r[0]=='changes': return has_cert(r[3])
    return r[0]=='certified'
def kver(ch,first=KERNEL):
    v=ch.state.get('kernel'); return v[1] if v else first
VERDICT=('p','at','rule','kernel','result')
def rdig(ch,X):
    v=ch.state.get('rule/'+X); return None if v is None else digest('rule',v)
def last_change(c):
    """The charter block that made the charter's content: the last on the line that changed an entry. Checkpoints don't."""
    while c.up is not None and not c.change: c=c.up
    return c.at
class Model(J.Model):
    def __init__(s,genesis,evs,impl=None,kernels=(1,2,3)):
        s.forced={}; s.truth={}; s.tbr={}; s.ownruled={}; s.ownbare={}; s.ownhalf={}; s.ownctx={}; s.ord=None; s.bo=None; s.impl=impl; s.kernels=tuple(kernels); s.unknown=set(); s.bunknown=set(); s.hunknown=set(); s._runknown=None
        ks=s.kernels; listed=bool(ks) and all(isinstance(v,int) and v>=1 for v in ks) and all(a<b for a,b in zip(ks,ks[1:]))   # rising, none twice
        s.badk=not listed or 'kernel' in genesis and not(kernel_ok(genesis['kernel']) and genesis['kernel'][1] in ks)
        super().__init__(genesis,evs); s.fit=s.fit and not s.badk
    def kv(s,ch): return kver(ch,s.kernels[0])
    # ---- bare mode: the reports a kernel holds bare are its own set, by the version in force bare
    def _save(s): return super()._save()+(s.unknown,s._runknown)
    def _restore(s,st): super()._restore(st); s.unknown,s._runknown=st[-2:]
    def _enter(s,st): s._runknown=s.unknown; s.unknown=s.hunknown if s.HALF else s.bunknown
    def _leave(s,st): s.unknown=s._runknown
    def can_judge(s,ch): return s.impl is None or s.kv(ch) in s.impl
    def rule_of(s,r,x): return strip(r) if len(x)>1 and x[1] else r
    def judge_at(s,L,x,kind='full'): return s.jd(L[0],L[1],L[2],L[3],False,(L[4],x[1] if len(x)>1 else False),kind)
    def ctx_of(s,p,ev): return super().ctx_of(p,ev)+(s.vo(s.seat_of(ev)),)
    def block_open(s,n,r,up):
        keep=s.ord; s.ord=s.vo(s.seat_of(n))
        try: return s.open(s.E[n].body['proposal'],r,up)
        finally: s.ord=keep
    def fresh(s): return bool(s.forced)                                           # a pin's re-judgment keeps its closures in its own memory
    def chain(s,R,X,ch=None):
        f=s.forced.get((R,X)) if s.forced else None
        return f if f is not None else super().chain(R,X,ch)
    def admit(s,e):
        if s.badk: s.E.append(None); s.reach.append(0); return None                  # genesis names a version the ledger doesn't list
        return super().admit(e)
    # ---- what is an event
    def refs(s,e):
        out=super().refs(e)
        if e.kind=='verdict':
            p=e.body['p']; out.add(p)
            if isinstance(p,int) and 0<=p<len(s.E) and s.E[p] is not None and s.E[p].kind=='proposal' and s.E[p].body['commons']=='charter' and isinstance(e.body['at'],int): out.add(e.body['at'])   # a charter at is a reference
        return out
    def reads(s,n):
        e=s.E[n]
        if e.kind!='verdict': return super().reads(n)
        b=e.body
        if set(b)!=set(VERDICT) or s.E[b['p']].kind!='proposal': return False
        ok_at=b['at']==G or isinstance(b['at'],int) if s.E[b['p']].body['commons']=='charter' else b['at']==G or isinstance(b['at'],(str,int))   # a charter at must be an event
        return ok_at and b['result'] in('open','closed') and isinstance(b['kernel'],int) and not isinstance(b['kernel'],bool) and b['kernel']>=0 \
            and (b['rule'] is None or isinstance(b['rule'],str))
    # ---- the orderer of the block being judged is apart from its verdicts
    def charter_block(s,n):
        for name,_,to in s.E[n].body['change']:
            if name=='kernel' and to is not None and not(kernel_ok(to) and to[1] in s.kernels): return None      # a version the ledger doesn't list
        keep=s.ord; s.ord=s.vo(s.seat_of(n))
        try: c=super().charter_block(n)
        finally: s.ord=keep
        if c is not None: c.change=bool(s.E[n].body['change'])
        return c
    def bare_block(s,n,up,c):
        for name,_,to in s.E[n].body['change']:
            if name=='kernel' and to is not None and not(kernel_ok(to) and to[1] in s.kernels): return None
        return super().bare_block(n,up,c)
    def world_block(s,n):
        keep=s.ord; s.ord=s.vo(s.seat_of(n)); r=s.reach[n]&~(1<<n)
        try: v=super().world_block(n)
        finally: s.ord=keep
        if v and v[2] and not s.cross(n) and s.impl is not None and s.kv(s.line(r)) not in s.impl: s.unknown.add(n)   # held: its status can't be judged here; one naming another commons' proposal needs no judgment
        return v
    def rjudge(s,p,r,ch,h,j,kind='full'): return s.jd(p,r,ch,h,False,(s.vo(s.seat_of(j)),False),kind)
    def status(s,R,X,b,ch=None):
        ch=ch or s.line(R); h=len(s.back(b))-1; evs=s.reports(b,h,R,X,ch)
        lo=s.left_out(evs,X,h,ch)
        if s.unknown and any(j in s.unknown for j in evs):                         # unmatched first, from what can be judged
            if lo is True or any(not s.valid[j][2] or s.valid[j][1] is False for j in evs if j not in s.unknown): return 'unmatched'
            return UNK if lo is UNK or any(s.valid[j][1] is UNK for j in evs if j not in s.unknown) else 'held'
        st=super().status(R,X,b,ch)
        if st!='matched': return st
        return 'held' if lo=='held' else 'unmatched' if lo is True else UNK if lo is UNK else st
    def landed_at(s,p,R,ch):
        """Judging's, and for a kernel lacking a version: a block held on the walk, whose first reports name the proposal,
        may be where it landed, so 'held': the kernel judges none, as a proof holds (proofs A169)."""
        X=s.E[p].body['commons']
        if s.impl is None or X=='charter' or X not in ch.pins: return super().landed_at(p,R,ch)
        for h,bid in enumerate(s.chain(R,X,ch)[0][1:],1):
            st=s.status(R,X,bid,ch)
            if st in('matched','held') or st is UNK:
                js=[j for j in s.reports(bid,h,R,X,ch) if s.E[j].body['proposal']==p]
                if js: return s.lowest(js) if st=='matched' else st
        return None
    def first_pin(s,X,b,ch):
        """The first charter block on the line whose pinned chain of X passes through block b: it pins b or one above it."""
        return next((c for c in s.path(ch)[1:] if X in c.pins and b in s.back(c.pins[X])),None)
    def settled(s,Rs,X,h,pin,ch_):
        """The chains a re-judgment over Rs takes from the pin: below the report on its own commons where Rs's chain
        doesn't hold the block before, and on every other commons where Rs's chain doesn't extend what the pin pinned, the
        pin's chain up to the highest block Rs holds a report of. None if the report's own commons can't be settled."""
        out={}
        for Y in pin.pins:
            if Y not in ch_.pins: continue
            c,_=s.chain(Rs,Y,ch_); st=s.back(pin.pins[Y])
            if Y==X: continue
            if c[:len(st)]==st: continue                                                  # Rs's own chain goes past the pin
            held=[i for i,x in enumerate(st) if x==G or any(e in s.valid and s.valid[e][0]==x for e in bits(Rs))]
            out[(Rs,Y)]=(st[:held[-1]+1],False)
        return out
    def pin_judgments(s,evs,X,h,ch,kind='full'):
        """At its first pin, each first report judged again: those that left out a charter block that changed an entry,
        under a rule with a certified term at the report or at any block it left out. Left out, for each report alone: a
        charter block on the line after the one in force in its reach that doesn't reach it. Each is judged as if its maker
        had also cited the last left-out block that changed an entry: over its own reach and that block's, as of the block
        before, its maker apart, with chains as the pin settles them where that set's own don't hold them. Gives (report,
        judgment), or 'held' where the judgment is under a version this kernel lacks."""
        if not evs: return []
        pin=s.first_pin(X,s.valid[evs[0]][0],ch)
        if pin is None: return []
        path=s.path(ch); out=[]
        for j in evs:
            p=s.E[j].body['proposal']
            if p is None or s.E[p].kind!='proposal' or s.cross(j): continue                 # another commons': judged nowhere
            cj=s.line(s.reach[j]&~(1<<j)); left=[c for c in path[path.index(cj)+1:path.index(pin)] if not (c.reach>>j)&1]
            changed=[c for c in left if s.cchange(c)]                                         # bare, on the bare line
            if not changed or not any(c.state.get('rule/'+X) is not None and has_cert(c.state['rule/'+X][1]) for c in [cj]+left): continue
            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)
            if s.impl is not None and s.kv(ch_) not in s.impl: out.append((j,'held')); continue
            prev=s.E[j].body['prev']; forced=s.settled(Rs,X,h,pin,ch_)
            c_=s.chain(Rs,X,ch_)[0] if X in ch_.pins else []
            if not (X in ch_.pins and len(c_)>=h and c_[h-1]==prev):
                forced[(Rs,X)]=(s.back(pin.pins[X])[:h],False)                             # below the report, the chain the pin settles
            J_=lambda: s.judge(p,Rs,ch_,h,s.vo(s.seat_of(j))) if kind=='full' else s.jd(p,Rs,ch_,h,False,(s.vo(s.seat_of(j)),False),kind)
            if not forced: out.append((j,J_())); continue
            out.append((j,s.forced_call(forced,J_)))
        return out
    def forced_call(s,forced,J_):
        """A re-judgment over chains the pin settles, in its own memory, nested in another and restored after; its closure is
        found the same way, when it is asked for."""
        def call(f):
            keep=(s.memo,s.forced,s.bmemo,s.hmemo,s._ruled)
            s.memo,s.forced,s.bmemo,s.hmemo={},forced,{},{}
            if s.BARE: s._ruled={}
            try: return f()
            finally: s.memo,s.forced,s.bmemo,s.hmemo,s._ruled=keep
        J=call(J_); got=[]
        def clf():
            if not got: got.append(call(lambda: s.closure(J_())))
            return got[0]
        return dict(J,clf=clf)
    def block_marks(s,R,X,b,ch=None,kind='full',every=False):
        """A block's marks: over its first reports, the union of each one's own judgment's marks and, where the pin judged it
        again, that judgment's marks, matched or not. every: their closures instead, every mark they give whatever reads
        them (judging's closure, P152)."""
        ch=ch or s.line(R); h=len(s.back(b))-1; evs=s.reports(b,h,R,X,ch); out=set()
        marks=lambda J: s.closure(J) if every else set(J['mark'])
        for j in evs:
            p=s.E[j].body['proposal']
            if p is None or s.E[p].kind!='proposal' or s.cross(j): continue
            r=s.reach[j]&~(1<<j); out|=marks(s.rjudge(p,r,s.line(r),h,j,kind))
        for _,J in s.pin_judgments(evs,X,h,ch,kind):
            if J not in (None,'held'): out|=marks(J)
        return out
    def full_marks(s,R,X,b,ch,kind='full'): return s.block_marks(R,X,b,ch,kind,True)
    def left_out(s,evs,X,h,ch,bare=False):
        """True if some report judged again at the pin is closed there, or bare closed bare (or the block before isn't on
        its chain); else 'held' if some re-judgment is under a version this kernel lacks. Unmatched comes first."""
        js=s.pin_judgments(evs,X,h,ch); k='bare' if bare else 'open'
        c=OR(True if J is None else False if J=='held' else NOT(J[k]) for _,J in js)     # bare, a re-judgment may be UNK
        if c is not False: return c
        return 'held' if any(J=='held' for _,J in js) else False
    def open(s,p,R,ch=None,below=None): return s.judge(p,R,ch,below,s.ord)['open']
    def could_report(s,u,R,ch,X):
        """Whether the next event on a grant's chain, reaching R, would be a valid report on X: it holds order, within
        its limits, no share on its path has an at-block ending, no cut in R is on any grant of its path, its shares are
        full, its chain hasn't branched, and X is pinned and not halted."""
        g=s.grants[u]; path=g['path']; mine=[j for j in bits(R) if s.E[j].under==u]
        nxt=max((s.E[j].seq for j in mine),default=-1)+1
        if 'order' not in g['acts'] or not g['sound'] or g['max'] is not None and nxt>=g['max'] or s.phantom(path[0]): return False   # bare, a seat only a ruling set has no grant
        if path[0][1]!=G and not (R>>path[0][1])&1 or any(not (R>>q)&1 for q in path[1:]): return False   # its seat's block and its shares are in R
        if any(s.grants[q]['at'] is not None for q in path[1:]) or any(s.cuts(q,R,ch) for q in path): return False
        if not all(s.full(q,R,ch) for q in path[1:]) or s.branch(u,R,ch) is not None: return False
        return X in ch.pins and not s.chain(R,X,ch)[1]
    def permits(s,p,R,actor):
        """Whether a certificate permits an act: the actor's next event, a report of it from R onto the head, would be a
        valid report, and matched. Bare, the same on the bare line, onto the bare head."""
        ch=s.line(R); X=s.E[p].body['commons']
        if X=='charter' or not s.could_report(actor,R,ch,X): return False
        return s.judge(p,R,ch,len(s.chain(R,X,ch)[0]),s.vo(s.grants[actor]['path'][0]))['open']
    def bare_permits(s,p,R,actor):
        """Whether it is permitted bare: on the bare line, onto the bare head; UNK where that can't be said."""
        t=s.twin(s.line(R)); return UNK if t is UNKLINE else s.bare_call(s.permits,p,R,actor)
    # ---- decisions: judging's, with the orderer, and the judged decision (stripped) for verdicts
    def judge(s,p,R,ch=None,below=None,orderer=None,stripped=False,here=False):
        """Judging's, with the voice that makes the block apart, or with every certified term replaced by its rule (the
        judged decision, for verdicts)."""
        return s.jd(p,R,ch,below,here,(orderer,stripped))
    def holds(s,r,p,R,ch,Jd,ruled):
        if r[0]!='certified': return super().holds(r,p,R,ch,Jd,ruled)
        inner=s.holds(r[4],p,R,ch,Jd,ruled)
        if inner is False: return False
        V,gone,_,Vu=s.judges(r,p,R,ch,Jd['below'],Jd['x'][0])[:4]; E=s.graph(R,ch)
        if s.count(*E,V,gone)>=r[2]: n=True
        else: n=UNK if Vu and s.count(*E,V|Vu,gone)>=r[2] else False      # bare, verdicts whose currency is UNK
        return AND([inner,n])
    # ---- verdicts
    def onto(s,p,R,ch,below):
        """The block a judgment puts the proposal's change onto: the charter in force, the block before a landing, or
        where nothing lands, the proposal's base."""
        X=s.E[p].body['commons']
        if X=='charter': return last_change(ch)
        if X not in ch.pins: return None
        c=s.chain(R,X,ch)[0]
        if below is not None: return c[below-1]
        return next((x for x in c[::-1] if root_of(s.manifest(x))==s.E[p].body['base']),None)
    def named_at(s,a,X):
        """The block a verdict's at names, where it is counted: as it names it, bare too."""
        return a
    def vunknown(s,j):
        """Bare, whether a verdict was judged by what a charter ruling changed, so whether it would count can't be said:
        the bare line is unknown in its own reach; for the charter, the block its at names isn't known to be in force bare
        or holds, bare, a charter that differs from its charter with rulings in any entry; otherwise the block its at names
        isn't on the bare chain in its own reach (genesis always is), or the charter in force in its own reach holds its
        rule entry or kernel version otherwise bare."""
        if not s.BARE or s.HALF: return False
        key=('vunk',j)
        if key in s.memo: return s.memo[key]
        b=s.E[j].body; X=s.E[b['p']].body['commons']; cv=s.ruled_call(s.line,s.reach[j]&~(1<<j)); t=s.twin(cv); a=b['at']
        if t is UNKLINE: out=True
        elif X=='charter': out=a!=G and a in s.blocks and (s.inforce(s.blocks[a]) is not True or bool(s.differs(a,'full')))
        else: out=any(cv.state.get(k)!=t.state.get(k) for k in ('rule/'+X,'kernel')) or not s.on_bare_chain(j)
        s.memo[key]=out; return out
    def bare_tbr(s,j):
        """Bare, whether a verdict's block, rule and version are those of its own reach on the bare line: the bare
        charter's rule entry and version there, and the bare line's last change (for the charter) or a block on the bare
        chain there; UNK where the bare line there is unknown. A verdict false with rulings by its block, rule or version is
        known not to count bare only where this is False: a mismatch with rulings only is what a charter ruling made, and
        then nobody can say what it would have signed (P141)."""
        b=s.E[j].body; X=s.E[b['p']].body['commons']; r=s.reach[j]&~(1<<j); t=s.twin(s.ruled_call(s.line,r))
        if t is UNKLINE: return UNK
        if (b['rule'],b['kernel'])!=(rdig(t,X),s.kv(t)): return False
        if X=='charter': return b['at']==last_change(t)
        return X in t.pins and b['at'] in s.bare_call(s.chain,r,X,t)[0]
    def on_bare_chain(s,j):
        """Whether the block a verdict on another commons than the charter names is on the bare chain in its own reach:
        genesis always is. Its judged decision bare there, onto that block, is read only where it is."""
        b=s.E[j].body; a=b['at']; X=s.E[b['p']].body['commons']; r=s.reach[j]&~(1<<j)
        if a==G: return True
        c=s.bare_chain(r,X,s.ruled_call(s.line,r)) if not s.BARE else s.chain(r,X,s.line(r)) if s.line(r) is not UNKLINE else UNK
        return c is not UNK and a in c[0]
    def true(s,j):
        """Whether a verdict says what the kernel computes in its own reach: the judged decision with the change put
        onto the block it names, and the rule and kernel version in force there. Fixed once it is an event. Also keeps
        whether the judged decision was open bare there, which is computed and never signed; whether it was open with
        rulings (ownruled); and whether the verdict is true but for its result (tbr): its block, rule and version those of
        its own reach, so that only what it signed of the outcome can make it false."""
        if j not in s.truth and s.BARE: return s.ruled_call(s.true,j)                  # a fact, with rulings
        if j not in s.truth:
            b=s.E[j].body; p=b['p']; r=s.reach[j]&~(1<<j); ch=s.line(r); X=s.E[p].body['commons']; below=None
            if s.impl is not None and s.kv(ch) not in s.impl: s.truth[j]=None; return None         # unknown here: held, never false
            if X=='charter': ok=b['at']==last_change(ch)
            else:
                c=s.chain(r,X,ch)[0] if X in ch.pins else []
                ok=b['at'] in c; below=c.index(b['at'])+1 if ok else None
            s.tbr[j]=False
            if ok:
                s.ownctx[j]=(p,r,ch,below); jd=s.ruled_call(s.judge,p,r,ch,below,None,True); s.ownruled[j]=jd['open']; s.ownbare[j]=jd['bare'] if X=='charter' or s.ruled_call(s.on_bare_chain,j) else UNK   # onto a block bare isn't on its chain: unknown
                s.ownhalf[j]=s.ruled_call(s.jd,p,r,ch,below,False,(None,True),'half')['bare']   # with the line as it is: what marks are found against
                s.tbr[j]=(b['rule'],b['kernel'])==(rdig(ch,X),s.kv(ch)); ok=s.tbr[j] and b['result']==('open' if jd['open'] else 'closed')
            s.truth[j]=ok
        return s.truth[j]
    def judges(s,r,p,R,ch,below,orderer):
        """The voices whose verdicts are current for a certified term, those set apart, the verdicts, and, bare, the voices
        whose verdicts' currency is UNK. Current: full, live where the proposal was made and still, in scope, not apart and
        not the orderer, true, signing the block judged here, with the rule and kernel version it signed in force at every
        charter block from its own to this one, and, ruled, signing open; bare, the judged decision open bare in its own
        reach. Here it must be open, ruled or bare. Bare is the mode: on the bare line, the block judged, the rule and the
        version are the bare line's; a verdict judged by what a charter ruling changed (vunknown), or whose judged decision
        bare in its own reach or here is UNK, is UNK, unless something known stops it counting. A verdict false with rulings
        only by the result it signed is UNK bare where its judged decision in its own reach differs bare: nobody can say what
        it would have signed (P137); where that decision is the same both ways, it signed against it both ways, and doesn't
        count. One false with rulings by its block, rule or version is known not to count bare only where that holds on the
        bare line too (bare_tbr); otherwise it is UNK (P141). In half mode, where marks are found, its judged decision in
        its own reach is read the same way, rulings inert and the line as it is, none is UNK, and a false verdict counts for
        nothing."""
        ruled=not s.BARE; key=('judges',r,p,R,ch.at,below,orderer,ruled)
        if key in s.memo: return s.memo[key]
        _,sc,t,ap,_=r; E,_=s.graph(R,ch); gone=s.apart(ap,p,ch,E)|(frozenset([orderer]) if orderer is not None else frozenset())
        jd=s.judge(p,R,ch,below,None,True); X=s.E[p].body['commons']; V=set(); used=set(); Vu=set(); uu=set()
        own=s.ownhalf if s.HALF else s.ownbare
        if jd['open'] is not False:
            at=s.onto(p,R,ch,below); path=s.path(ch)
            subj=s.apart(('subjects',),p,ch,E) if sc=='subjects' else None
            inside=lambda v: v in subj if subj is not None else inr(v[2],*sc)
            L=s.live(s.line(s.reach[p]))&s.live(ch)
            for j in bits(R):
                e=s.E[j]
                if e.kind!='verdict' or e.body['p']!=p: continue
                v=s.vo(s.seat_of(j)); b=e.body
                if v in gone or v not in L or not inside(v) or s.level(j,R,ch)!=2: continue
                t=s.true(j)
                if ruled:
                    if b['result']!='open' or not t: continue
                else:
                    if t is None: continue
                    if not s.tbr.get(j):                                                            # false with rulings in its block, rule or version:
                        if s.HALF or s.bare_tbr(j) is False: continue                               # and bare too, a known test
                        Vu.add(v); uu.add(j); continue                                              # with rulings only: unknown, read no further (P141)
                    if own[j] is False: continue                                                    # closed bare in its own reach
                    if not t and (s.HALF or own[j] is True and s.ownruled[j] is True): continue    # it signed closed onto a decision open both ways
                    if not t or s.vunknown(j) or own[j] is UNK or jd['open'] is UNK: Vu.add(v); uu.add(j); continue   # false only by its result, which a ruling in its own reach decided
                if s.named_at(b['at'],X)!=at: continue
                cv=s.line(s.reach[j]&~(1<<j))
                if any(rdig(c,X)!=b['rule'] or s.kv(c)!=b['kernel'] for c in path[path.index(cv):]): continue    # the whole span
                V.add(v); used.add(j)
        s.memo[key]=(V,gone,used,Vu-V,uu); return s.memo[key]
    def bare_certified(s,t,p,R,ch,below,orderer):
        """Bare, the verdicts a certified term counts toward the certificate: unknown where the bare line is, or where any
        verdict of the term has unknown currency bare, whatever its voice, so also where that voice has another verdict
        that counts (proofs section 3, P146)."""
        tw=s.twin(ch)
        if tw is UNKLINE: return UNK
        x=s.bare_call(s.judges,t,p,R,tw,below,orderer)
        return UNK if x[4] else set(x[2])
    def combine(s,p,R,ch,below,here,x,kind='full'):
        """Judging's, and where the two decisions differ, the marks of each verdict's judged decision in its own reach,
        for every verdict on the proposal true but for its result (A268, P142)."""
        out=super().combine(p,R,ch,below,here,x,kind)
        if out['open']!=out['bare']:
            vm=s.verdict_marks(p,R,ch,below,x,kind)
            if vm-out['mark']: out=dict(out,mark=out['mark']|vm)
        return out
    def verdict_marks(s,p,R,ch,below,x,kind='full'):
        """Where the two decisions differ: every verdict on p in R true but for its result, or false with rulings only by a
        block, rule or version the bare line doesn't refute (kind full), whether or not its currency differs. Gives the union
        of every mark of their judged decisions in their own reach, of the same kind and, for kind full, with the line as it
        is too: their closures, every mark they give whatever reads them, their states' marks, their own rulings and what
        they read included (P142, P145, P152); none where no rule, with rulings or bare, has a certified term. A verdict signs the outcome, so a ruling in its own reach that closed it there makes it count
        bare only, and nowhere else shows; and two rulings there can cancel in its judged decision, or in one of its states,
        each alone changing what it signs."""
        if len(x)>1 and x[1]: return set()                                           # a judged decision has no certified term
        X=s.E[p].body['commons']; cert=lambda c: c is UNKLINE or c.state.get('rule/'+X) is not None and has_cert(c.state['rule/'+X][1])
        if not cert(ch) and (kind!='full' or not cert(s.twin(ch))): return set()   # no certified term with rulings, nor bare: no verdict counts
        out=set()
        for j in bits(R):
            if s.E[j].kind!='verdict' or s.E[j].body['p']!=p or s.true(j) is None: continue
            if not s.tbr.get(j) and (kind!='full' or s.bare_call(s.bare_tbr,j) is False): continue
            c=s.ownctx.get(j)
            if c is None: continue
            for J_ in ([s.ruled_call(s.judge,c[0],c[1],c[2],c[3],None,True)] if kind=='full' else [])+[s.ruled_call(s.jd,c[0],c[1],c[2],c[3],False,(None,True),'half')]:
                out|=s.closure(J_)
        return out
    # ---- adoption: the best case, with some orderer apart
    def could_open(s,c,r):
        """Judging's, with its walk for range ends going into certified terms, and with some orderer apart."""
        rule=c.state['rule/charter'][1]; live=set(c.live.values())
        E=frozenset({(a,t) for x in s.path(c)[1:] for t,sp in x.sponsors.items() for a in sp})
        roots=frozenset(s.roots(c)); ends={''}
        def walk(x):
            if x[0] in('all','any'): [walk(y) for y in x[1:]]
            if x[0]=='changes': ends.update(y for y in x[1:3] if y is not None); walk(x[3])
            if x[0]=='certified': walk(x[4])
        walk(rule); ends|={D(v[1])[k] for n,v in c.state.items() if n.startswith('oblige/') for k in('lo','hi') if D(v[1])[k] is not None}
        b=sorted(ends); names=[x for x in (J.free(lo,hi) for lo,hi in zip(b,b[1:]+[None])) if x is not None]
        waivers=frozenset(s.vo(x) for x in live if 'waive' in s.grants[x]['acts'])
        if any(n.startswith('oblige/') and D(v[1])['commons']=='charter' for n,v in c.state.items()) and s.count(E,roots,waivers)<2: return False   # clearing rests on no one voice
        for o in sorted({s.vo(x) for x in live if 'order' in s.grants[x]['acts']},key=repr) if has_cert(rule) else [None]:
            s.bo=o
            try:
                if any(s.best(rule,a,nm,c,E,roots,live,nones(rule,nm)) for a in live if 'propose' in s.grants[a]['acts'] for nm in names): return True
            finally: s.bo=None
        return False
    def best(s,r,a,nm,c,E,roots,live,no):
        if r[0]!='certified': return super().best(r,a,nm,c,E,roots,live,no)
        _,sc,t,ap,inner=r
        if not s.best(inner,a,nm,c,E,roots,live,no): return False
        gone={s.vo(a)} if 'author' in ap or 'sponsors' in ap else set()
        if 'sponsors' in ap: gone|=s.admitted(s.vo(a),c)
        if s.bo is not None: gone.add(s.bo)
        within=lambda x: sc!='subjects' and inr(x[2],*sc)                         # a single free name has no subjects
        return s.count(E,roots,{s.vo(x) for x in live if within(x) and 'verdict' in s.grants[x]['acts']},frozenset(gone))>=t
