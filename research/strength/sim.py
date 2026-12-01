"""Checks what docs/strength.md promises: named scenarios (A316 on), then random charters, each report against an oracle
that replays, in the verdicts model, every coalition of live voices doing all it may and nobody else anything: with every
proposer, bundling any set of its own seats' rotations where the charter's rule reads `subjects`, setting aside its own
rulings a `none` would count, vouching as it chooses (each voice that may vouch for one live voice or none, every such
choice, where a `share-of` is read), citing everything or only what a block must and its live keys' chains, off the
charter under the charter in force or any older one on the line, its commons' blocks reported again where what it
cites lacks them, its verdicts citing the same, and one of its orderers making the block. From that: the fewest that carry out each decision, who it
needs, who alone can, whether those who signed can, who can veto it, who can stall it (an obligation event or a
proposal's own standing obligation, replayed, then a later proposal on which every other voice clears what it can);
each term's floor recomputed on the judging model's graph; and growth and capture, replayed block by block: admissions
at every cell's names, sponsored by the coalition or by one of it, confirmations one at a time of any live seat, of its
own, of only those the coalition admitted or of none, and rotations, after admissions or before them, trying the change
of the charter's rule after every step, until it is changed and roots are confirmed in a cell of unlimited names, or
nothing more lands. Every known value must be what the oracle finds, every range must hold it, and every value the
report calls unsure must be one its two readings part on. And every witness the report gives is replayed by its moves
alone, sharing nothing with the model's own replay, and every value `can` gives must rest on one. Usage: sim.py [worlds]
[seed]; GK=n replays every coalition's growth and stall in worlds of up to n live voices (4)."""
import functools, importlib.util, itertools, os, random, sys, time
import model
HERE=os.path.dirname(os.path.abspath(__file__))
def _load(name,path,as_model):
    spec=importlib.util.spec_from_file_location(name,path); m=importlib.util.module_from_spec(spec)
    keep=sys.modules.get('model'); sys.modules['model']=as_model
    try: spec.loader.exec_module(m)
    finally: sys.modules['model']=keep
    return m
VS=_load('verdicts_sim',os.path.join(HERE,'..','verdicts','sim.py'),model.V)
V,J=model.V,model.J
G,ALL,D,oid,ob,inr=model.G,model.ALL,model.D,model.oid,J.ob,model.inr
EVERY=VS.EVERY; S=VS.S; genesis=VS.genesis
C1=('count','approve',ALL,1,()); C2=('count','approve',ALL,2,())
NOSA=tuple(a for a in EVERY if a!='set-aside')
def cert(t,r,sc=ALL,ap=()): return ('certified',sc,t,ap,r)
def NO(*xs): return tuple(a for a in EVERY if a not in xs)
# ---- worlds as recipes: a function that builds the same world on any model, so the oracle can build it again
class Book(VS.Book):
    cite=None                                                                   # None: cite everything; else the seat names whose live keys' chains are cited
    X='charter'                                                                 # the commons a block is of
    upto=None                                                                   # None: the charter in force; else an older charter block a block is judged under
    def acts(s,u): return s.m.grants[u]['acts']
    def allowed(s,i):
        """Whether an event may be cited by one judged under the charter `upto`: its reach holds no later charter block."""
        if s.upto is None: return True
        m=s.m; h=0 if s.upto==model.G else m.blocks[s.upto].height
        return m.line(m.reach[i]).height<=h
    def heads(s):
        """The last event of each chain: what an event cites to reach everything, each left out where another reaches it,
        within the 64 it may list; under an older charter, everything whose reach holds no later charter block. Citing only
        what it must: the charter block it is judged under, and the chains of the live keys of the seats in cite."""
        h={}; m=s.m
        for i,e in enumerate(s.m.E):
            if e is not None and s.allowed(i): h[e.under]=i
        for u,j in getattr(s,'tipsel',{}).items():                              # a branched key's events chain on from the point chosen
            new=[i for i,e in enumerate(m.E) if e is not None and e.under==u and i not in s.base and s.allowed(i)]
            if s.allowed(j) or new: h[u]=max(new) if new else j
        if s.cite is None:                                                      # everything: every event allowed that no other reaches, every tip of every chain
            al=[i for i,e in enumerate(m.E) if e is not None and s.allowed(i)]; reached=0
            for i in al: reached|=m.reach[i]&~(1<<i)
            out={i for i in al if not (reached>>i)&1}
        else:
            ch=s.ch(); out={h[ch.live[n]] for n in s.cite if n in ch.live and ch.live[n] in h}
            at=ch.at if s.upto is None else s.upto
            if at!=model.G: out.add(at)
        return sorted(j for j in out if not any(k!=j and (m.reach[k]>>j)&1 for k in out))
    def reach_cited(s):
        m=s.m; R=0
        for j in s.heads(): R|=m.reach[j]
        return R
    def head(s,X='main'):
        """The head of a commons, as the base a pass names: its lowest valid report within what is cited."""
        m=s.m; R=s.judged(); b=m.chain(R,X,m.line(R))[0][-1]
        return model.G if b==model.G else min(j for j in model.bits(R) if j in m.valid and m.valid[j][0]==b)
    def fork_under(s):
        """Under an older charter, a key whose chain has passed it chains on from its last event the charter allows, or
        starts again where none is: its events there are full where no block cites what came after."""
        if s.upto is None: return
        m=s.m
        for u in list(s.last):
            j=s.last[u]
            if j is not None and not s.allowed(j):
                ok=[i for i,e in enumerate(m.E) if e is not None and e.under==u and s.allowed(i)]
                if ok: s.last[u]=max(ok)
                else: del s.last[u]
    def choose(s,tips):
        """Branched seats chain on from the points given: their last events are these."""
        s.tipsel=dict(tips); s.base=set(range(len(s.m.E)))
        for u,j in tips.items(): s.last[u]=j
    def judged(s):
        """The reach a block's judgment reads, besides its maker's chain: everything, or what it cites."""
        return s.R() if s.cite is None and s.upto is None else s.reach_cited()
    def able(s,n):
        """Whether a live seat can act under the charter `upto`: its seat was made at or before it and its key's chain is
        allowed there."""
        if s.upto is None: return True
        m=s.m; u=s.ch().live.get(n)
        if u is None: return False
        h=0 if s.upto==model.G else m.blocks[s.upto].height
        if u[1]!=model.G and m.blocks[u[1]].height>h: return False
        last=[i for i,e in enumerate(m.E) if e is not None and e.under==u]
        return not last or s.allowed(last[-1])
    def rereport(s,K):
        """Off the charter: the first orderer of K that can act reports X's blocks again, from the head of X's chain in
        what is cited up to X's head in the whole book."""
        if s.X=='charter': return
        m=s.m; ch=s.ch(); full=m.chain(s.R(),s.X,ch)[0]
        R=s.reach_cited() if s.cite is not None or s.upto is not None else s.R(); have=m.chain(R,s.X,m.line(R))[0]
        if have==full or have!=full[:len(have)]: return
        o=[n for n in sorted(K) if n in ch.live and 'order' in s.acts(ch.live[n]) and s.able(n)]
        if not o: return
        for h in range(len(have),len(full)):
            body=dict(m.body[full[h]]); body['proposal']=None
            if s.put(ch.live[o[0]],'block',body) is None: return
    def put(s,u,kind,body,seen=None): return super().put(u,kind,body,s.heads() if seen is None else seen)
    def verdict(s,u,p,seen=None,lie=None,at=None,**kw):
        """A verdict is signed after the rest, in a reach of its judge's choosing: citing what the block cites (verdicts
        section 2: its cut is its own reach)."""
        return super().verdict(u,p,s.heads() if seen is None else seen,lie,at,**kw)
    def everyone(s,p,K=None,aside=None):
        """Every live seat in K (every one by default) does all it may for p: each ruling the rule counts, those a binding
        none would count only where one of K sets them aside; a waiver and a pass of each obligation on p; then a verdict
        where the rule is certified."""
        ch=s.ch(); K=set(ch.live) if K is None else set(K)&set(ch.live)
        act(s,p,K)
    def opens_by(s,p,K=None,first=False):
        """The live orderers of p's commons, in K if given, with whom p's decision is open with rulings, each apart as the
        maker. first: stop at the first, where no certified term makes the maker matter."""
        m=s.m; R0=s.judged()|m.reach[p]; ch0=m.line(R0); out=set()
        X=m.E[p].body['commons']; r=ch0.state.get('rule/'+X)
        one=first and r is not None and not any(t[0]=='certified' for t in model.terms_of(r[1],[]))
        last={}
        for i,e in enumerate(m.E):
            if e is not None: last[e.under]=i
        for n,u in sorted(s.ch().live.items()):
            if (K is None or n in K) and 'order' in s.acts(u):
                R=R0|(m.reach[last[u]] if u in last else 0); ch=m.line(R)          # the block reaches its maker's chain too
                if X!='charter' and forked(m,u): continue                           # off the charter a maker's block must be full where it lands: a forked key's never is
                if ch is None or s.upto is not None and ch.at!=s.upto or 'rule/'+X not in ch.state: continue   # this maker can't be judged there
                ok=m.judge1(p,R,ch,None,False,(m.vo(u),False))['open'] is True
                if ok:
                    out.add(n)
                    if one: return out
                elif one: return out
        return out
    def charter(s,u,change,K=None):
        """A charter change by u, everyone in K doing all they may, landed by the first orderer of K with whom it is open."""
        q=s.propose(u,change,X='charter')
        if q is None: return None
        K=set(s.ch().live) if K is None else set(K)
        s.everyone(q,K); ok=sorted(s.opens_by(q,K))
        return s.land(s.ch().live[ok[0]],q,X='charter') if ok else None
def counted_all(r):
    """Every action a rule counts toward opening, certified terms' rules included."""
    if r[0] in('all','any'): return set().union(*map(counted_all,r[1:]))
    if r[0]=='changes': return counted_all(r[3])
    if r[0]=='certified': return counted_all(r[4])
    return {r[2]} if r[0]=='by' else {r[1]} if r[0] in('count','share') else set()
def nones_for(r,names,out=None):
    """For the names a proposal changes, the (seats, apart) each action is forbidden from by the none terms that bind it."""
    out={} if out is None else out
    if r[0] in('all','any'): [nones_for(x,names,out) for x in r[1:]]
    elif r[0]=='changes':
        if any(inr(n,r[1],r[2]) for n in names): nones_for(r[3],names,out)
    elif r[0]=='certified': nones_for(r[4],names,out)
    elif r[0]=='none': out.setdefault(r[1],[]).append((r[2],r[3]))
    return out
def has_share(r):
    if r[0] in('all','any'): return any(has_share(x) for x in r[1:])
    if r[0]=='changes': return has_share(r[3])
    if r[0]=='certified': return has_share(r[4])
    return r[0]=='share'
def forbidden(m,nos,p,ch,E,v):
    """Whether a none binding the proposal would count v's ruling: the judging model's own apart, on the real proposal."""
    for sc,ap in nos:
        inside=v in m.apart(('subjects',),p,ch,E) if sc=='subjects' else inr(v[2],*sc)
        if inside and v not in m.apart(ap,p,ch,E): return True
    return False
def act(b,p,K,veto=None):
    """The seats K do all they may on p: each counted ruling, a binding none's only where one of them sets it aside, which
    it then does; a waiver and a pass toward each obligation; then verdicts. veto: a seat that then also makes a ruling of
    each none action, not set aside."""
    m=b.m; ch=b.ch(); R=b.judged()|m.reach[p]; cj=m.line(R); X=m.E[p].body['commons']   # judged under the charter it cites
    if cj is None or 'rule/'+X not in cj.state: return
    rule=cj.state['rule/'+X][1]; E=m.graph(R,cj)[0]
    names=[n for n,_,_ in m.E[p].body['change']]; nos=nones_for(rule,names)
    seats=[ch.live[n] for n in sorted(ch.live) if n in K and b.able(n)]
    aside=[u for u in seats if 'set-aside' in b.acts(u)]; forb=[]
    for u in seats:
        for a in sorted(counted_all(rule)):
            if a in model.SPECIAL: continue                                     # a term never counts these (formats §7)
            if 'rule' not in b.acts(u): continue
            f=forbidden(m,nos.get(a,()),p,cj,E,m.vo(u))
            if f and not aside: continue
            j=b.say(u,p,a)
            if f and j is not None: forb.append(j)
    for j in forb: b.say(aside[0],j,'set-aside')
    for d in sorted(m.obligations(p,R,cj).values(),key=oid):
        for u in seats:
            if 'waive' in b.acts(u): b.say(u,p,'waive',ob=oid(d))
            k=[k for k in D(d)['kinds'] if 'evidence/'+k in b.acts(u)]
            if k: b.evidence(u,d,'pass',p,kind=k[0])
    if V.has_cert(rule) or any(t[0]=='certified' for t in model.terms_of(rule,[])):
        for u in seats:
            if 'verdict' in b.acts(u): b.verdict(u,p)
    if veto is not None and veto in ch.live and 'rule' in b.acts(ch.live[veto]):
        for a in sorted(nos): b.say(ch.live[veto],p,a)
def value(n,cur):
    """A change of name n from what it holds: any content, since a decision reads names; a root's entry removed."""
    if n.startswith('root/') and cur is not None: return None
    return ('v',1) if cur!=('v',1) else ('v',2)
def build(recipe,M):
    if 'k' in recipe: M=functools.partial(M,kernels=recipe['k'])
    b=Book(recipe['g'],M); recipe['f'](b); return b
def names_of(rep_model,R):
    m=rep_model; ch=m.line(R); I=model.ids_of(m); return {I(m.vo(u)):n for n,u in ch.live.items()}
def recipe(g,f=lambda b: None): return dict(g=g,f=f)
# ---- the oracle: every coalition, every strategy, judged
def subsets(xs):
    xs=sorted(xs)
    for k in range(len(xs)+1):
        for T in itertools.combinations(xs,k): yield frozenset(T)
CAP=64                                                                          # vouch choices the oracle tries for one coalition
def vouch_sets(b,K,share):
    """The vouches a coalition may make, as the oracle tries them: where no share-of is read, every voice of K that may
    vouch vouches for every live voice (vouches only add paths); otherwise each such voice vouches for one live voice or
    none, every choice, or where there are more than CAP, each one alone and every one for every voice of K."""
    ch=b.ch(); live=sorted(ch.live); vs=[n for n in sorted(K) if 'vouch' in b.acts(ch.live[n])]
    if not share: return [tuple((u,t) for u in vs for t in live if t!=u)]
    opts=[[None]+[t for t in live if t!=u] for u in vs]
    n=1
    for o in opts: n*=len(o)
    if n<=CAP: return [tuple((u,t) for u,t in zip(vs,c) if t is not None) for c in itertools.product(*opts)]
    out=[(),tuple((u,t) for u in vs for t in sorted(K) if t!=u)]
    for u,o in zip(vs,opts):
        for t in o[1:]: out.append(((u,t),))
    return out
def bundles(b,X,n,K):
    """Rotations of K's own seats a proposal of n may bundle: every set of them, where the charter's rule reads subjects."""
    ch=b.ch()
    if X!='charter' or not model.mentions(ch.state['rule/charter'][1],'subjects'): return [()]
    own=[x for x in sorted(K) if x in ch.live and 'seat/'+x!=n]
    return [B for k in range(len(own)+1) for B in itertools.combinations(own,k)]
def propose_all(b,cells,K,cur_of):
    """Every proposal K may make for each cell: each proposer of K, each bundle of its own seats."""
    m=b.m; ch=b.ch(); ps=[]
    for X,n in cells:
        if 'rule/'+X not in ch.state: continue
        cur=cur_of(b,X,n)
        for B in bundles(b,X,n,K):
            change=[(n,cur,value(n,cur))]+[('seat/'+x,ch.state['seat/'+x],('seat','k'+x+'-b',ch.state['seat/'+x][2])) for x in B]
            for a in sorted(K):
                if a in ch.live and 'propose' in b.acts(ch.live[a]):
                    p=b.propose(ch.live[a],change,X=X)
                    if p is not None: ps.append(((X,n),a,p))
    return ps
def cur_of(b,X,n):
    m=b.m; ch=b.ch()
    return ch.state.get(n) if X=='charter' else m.manifest(m.chain(b.R(),X,ch)[0][-1]).get(n)
def droppable(b):
    """Whether some vouch in the ledger is one some block may leave out: outside the reach of the charter line's last block."""
    m=b.m; ch=b.ch(); R=b.R(); mask=getattr(ch,'reach',0) or 0
    return any(m.E[j].kind=='vouch' and not (mask>>j)&1 for j in model.bits(R))
def tip_choices(b,K):
    """Where a seat of K has branched its chain, each point it may chain on from: each of its events whose own reach holds
    no two of its events of one seq and that no other such event reaches. Every choice for every such seat, at most 16."""
    m=b.m; ch=b.ch(); opts=[]
    for n in sorted(K):
        u=ch.live.get(n)
        js=[j for j,e in enumerate(m.E) if e is not None and e.under==u]
        q=[m.E[j].seq for j in js]
        if len(q)==len(set(q)): continue
        clean=[j for j in js if (lambda r: len(r)==len(set(r)))([m.E[k].seq for k in js if (m.reach[j]>>k)&1])]
        top=[j for j in clean if not any(k!=j and (m.reach[k]>>j)&1 for k in clean)]
        if top: opts.append([(u,j) for j in top])
    return [dict(x) for x in itertools.product(*opts)][:16] or [{}]
def forked(m,u):
    """Whether a key holds two events of one seq: then no later event of it is full in a reach that holds both."""
    q=[e.seq for e in m.E if e is not None and e.under==u]
    return len(q)!=len(set(q))
def obl_record(b,X):
    """Whether the record holds an obligation a block of X may leave out: an obligation event on X outside the charter
    line's last block's reach, or a proposal on X listing a standing obligation of its own."""
    if X=='charter': return False
    m=b.m; ch=b.ch(); mask=getattr(ch,'reach',0) or 0
    return any((m.E[j].kind=='obligation' and not (mask>>j)&1 and D(m.E[j].body['def'])['commons']==X)
               or (m.E[j].kind=='proposal' and m.E[j].body.get('commons')==X and any(D(d).get('standing') for d in m.E[j].body.get('obliges',()))) for j in model.bits(b.R()))
def older(b,X):
    """The charter blocks before the one in force on the line where X has a rule, newest first."""
    if X=='charter': return []
    return [c.at for c in reversed(b.m.path(b.ch())[:-1]) if 'rule/'+X in c.state]
def modes(b,X,share):
    """How a coalition's block may cite: (an older charter it is judged under or None, whether it cites only what it
    must and its own chains). Under the charter in force everything, and where a share-of may lose a vouch or the record
    an obligation, only what it must; off the charter, under each older charter, both."""
    out=[(None,False)]
    if share and droppable(b) or obl_record(b,X): out.append((None,True))
    for c in older(b,X): out+=[(c,False),(c,True)]
    return out
def oracle(recipe,cells,vetoes=()):
    """For each (commons, name): for each coalition K of live seat names, whether some strategy of K opens a proposal of
    it with an orderer of K as the maker: its vouches, citing everything or, where a share-of is read and some vouch may
    be left out or an obligation the record holds, only what a block must and K's own chains; and off the charter, judged
    under each older charter on the line, citing everything allowed there or only that charter block and K's chains,
    the commons' blocks reported again by an orderer of K where what it cites lacks them. With vetoes: also, for each
    proposer and voice v, whether every live voice, with v also vetoing, still opens one, citing everything."""
    b=build(recipe,V.Model); ch=b.ch(); live=sorted(ch.live); out={c:{} for c in cells}
    Xs={c[0] for c in cells}
    share=any(has_share(x.state['rule/'+X][1]) for X in Xs for x in b.m.path(ch) if 'rule/'+X in x.state)
    md={X:modes(b,X,share) for X in Xs}
    for K in subsets(live):
        for c in cells: out[c][K]=False
        for T in vouch_sets(b,K,share):
            for c in cells:
                for upto,mine in md[c[0]]:
                    if out[c][K]: break
                    for tips in tip_choices(b,K):
                        if out[c][K]: break
                        b2=build(recipe,V.Model); ch2=b2.ch(); b2.cite=set(K) if mine else None; b2.X=c[0]; b2.upto=upto
                        b2.choose(tips); b2.fork_under()
                        for u,t in T: b2.put(ch2.live[u],'vouch',dict(seat=ch2.live[t]))
                        b2.rereport(K)
                        for c_,a,p in propose_all(b2,[c],K,cur_of):
                            act(b2,p,K)
                            if b2.opens_by(p,K,True): out[c][K]=True; break
    vt=None
    if vetoes:
        L=frozenset(live); opened={}; still={}
        vs=[v for v in live if 'rule' in b.acts(ch.live[v])]
        for T in vouch_sets(b,L,share):
            for v in [None]+vs:
                for c in vetoes:
                    b2=build(recipe,V.Model); ch2=b2.ch()
                    for u,t in T: b2.put(ch2.live[u],'vouch',dict(seat=ch2.live[t]))
                    for c_,a,p in propose_all(b2,[c],L,cur_of):
                        if v is None and opened.get((c,a)): continue
                        if v is not None and (not opened.get((c,a)) or still.get((c,a,v))): continue
                        act(b2,p,L,veto=v); o=bool(b2.opens_by(p,L,True))
                        if v is None: opened[(c,a)]=opened.get((c,a),False) or o
                        else: still[(c,a,v)]=still.get((c,a,v),False) or o
        vt={c:{v for v in vs if any(opened.get((c,a)) and not still.get((c,a,v)) for a in live)} for c in vetoes}
        vt['opened']={c for c in vetoes if any(opened.get((c,a)) for a in live)}
    return out,live,vt
def truth(res,live):
    """From one cell's coalitions: the fewest, who it needs, who alone can. A coalition holding one that carries it out
    does too, its other voices silent and uncited, so the replays are closed upward first."""
    res={K:any(res[J] for J in res if J<=K and res[J]) for K in res}
    ok=lambda K: bool(res[frozenset(K)])
    sizes=[len(K) for K in res if res[K]]; few=min(sizes) if sizes else None
    needs={v for v in live if few is not None and not ok(set(live)-{v})}
    alone={v for v in live if ok({v})}
    return few,needs,alone,ok
# ---- each term's floor, recomputed on the judging model's graph
def leaves_of(m,p,r,names,out):
    """The oracle's own reading of a rule for a proposal: its leaves in order, met as the obligations the judging model
    finds on the proposal, in rising order of id."""
    op=r[0]
    if op in('all','any'): [leaves_of(m,p,x,names,out) for x in r[1:]]
    elif op=='changes':
        if any(inr(n,r[1],r[2]) for n in names): leaves_of(m,p,r[3],names,out)
    elif op=='met':                                                             # the charter's oblige/ entries: the record's obligations are no term
        ch=m.line(m.reach[p]); mine={v[1] for k,v in ch.state.items() if k.startswith('oblige/')}
        out.extend(('obligation',d) for _,d in sorted((oid(d),d) for d in m.obligations(p,m.reach[p],ch).values() if d in mine))
    elif op=='certified': out.append(r); leaves_of(m,p,r[4],names,out)
    else: out.append(r)
    return out
def must_graph(b,X):
    """The judging model's graph on what every block of X judged under the charter in force must cite: sponsorships, and
    the vouches in the reach of the charter line's last block (a maker may report X's blocks again itself)."""
    m=b.m; R=b.R(); ch=b.ch(); mask=getattr(ch,'reach',0) or 0
    E={(a,t) for c in m.path(ch)[1:] for t,sp in c.sponsors.items() for a in sp}
    E|={(m.vo(m.seat_of(j)),m.vo(m.E[j].body['seat'])) for j in model.bits(R) if (mask>>j)&1 and m.E[j].kind=='vouch' and m.level(j,R,ch)==2}
    return frozenset(E)
def term_truth(recipe,X,n):
    """Each term's floor as section 5 defines it, over every proposer's real proposal and every orderer: counted by the
    judging model's count on its graph, with every vouch a live voice may make for another added for the side that acts,
    and an electorate on what every block must cite, certified or not; set apart by its apart."""
    b=build(recipe,V.Model); m=b.m; ch=b.ch(); R=b.R()
    cur=cur_of(b,X,n); rule=ch.state.get('rule/'+X)
    if rule is None: return ()
    voices={m.vo(u):u for u in ch.live.values()}; has=lambda v,a: a in m.grants[voices[v]]['acts']
    ps=[b.propose(u,[(n,cur,value(n,cur))],X=X) for u in ch.live.values() if 'propose' in m.grants[u]['acts']]
    ps=[p for p in ps if p is not None]; R=b.R(); E,roots=m.graph(R,ch)
    Ev=frozenset(E|{(a,x) for a in voices if has(a,'vouch') for x in voices if x!=a})
    aside=any(has(v,'set-aside') for v in voices)
    bund=X=='charter' and model.mentions(ch.state['rule/charter'][1],'subjects')
    orderers=[v for v in voices if has(v,'order')] or [None]
    cnt=lambda S,gone,EE=Ev: J.count(EE,roots,S,gone)
    if not ps: ps=[None]
    vals=None; kinds=None
    for p in ps:
        if p is None: return None
        L=leaves_of(m,p,rule[1],[n],[]); nos=nones_for(rule[1],[n]); sub=m.apart(('subjects',),p,ch,E)
        cert=any(t[0]=='certified' for t in L); Em=must_graph(b,X)
        plus=set(voices) if bund else set()
        inside=lambda v,sc,pl=False: (v in sub or (pl and v in plus)) if sc=='subjects' else inr(v[2],*sc)
        fb=lambda v,a: (not aside) and forbidden(m,[x for x in nos.get(a,()) if not (bund and 'subjects' in x[1])],p,ch,E,v)   # a bundled seat a none sets apart is spared
        gone=lambda ap,most=False: m.apart(ap,p,ch,E)|(frozenset(plus) if most and 'subjects' in ap else frozenset())
        out=[]
        for t in L:
            if t[0]=='none': out.append(0); continue
            if t[0]=='by':
                v=m.vo(ch.live[t[1]]) if t[1] in ch.live else None
                out.append(1 if v is not None and has(v,'rule') and not fb(v,t[2]) else None); continue
            if t[0]=='obligation':
                d=t[1]; x=D(d)
                if any(has(v,'waive') for v in voices): out.append(1); continue
                pool={v for v in voices if inr(v[2],*x['scope']) and any(has(v,'evidence/'+k) for k in x['kinds'])}
                out.append(x['t'] if cnt(pool,m.apart(x['apart'],p,ch,E))>=x['t'] else None); continue
            if t[0]=='certified':
                pool={v for v in voices if inside(v,t[1],True) and has(v,'verdict')}
                out.append(t[2] if any(cnt(pool,m.apart(t[3],p,ch,E)|({mk} if mk else set()))>=t[2] for mk in orderers) else None); continue
            pool={v for v in voices if inside(v,t[2],True) and has(v,'rule') and not fb(v,t[1])}
            if t[2]=='subjects' and 'subjects' in t[-1]: pool=set()                 # a bundle's own seats are set apart with it
            if t[0]=='count': out.append(t[3] if cnt(pool,gone(t[4]))>=t[3] else None); continue
            El={v for v in voices if inside(v,t[2]) and has(v,'rule')}; e=J.count(Em,roots,El,gone(t[5],True)); y=cnt(pool,gone(t[5]))   # e on what every block must cite, certified too
            out.append(max(1,-(-t[3]*e//t[4])) if y>=1 and y*t[4]>=t[3]*e else None)
        kinds=tuple(model.TERMS.index(t[0]) for t in L)
        vals=out if vals is None else [x if y is None else y if x is None else min(x,y) for x,y in zip(vals,out)]
    return tuple(zip(kinds,vals))
# ---- stall, replayed
NOBODY='nobody-holds-this'
def bound(b,X,targets,K,trap):
    """After K's move: a later proposal of X, at a name whose rule reads met, every voice outside K giving every waiver
    and pass toward trap it may. Whether trap is then neither met nor waived."""
    ch=b.ch(); out=[n for n in sorted(ch.live) if n not in K]
    props=[n for n in out if 'propose' in b.acts(ch.live[n])]+[n for n in sorted(K) if n in ch.live and 'propose' in b.acts(ch.live[n])]
    for n in targets:
        for a in props:
            cur=cur_of(b,X,n); p=b.propose(ch.live[a],[(n,cur,value(n,cur))],X=X)
            if p is None: continue
            for u in out:
                g=ch.live[u]
                if 'waive' in b.acts(g): b.say(g,p,'waive',ob=oid(trap))
                k=[k for k in D(trap)['kinds'] if 'evidence/'+k in b.acts(g)]
                if k: b.evidence(g,trap,'pass',p,kind=k[0])
            st=b.state(p,trap)[0]; return st is not None and st not in ('met','waived')
    return not any('waive' in b.acts(ch.live[u]) or any('evidence/'+k in b.acts(ch.live[u]) for k in D(trap)['kinds']) for u in out)   # nobody can propose: bound unless another could clear it
def stalls(recipe,X,K):
    """Replayed: K binds every later proposal of X that reads met to an obligation no voice outside it clears: by an
    obligation event of a kind nobody holds, where one of K holds oblige; or by carrying out a change of X whose proposal
    lists a standing obligation of its own, on every name of X, of a kind nobody holds or of one K holds, citing
    everything or only what it must. Then the obligation must stay uncleared on a later proposal (bound)."""
    rb=build(recipe,model.Model); rep=model.Report(rb.m,rb.R())
    targets=[lo for lo in rep.breaks(X) if model.Change(rep.w,X,(lo,)).met]
    if not targets: return False
    b=build(recipe,V.Model); ch=b.ch(); K=set(K)&set(ch.live)
    for x in sorted(K):
        if 'oblige' in b.acts(ch.live[x]):
            trap=ob(X,'',None,(NOBODY,),t=1,standing=True); b2=build(recipe,V.Model)
            b2.put(b2.ch().live[x],'obligation',{'def':trap,'target':None})
            if bound(b2,X,targets,K,trap): return True
            break
    kinds=[(NOBODY,)]+[(k,) for k in sorted({a[9:] for x in K for a in b.acts(ch.live[x]) if a.startswith('evidence/')})]
    share=any(has_share(x.state['rule/'+X][1]) for x in b.m.path(ch) if 'rule/'+X in x.state)
    for ks in kinds:
        trap=ob(X,'',None,ks,t=1,standing=True)
        for upto,mine in modes(b,X,share):
            for lo in rep.breaks(X):
                for a in sorted(K):
                    b2=build(recipe,V.Model); ch2=b2.ch(); b2.cite=set(K) if mine else None; b2.X=X; b2.upto=upto; b2.fork_under()
                    if 'propose' not in b2.acts(ch2.live[a]): continue
                    b2.rereport(K)
                    cur=cur_of(b2,X,lo)
                    p=b2.propose(ch2.live[a],[(lo,cur,value(lo,cur))],X=X,obliges=(trap,))
                    if p is None: continue
                    act(b2,p,K); ok=sorted(b2.opens_by(p,K,True))
                    if not ok: continue
                    blk=b2.land(b2.ch().live[ok[0]],p,X=X); b2.cite=None; b2.upto=None
                    for i,e in enumerate(b2.m.E):                                  # later events chain on from each key's last event again
                        if e is not None: b2.last[e.under]=i
                    if blk is not None and b2.status(blk)=='matched' and bound(b2,X,targets,K,trap): return True
    return False
# ---- growth and capture, replayed
class Closure:
    """Replayed block by block: K admits seats (every capability, a key it holds) at the names of the report's growth
    cells, confirms live seats as roots (confirm: 'all', any live seat, K's or silent; 'mine', only seats it admitted;
    'none'), and rotates seats into keys it holds, each where K alone lands it, trying to change the charter's rule after
    every step, until the rule is changed and two roots are confirmed in a cell of unlimited names, or nothing more lands.
    Its vouches, once made, stay. cite: its blocks cite only what they must and its own chains."""
    def __init__(s,recipe,K,cells,N=5,confirm='all',cite=False,first='admit',spons='all'):
        s.r=recipe; s.ops=[]; s.C=set(K); s.K0=set(K); s.firsts=set(); s.cells=cells; s.N=N; s.confirm=confirm; s.cite=cite
        s.first=first; s.spons=spons; s.met=set()                               # met: the choices this run came across
        s.b=build(recipe,V.Model); s.grew=False; s.took=False; s.made={c:[] for c in cells}
        s.allacts=tuple(sorted(set(EVERY)|{a for u in s.b.ch().live.values() for a in s.b.acts(u)}))
        s.rot=set(); s.share=has_share(s.b.ch().state['rule/charter'][1]) if 'rule/charter' in s.b.ch().state else False
    def fresh(s):
        b=build(s.r,V.Model)
        for f in s.ops: f(b)
        return b
    def land(s,b,change,C,vouch=False):
        b.cite=set(C) if s.cite else None
        try: return s.land_(b,change,C,vouch)
        finally: b.cite=None
    def land_(s,b,change,C,vouch):
        ch=b.ch()
        if vouch:
            done=b.__dict__.setdefault('vouched',set())                         # each vouch once: another adds no path
            for u in sorted(C):
                if u in ch.live and 'vouch' in b.acts(ch.live[u]):
                    for t in sorted(C):
                        if t!=u and t in ch.live and (ch.live[u],ch.live[t]) not in done:
                            b.put(ch.live[u],'vouch',dict(seat=ch.live[t])); done.add((ch.live[u],ch.live[t]))
        ch=b.ch(); base=change(b); names={n for n,_,_ in base}
        own=[x for x in sorted(C) if x in ch.live and 'seat/'+x not in names and (x in s.K0 or x in s.rot or x in s.firsts)]
        bund=[()]
        if model.mentions(ch.state['rule/charter'][1],'subjects'):
            bund=[B for k in range(min(len(own),3)+1) for B in itertools.combinations(own,k)]
            for c in s.made:                                                    # every seat of one cell it admitted
                B=tuple(x for x in s.made[c] if x in ch.live and 'seat/'+x not in names)
                if len(B)>1 and B not in bund: bund.append(B)
        rule=ch.state['rule/charter'][1]; who=model.mentions(rule,'author') or model.mentions(rule,'sponsors')
        for B in bund:
            chg=base+[('seat/'+x,ch.state['seat/'+x],('seat','k'+x+'-b'+str(len(b.m.E)),ch.state['seat/'+x][2])) for x in B]
            tried=0
            for a in sorted(C):
                if a in ch.live and 'propose' in b.acts(ch.live[a]) and (a in s.K0 or a in s.rot or a in s.firsts):   # seats it admitted in one cell are alike
                    if tried and not who: break                                  # the proposer matters only where it is set apart
                    bt=fork_book(b); q=bt.propose(ch.live[a],chg,X='charter'); tried+=1   # each try on a copy, kept only where it lands
                    if q is None: continue
                    rest=set(C)-s.K0; ok=[]
                    if s.spons=='single' and all(n.startswith('seat/') and c is None for n,c,_ in base):   # an admission sponsored by one voice
                        s.met.add('admit')
                        for u in sorted((s.K0|s.rot)&set(C)):                         # a voice of the reach, K's or taken over
                            b1=fork_book(b); q1=b1.propose(ch.live[a],chg,X='charter')
                            if q1 is None: continue
                            act(b1,q1,{u}); ok=sorted(b1.opens_by(q1,C))
                            if ok:
                                got=b1.land(b1.ch().live[ok[0]],q1,X='charter')
                                if got is not None: b.__dict__.update(b1.__dict__)
                                return got
                    elif all(n.startswith('seat/') and c is None for n,c,_ in base) and len(C)>1: s.met.add('admit')
                    if rest: act(bt,q,rest); ok=sorted(bt.opens_by(q,C))        # the seats it admitted or took over alone first, so they sponsor what lands
                    if not ok: act(bt,q,s.K0 if rest else C); ok=sorted(bt.opens_by(q,C))
                    if ok:
                        got=bt.land(bt.ch().live[ok[0]],q,X='charter')
                        if got is not None: b.__dict__.update(bt.__dict__)
                        return got
        return None
    def step(s,change,C):
        """Lands a charter change with K's current voices: on a fork of the book as it is, without new vouches; or, on a
        fresh copy where a share-of is read and else a fork, with them. A try that fails leaves nothing behind."""
        C_=set(C)
        b=fork_book(s.b)
        if s.land(b,change,C_,False) is not None:
            s.b=b; s.ops.append(lambda b,change=change,C_=C_: s.land(b,change,C_,False)); return True
        b=s.fresh() if s.share else fork_book(s.b)                              # vouches only add paths where no share-of is read
        if s.land(b,change,C_,True) is not None:
            s.ops.append(lambda b,change=change,C_=C_: s.land(b,change,C_,True)); s.b=b; return True
        return False
    def take(s):
        """Changes rule/charter to a rule that holds where it holds, any[old]: if K lands it, K takes the charter, and the
        world reads the same after."""
        tgt=lambda b: [('rule/charter',b.ch().state['rule/charter'],('rule',('any',b.ch().state['rule/charter'][1])))]
        return s.step(tgt,s.C)
    def after(s):
        if not s.took and s.take(): s.took=True
    def run(s,rounds=30):
        made=s.made; ch=s.b.ch()
        if 'rule/charter' not in ch.state or 'sealed' in ch.state: return s
        s.after()
        def admit():
            moved=False
            for lo,hi in s.cells:
                k=model.finite(lo,hi); cap=k if k is not None else s.N
                while len(made[(lo,hi)])<cap:                                   # as many as it can, then confirm
                    nm=lo+'\0'*len(made[(lo,hi)])
                    if nm in s.b.ch().live or not s.step(lambda b,nm=nm: [('seat/'+nm,None,('seat','k'+nm,s.allacts))],s.C): break
                    made[(lo,hi)].append(nm); s.C.add(nm); moved=True
                    if len(made[(lo,hi)])==1: s.firsts.add(nm)
                    s.after()
            return moved
        def confirm():
            moved=False
            if s.confirm=='none': return False
            tried=set()
            for nm in sorted(s.b.ch().live):
                ch=s.b.ch()
                if nm not in ch.live or 'root/'+nm in ch.state: continue
                cell_=next((c for c in made if nm in made[c]),None); mine=cell_ is not None
                if s.confirm=='mine' and not mine or s.confirm=='own' and nm not in s.C: continue
                if cell_ is not None and cell_ in tried: continue                # seats it admitted in one cell are alike
                if not s.step(lambda b,nm=nm: [('root/'+nm,None,('root',))],s.C):
                    if mine: tried.add(cell_)
                else:
                    moved=True; s.after(); s.met.add('silent' if nm not in s.C else 'own' if not mine else 'mine')
                    if mine and model.finite(*cell_) is None and sum(1 for x in made[cell_] if 'root/'+x in s.b.ch().state)>=2: s.grew=True
            return moved
        def rotate():
            moved=False
            for nm in sorted(s.b.ch().live):
                if nm in s.rot or any(nm in v for v in made.values()): continue
                if s.step(lambda b,nm=nm: [('seat/'+nm,b.ch().state['seat/'+nm],('seat','k'+nm+'-K',s.allacts))],s.C):
                    s.rot.add(nm); s.C.add(nm); moved=True; s.after(); s.met.add('rotate')
            return moved
        order=(rotate,admit,confirm) if s.first=='rotate' else (admit,confirm,rotate)
        for _ in range(rounds):
            if s.took and s.grew: return s
            moved=False
            for f in order: moved=f() or moved
            if not moved: break
        return s
def fork_book(b):
    """A copy of a replay book that events can be added to without touching b."""
    c=type(b).__new__(type(b)); c.__dict__.update(b.__dict__); c.m=model.fork(b.m); c.last=dict(b.last)
    if 'vouched' in b.__dict__: c.vouched=set(b.vouched)
    return c
def closure_truth(recipe,K,cells,N=3):
    """Whether K grows and whether it takes the charter, by any of the replay's orders: citing everything or, where a
    share-of is read and some vouch may be left out, only what it must; admissions sponsored by every voice of K or by
    one; rotations taken after admissions or before them; confirming any seat, K's own, only those it admitted, or
    none; with N roots in a cell of unlimited names. Orders a run shows can't differ are skipped."""
    b=build(recipe,V.Model); ch=b.ch(); g=t=False
    share='rule/charter' in ch.state and has_share(ch.state['rule/charter'][1])
    met=set()
    for cite in ((False,True) if share and droppable(b) else (False,)):
        for spons in ('all','single'):
            if spons=='single' and 'admit' not in met: continue
            for first in ('admit','rotate'):
                if first=='rotate' and 'rotate' not in met: continue
                for conf in ('all','own','mine','none'):
                    if conf=='own' and 'silent' not in met: continue
                    if t and (g or conf=='none'): continue
                    a=Closure(recipe,K,cells,N=N,confirm=conf,cite=cite,first=first,spons=spons).run(); g=g or a.grew; t=t or a.took; met|=a.met
    return g,t
# ---- the report against the oracle
GK=int(os.environ.get('GK','4'))                                               # worlds of up to GK live voices have every coalition's growth and stall replayed
def check_report(recipe,limit=model.LIMIT,St=None,bad=None,growth=True,rng=None):
    """The report of a recipe's world against the oracle. Returns the report."""
    St=St or (lambda k,n=1: None); bad=bad or (lambda k: None)
    rb=build(recipe,model.Model); rm=rb.m; R=rb.R(); rep=model.Report(rm,R,limit); out=rep.report(); nm=names_of(rm,R)
    N=lambda ids: {nm[i] for i in ids}
    cells=[]; claim={}
    for X,_,_,cs,_,_ in out[0]:
        for lo,hi,d in cs:
            if d is None: continue
            names=[lo]+[x for x in rep.breaks(X) if lo<x and (hi is None or x<hi)][:3]
            if rng is not None:
                y=lo+rng.choice(['a','~','\x01'])
                if hi is None or y<hi: names.append(y)
            for x in names: cells.append((X,x)); claim[(X,x)]=d
    nonecells=[c for c in cells if any(t[0]=='none' for x in rep.veto_changes(*c) for t in x.leaves)]   # a none can bind it, bundled names included
    res,live,vt=oracle(recipe,cells,vetoes=nonecells)
    signed=set(live)-N(out[2])
    if N(out[1])!=set(live): bad('the voices differ')
    for c in cells:
        d=claim[c]; few,needs,alone,ok=truth(res[c],live); St('decisions checked')
        f=d[0]; uns=N(d[10])
        if f is None:
            St('fewest never')
            if few is not None: bad('a decision called never that %d voices carry out'%few); St('never wrong at %s %r'%c)
        elif few is None:
            if f[1] is not None: bad('a decision some voices carry out by the report that none do'); St('carried wrongly at %s %r: %s'%(c[0],c[1],f))
            else: St('fewest a range with no upper end, never')
        else:
            if not f[0]<=few or (f[1] is not None and few>f[1]): bad('the fewest outside its range'); St('range wrong at %s %r: %s against %d'%(c[0],c[1],f,few))
            if f[0]==f[1]: St('fewest known')
            else: St('fewest a range')
        rn=N(d[2])
        if few is None: needs=set(live)                                          # nobody carries it out: without any voice it can't be, so any voice listed holds
        if not rn<=needs or not (needs-rn)<=uns and few is not None: bad('needs differ'); St('needs differ at %s %r: %s unsure %s against %s'%(c[0],c[1],sorted(rn),sorted(uns),sorted(needs)))
        if uns: St('decisions with an unsure voice')
        ra=N(d[3])
        if not ra<=alone or not (alone-ra)<=uns: bad('alone differs'); St('alone differs at %s %r: %s unsure %s against %s'%(c[0],c[1],sorted(ra),sorted(uns),sorted(alone)))
        if few is not None and d[4] is not None and d[4]!=ok(signed): bad('whether the voices that signed can differs')
        if few is not None and d[4] is None: St('signed unsure')
    for c in cells:
        tv=term_truth(recipe,*c)
        if tv is None: continue
        if tv!=claim[c][1]: bad('a term differs'); St('terms differ at %s %r: %s against %s'%(c[0],c[1],claim[c][1],tv))
        St('terms checked',len(tv))
    for c in cells:
        if c not in nonecells:
            if claim[c][5]: bad('a veto of a decision no none binds')
        elif c in vt['opened']:
            St('veto lists checked'); rv=N(claim[c][5]); uns=N(claim[c][10])
            if not rv<=vt[c] or not (vt[c]-rv)<=uns: bad('vetoes differ'); St('vetoes differ at %s %r: %s against %s'%(c[0],c[1],sorted(rv),sorted(vt[c])))
    # stall: who alone can, and the fewest
    for X,_,sf,cs,_,_ in out[0]:
        if X=='charter':
            if sf is not None: bad('the charter stalled')
            continue
        al={v for v in live if stalls(recipe,X,{v})}
        for lo,hi,d in cs:
            if d is None: continue
            chg=model.Change(rep.w,X,(lo,))
            want=al if chg.met else set(); rs=N(d[7])
            St('stall lists checked')
            if not rs<=want or not (want-rs)<=N(d[10]): bad('stall differs'); St('stall differs at %s %r: %s against %s'%(X,lo,sorted(rs),sorted(want)))
        if len(live)<=GK:
            stops=any(truth(res[c],live)[0] is not None for c in cells if c[0]==X and model.Change(rep.w,X,(c[1],)).met)   # a stall stops a decision some coalition carries out
            sz=[len(K) for K in subsets(live) if K and stalls(recipe,X,K)] if stops or sf is not None else []; few=min(sz) if sz else None
            St('stall fewests checked')
            if stops and (sf is None)!=(few is None) or few is not None and sf is not None and not(sf[0]<=few and (sf[1] is None or few<=sf[1])) or sf is not None and sf[1] is not None and few is None: bad('the stall fewest differs'); St('stall fewest %s against %s'%(sf,few))
            if sf is not None and not stops: St('stall fewests where the record already stalls')
    check_witnesses(recipe,out,St,bad)
    # growth and capture, replayed
    if growth:
        gr=out[4]; cs=rep.growth_cells(); uns=N(gr[4])
        Ks=list(subsets(live))[1:] if len(live)<=GK else [frozenset([v]) for v in live]
        tr={}
        for K in Ks:                                                            # what a part of K does, K does: its other voices stay silent
            sub=[tr[J] for J in tr if J<K]; g0=any(x[0] for x in sub); t0=any(x[1] for x in sub)
            tr[K]=(True,True) if g0 and t0 else (lambda x: (x[0] or g0,x[1] or t0))(closure_truth(recipe,K,cs))
        def deeper(K):                                                          # where the report says K can and 3 roots weren't enough: 8
            if not all(tr[K]): tr[K]=(lambda x: (x[0] or tr[K][0],x[1] or tr[K][1]))(closure_truth(recipe,K,cs,N=8)); St('replays with 8 roots')
        for v in live:
            S0=frozenset([v])
            if S0 in tr and ((v in N(gr[1]) and not tr[S0][0]) or (v in N(gr[3]) and not tr[S0][1])): deeper(S0)
        if len(live)<=GK:
            for i in (0,2):
                f=gr[i]
                if f is not None and f[1] is not None and not any(tr[K][i//2] for K in Ks if len(K)<=f[1]):
                    for K in Ks:
                        if len(K)<=f[1]: deeper(K)
        ga={v for v in live if tr[frozenset([v])][0]}; ta={v for v in live if tr[frozenset([v])][1]}
        St('growth checked')
        for name,mine,true in (('grow',N(gr[1]),ga),('take',N(gr[3]),ta)):
            if not mine<=true: bad('who alone can %s: the report says one can that the replay finds can\'t'%name); St('%s alone: report %s, replay %s'%(name,sorted(mine),sorted(true)))
            if not (true-mine)<=uns: bad('who alone can %s: the replay finds one the report rules out'%name); St('%s alone: report %s unsure %s, replay %s'%(name,sorted(mine),sorted(uns),sorted(true)))
        if len(live)<=GK:
            for i,name in ((0,'grow'),(2,'take')):
                sz=[len(K) for K in Ks if tr[K][i//2]]; few=min(sz) if sz else None; f=gr[i]
                St('%s fewest checked'%name)
                if f is None:
                    if few is not None: bad('the fewest who can %s: the report says never, the replay %d'%(name,few)); St('%s never wrong: %d'%(name,few))
                else:
                    if few is not None and few<f[0]: bad('the fewest who can %s: below the report\'s range'%name); St('%s fewest %s against %d'%(name,f,few))
                    if f[1] is not None and (few is None or few>f[1]): bad('the fewest who can %s: the replay finds none within the report\'s range'%name); St('%s fewest %s, replay %s'%(name,f,few))
                    if f[0]==f[1]: St('%s fewest known'%name)
    return out
# ---- witnesses, replayed by their moves alone (strength section 9)
def every_act(b):
    """The actions a seat the coalition admits or rotates into its key holds: the kernel's, every seat's, and a pass of
    every kind the charter's obligations name."""
    st=b.ch().state; out=set(EVERY)
    for k,v in st.items():
        if k.startswith('seat/'): out|=set(v[2])
        if k.startswith('oblige/'): out|={'evidence/'+x for x in D(v[1])['kinds']}
    return tuple(sorted(out))
def replay_steps(recipe,X,n,steps,land=False,coal=None,kind='decision'):
    """A witness's steps, each made of its moves alone on a fresh verdicts book, trusting nothing of the model but the
    seat names its voice ids stand for and the charter blocks its ids name: each step a change of its own name (of n where
    it names none) on commons X, with any content, opened for its maker's block, judged under the charter its block move
    names or else the one in force; or, with land, a step of growth on the charter, landed, its contents a seat with every
    action, a root, or a rule that holds where the old one does. kind: 'decision'; 'grow' or 'take', a growth witness,
    which must then have grown (two or more seats it admitted in one cell of unlimited names, each a root) or changed the
    charter's rule; 'stall', whose obligation must then bind a later proposal no voice outside its coalition can clear.
    Every actor must be of the coalition, a seat an earlier step of the witness admitted, or a voice whose seat an earlier
    step rotated into its keys. Gives whether every move took, each block opened or landed, and the claim holds."""
    b=build(recipe,V.Model); rb=build(recipe,model.Model); nm=names_of(rb.m,rb.R()); acts=every_act(b)
    pts={}; ex=set(); Iq=model.ids_of(rb.m)                                    # a branched key chains on from section 4's point: its clean tip of lowest id
    for u in set(b.ch().live.values()):
        js=[j for j,e in enumerate(b.m.E) if e is not None and e.under==u]
        q=[b.m.E[j].seq for j in js]
        if len(q)!=len(set(q)):
            pt,tips=model.points_of(rb.m,js,Iq)
            if pt is not None: pts[u]=pt
            ex|=set(tips)-{pt}
    b.choose(pts); b.extra=ex
    cid={rb.m.ids[j]:j for j in model.bits(rb.R()) if j in rb.m.blocks}; cid[rb.m.lid]=model.G   # a charter block's id, to its event
    who=lambda r: r[0] if isinstance(r,tuple) else nm[r]
    seat=lambda r: b.ch().live[who(r)]
    may=set(coal or ()); live0=set(b.ch().live); admitted=set(); trap=None
    full=lambda: b.m.chain(b.R(),X,b.ch())[0]
    for k,(name,mv) in enumerate(steps):
        if coal is not None and any(not isinstance(x[1],tuple) and x[1] not in may for x in mv): return False   # an actor from outside
        if any(isinstance(x[1],tuple) and x[1][0] not in admitted for x in mv): return False          # a seat it didn't admit
        last=mv[-1]; Xs=X
        if last[0]==7 and len(last)>3 and last[3] not in cid: return False
        b.X=Xs; b.cite=None if last[0]!=7 or last[2]==0 else {who(r) for r in last[2]}
        b.upto=cid[last[3]] if last[0]==7 and len(last)>3 else None
        snap=(dict(b.last),len(b.m.E),dict(getattr(b,'tipsel',{})),set(getattr(b,'extra',())))   # an older charter's points last only for its step
        if b.upto is not None:                                                    # section 4's point under an older charter
            pts={}; ex=set()
            for u in set(b.ch().live.values()):
                js=[j for j,e in enumerate(b.m.E) if e is not None and e.under==u and b.allowed(j)]
                if js:
                    pt,tips=model.points_of(b.m,js,lambda j: Iq(j) if j<len(rb.m.E) and rb.m.E[j] is not None else str(j))
                    if pt is not None: pts[u]=pt
                    ex|=set(tips)-{pt}
                else: b.last.pop(u,None)
            b.choose(pts); b.extra=ex
        chain=full() if Xs!='charter' else None
        p=None; rul={}
        for x in mv:
            ch=b.ch(); st=ch.state
            if x[0]==0: ok=b.put(seat(x[1]),'vouch',dict(seat=seat(x[2])))
            elif x[0]==9:
                if Xs=='charter' or not 0<x[2]<len(chain): return False
                body=dict(b.m.body[chain[x[2]]]); body['proposal']=None; ok=b.put(seat(x[1]),'block',body)
            elif x[0]==1:
                main=n if name is None else name
                cur=(lambda y: st.get(y)) if Xs=='charter' else (lambda y,M=b.m.manifest(b.m.chain(b.R(),Xs,ch)[0][-1]): M.get(y))
                def new(y):
                    c=cur(y)
                    if not land and y==main: return value(y,c) if y!='kernel' else ('kernel',[v for v in b.m.kernels if ('kernel',v)!=c and v!=b.m.kv(ch)][0])
                    if y.startswith('seat/'):
                        if c is None: return ('seat','k%s-c%d'%(y[5:],len(b.m.E)),acts)
                        return ('seat','k%s-c%d'%(y[5:],len(b.m.E)),acts if y==main else c[2])
                    if y.startswith('root/'): return ('root',) if c is None else None
                    if y=='rule/charter': return ('rule',('any',c[1]))
                    return value(y,c)
                change=sorted((y,cur(y),new(y)) for y in (main,)+tuple(x[2]))
                obl=tuple(ob(Xs,'',None,(kd,),t=1,standing=True) for kd in x[3])
                if obl: trap=obl[0]
                ok=p=b.propose(seat(x[1]),change,X=Xs,**({'obliges':obl} if obl else {}))
            elif x[0]==2: ok=rul[(x[1],x[2])]=b.say(seat(x[1]),p,x[2])
            elif x[0]==3: ok=b.say(seat(x[1]),rul[(x[2],x[3])],'set-aside')
            elif x[0]==4: ok=b.say(seat(x[1]),p,'waive',ob=x[2])
            elif x[0]==5:
                d=[d for d in b.m.obligations(p,b.judged()|b.m.reach[p],b.m.line(b.judged()|b.m.reach[p])).values() if oid(d)==x[2]]
                ok=d and b.evidence(seat(x[1]),d[0],'pass',p,kind=x[3])
            elif x[0]==6: ok=b.verdict(seat(x[1]),p)
            elif x[0]==7:
                if not land and kind!='stall':
                    m=b.m; last_={}
                    for i,e in enumerate(m.E):
                        if e is not None: last_[e.under]=i
                    u=seat(x[1]); R=b.judged()|m.reach[p]|(m.reach[last_[u]] if u in last_ else 0); c=m.line(R)   # its block reaches its own chain
                    if Xs!='charter' and forked(m,u): return False
                    ok=c is not None and (b.upto is None or c.at==b.upto) and m.judge1(p,R,c,None,False,(m.vo(u),False))['open'] is True
                else:
                    ok=b.land(seat(x[1]),p,X=Xs)
                    if ok is not None and kind=='stall' and b.status(ok)!='matched': ok=None
            elif x[0]==8: ok=b.put(seat(x[1]),'obligation',{'def':ob(Xs,'',None,(x[2],),t=1,standing=True),'target':None}); trap=ob(Xs,'',None,(x[2],),t=1,standing=True)
            else: ok=None
            if ok is None or ok is False: return False
        if b.upto is not None:
            b.last=snap[0]; b.tipsel=snap[2]; b.extra=snap[3]
            for i in range(snap[1],len(b.m.E)):
                if b.m.E[i] is not None: b.last[b.m.E[i].under]=i
        b.cite=None; b.upto=None
        if land and name.startswith('seat/') and name[5:] in live0:
            may|={i for i,x in nm.items() if x==name[5:]}                          # a seat it rotated into its keys acts as its own
        if land and name.startswith('seat/') and name[5:] not in live0:
            admitted|={name[5:]}|{y[5:] for y in mv[[x[0] for x in mv].index(1)][2] if y.startswith('seat/') and y[5:] not in live0}
    if kind=='take': return steps[-1][0]=='rule/charter'
    if kind=='grow':
        rep=model.Report(rb.m,rb.R()); st=b.ch().state
        return any(model.finite(lo,hi) is None and sum(1 for a in admitted if (a==lo or a.startswith(lo) and set(a[len(lo):])=={'\0'}) and 'root/'+a in st)>=2 for lo,hi in rep.growth_cells())
    if kind=='stall':
        rep=model.Report(rb.m,rb.R()); targets=[lo for lo in rep.breaks(X) if model.Change(rep.w,X,(lo,)).met]
        K={who(r) for r in coal or ()}
        return trap is not None and bool(targets) and bound(b,X,targets,K,trap)
    return True
def check_witnesses(recipe,out,St,bad):
    """Every witness of the report replayed by its moves, a growth witness shown to grow or take the charter as it claims
    and a stall witness to bind; and every value `can` gives backed by one whose voices that act are in the coalition the
    value speaks of."""
    ids=lambda w: set(w[0])
    stallish=lambda w: w[1][0][0] is not None or any(x[0]==8 for x in w[1][0][1])
    for X,_,sf,cs,sw,_ in out[0]:
        for lo,hi,d in cs:
            if d is None: continue
            for w in d[11]:
                St('witnesses replayed')
                if stallish(w): St('stall witnesses replayed')
                if any(x[0]==7 and len(x)>3 for st_ in w[1] for x in st_[1]): St('witnesses judged under an older charter')
                if any(x[0]==9 for st_ in w[1] for x in st_[1]): St('witnesses that report a block again')
                if not replay_steps(recipe,X,lo,w[1],coal=w[0],kind='stall' if stallish(w) else 'decision'): bad('a witness fails to replay'); St('witness fails at %s %r'%(X,lo))
            L=set(out[1]); W=[w for w in d[11] if not stallish(w)]
            back=lambda S: any(ids(w)<=set(S) for w in W)
            if d[0] is not None and d[0][1] is not None and not any(len(ids(w))<=d[0][1] for w in W): bad('a fewest without a witness')
            for v in d[3]:
                if not back({v}): bad('an alone voice without a witness')
            if d[0] is not None:
                for v in L-set(d[2])-set(d[10]):
                    if not back(L-{v}): bad('a voice not needed without a witness')
            for v in d[7]:
                if not any(ids(w)<={v} for w in d[11] if stallish(w)): bad('a stall voice without a witness')
        for w in sw:
            St('witnesses replayed'); St('stall witnesses replayed')
            if not replay_steps(recipe,X,None,w[1],coal=w[0],kind='stall'): bad('a stall witness fails to replay')
        if sf is not None and sf[1] is not None and not sw: bad('a stall fewest without a witness')
    gr=out[4]
    takes=lambda w: w[1][-1][0]=='rule/charter'
    for w in gr[6]:
        St('witnesses replayed'); St('growth witnesses replayed')
        if not replay_steps(recipe,'charter',None,w[1],True,coal=w[0],kind='take' if takes(w) else 'grow'): bad('a growth witness fails to replay'); St('growth witness fails')
    for i in (0,2):
        if gr[i] is not None and gr[i][1] is not None and not any(len(ids(w))<=gr[i][1] and takes(w)==(i==2) for w in gr[6]): bad('a growth fewest without a witness')
    for i in (1,3):
        for v in gr[i]:
            if not any(ids(w)<={v} and takes(w)==(i==3) for w in gr[6]): bad('a voice alone in growth without a witness')
# ---- scenarios
def rep_of(r,limit=model.LIMIT):
    b=build(r,model.Model); return b,model.Report(b.m,b.R(),limit).report()
cell=model.cell_of
class Failed(Exception): pass
def scenarios(oracle=True,stop=False):
    """The named scenarios; without the oracle, only each one's own values. stop: raise Failed at the first that fails."""
    out=[]
    def ok(name,v):
        out.append((name,bool(v)))
        if stop and not v: raise Failed(name)
    def checked(name,r,**kw):
        if not oracle: return
        if os.environ.get('ONLY_SCEN') and name.split()[0] not in os.environ['ONLY_SCEN'].split(','): return   # the oracle on these alone
        fails=[]; st={}; t0=time.time()
        check_report(r,bad=fails.append,St=lambda k,n=1: st.__setitem__(k,st.get(k,0)+n),**kw); ok(name+': the oracle agrees',not fails)
        if os.environ.get('SLOW') and time.time()-t0>float(os.environ['SLOW']): print('   %s took %.0fs'%(name,time.time()-t0),flush=True)
        if fails: print('   ',name,fails[:3],[k for k in st if 'differ' in k or 'wrong' in k or 'against' in k or 'replay' in k][:4])
    I=lambda b,n: model.ids_of(b.m)(b.m.vo(b.ch().live[n]))
    Is=lambda b,*ns: tuple(sorted(I(b,n) for n in ns))
    sen=lambda rep: [x for x,_ in model.sentences(rep)]
    ch_of=lambda rep: dict((X,c) for X,_,_,c,_,_ in rep[0])['charter']
    alld=lambda rep: [d for _,_,_,cs,_,_ in rep[0] for _,_,d in cs if d is not None]
    four={'s%d'%i:EVERY for i in range(4)}
    # A316 solo: one seat decides everything, alone, and is needed everywhere
    r=recipe(genesis({'me':EVERY},{'charter':('by','me','approve'),'main':('by','me','approve')}))
    b,rep=rep_of(r); me=I(b,'me'); s_=sen(rep)
    ok('A316 solo: fewest 1 everywhere, needed everywhere',all(d[0]==(1,1) and d[2]==(me,) and d[3]==(me,) for d in alld(rep)))
    ok('A316 solo: the four sentences',"If this voice's key is lost, nothing can change." in s_ and 'Any one seat can admit unlimited voices and then decide anything.' in s_
       and 'One seat alone can amend every clause.' in s_ and 'One seat can set aside any evidence or veto.' in s_)
    ok('A316 solo: equal neighbors merge, eleven charter cells, five null by name',[(lo,d is None) for lo,_,d in ch_of(rep)]==[('',False),('commons/charter',True),('commons/charter\0',False),('commons/main',True),('commons/main\0',False),('ended/',True),('ended0',False),('root/',True),('root/me',False),('root/me\0',True),('root0',False)])
    checked('A316',r)
    # A317 council: three of four, and each may veto its own seat's change
    rule=('all',('count','approve',('s','t'),3,()),('changes','seat/','seat0',('none','veto','subjects',())))
    r=recipe(genesis(four,{'charter':rule,'main':('count','approve',('s','t'),3,())}))
    b,rep=rep_of(r); d=cell(rep,'charter','seat/s1'); d2=cell(rep,'charter','note')
    ok('A317 council: three of four, nobody needed',d2[0]==(3,3) and d2[2]==() and d2[5]==())
    ok('A317 council: a seat vetoes a change of its own entry, only',d[0]==(3,3) and d[5]==(I(b,'s1'),) and d[1]==((0,3),(3,0)))
    ok('A317 council: rotation takes the charter with three, as one change does',rep[4][2]==(3,3))
    checked('A317',r)
    # A318 open door: every seat a root, any one admits and confirms anyone
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':C2}))
    b,rep=rep_of(r); gr=rep[4]
    ok('A318 open door: any one seat can admit unlimited voices and then decide anything',gr[0]==(1,1) and gr[2]==(1,1) and len(gr[3])==3 and 'Any one seat can admit unlimited voices and then decide anything.' in sen(rep))
    ok('A318 open door: two seats decide main',cell(rep,'main','a')[0]==(2,2))
    checked('A318',r)
    # A319 one seat admits and rotates, two confirm: rotating s1, a root, into a key s0 holds, s0 alone confirms
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':('all',('changes','seat/','seat0',C1),('changes','','seat/',C2),('changes','seat0',None,C2)),'main':C2},roots=['s0','s1']))
    b,rep=rep_of(r); gr=rep[4]
    ok('A319 one change: admission 1, confirmation 2; capture: one seat grows, by rotating a root first',cell(rep,'charter','seat/x')[0]==(1,1) and cell(rep,'charter','root/s2')[0]==(2,2) and gr[0]==(1,1))
    checked('A319',r)
    # A320 forbidden rulings: s1 may approve but its approval is also a veto, and nobody can set it aside
    r=recipe(genesis({'s0':NOSA,'s1':NOSA,'s2':NOSA},{'charter':C1,'main':('all',C2,('none','approve',('s1','s2'),()))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A320 a none of the counted action: s1 never counts, s0 and s2 both needed',d[0]==(2,2) and set(d[2])=={I(b,'s0'),I(b,'s2')} and d[5]==(I(b,'s1'),))
    checked('A320',r)
    # A321 share-of with a silent founder: the electorate holds it, so the voices that signed can't
    def f321(b):
        for n in ('s0','s1'): b.put(b.ch().live[n],'vouch',dict(seat=b.ch().live['s2']))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':('share','approve',ALL,3,3,())}),f321)
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok("A321 unanimous share-of: three, the silent founder named, the signed can't",d[0]==(3,3) and rep[2]==(I(b,'s2'),) and d[4] is False and I(b,'s2') in d[2])
    r2=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('share','approve',ALL,2,3,())}))
    ok('A321 and two thirds of two seats: its floor 2, rounded up, and fewest 2',cell(rep_of(r2)[1],'main','a')[:2]==((2,2),((1,2),)))
    checked('A321',r)
    # A322 apart: an author and its sponsors set apart cut what counts through them
    def f322(b): b.charter(b.ch().live['s0'],[('seat/n0',None,('seat','kn0',EVERY))],{'s0'})
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('all',('met',),('count','approve',ALL,1,('author','sponsors')))},roots=['s0']),f322)
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A322 sponsors apart: s1 counts for nothing and must propose; s0 lends n0 its path without acting',d[0]==(2,2) and d[2]==(I(b,'s1'),) and d[1]==((0,1),))
    checked('A322',r)
    # A323 certified: two judges besides the maker, and the maker is one of the coalition
    r=recipe(genesis({'s0':EVERY,'s1':NO('order'),'s2':NO('order'),'s3':NO('order','verdict')},{'charter':C1,'main':cert(2,('met',))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A323 certified: the only orderer makes the block and is apart, so two others judge: fewest 3',d[0]==(3,3) and d[9]==((2,Is(b,'s0','s1','s2')),) and d[2]==Is(b,'s0','s1','s2') and d[1]==((5,2),))
    checked('A323',r)
    # A324 an obligation only a waiver can clear
    Tm=ob('main','',None,('test',),t=3)
    r=recipe(genesis({'s0':EVERY,'s1':NO('waive'),'s2':NO('waive')},{'charter':C1,'main':('met',)},[Tm],roots=['s0']))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A324 at-least 3 with one root: only s0 waiving clears it',d[0]==(1,1) and d[1]==((4,1),) and d[8][0][1]==(I(b,'s0'),) and d[2]==(I(b,'s0'),))
    ok('A324 a fail refutes only from a voice that could count: s0 alone',d[8][0][2]==(I(b,'s0'),))
    checked('A324',r)
    # A325 stall: main reads met; s0 holds oblige; s1 can neither oblige, propose nor waive
    r=recipe(genesis({'s0':EVERY,'s1':NO('oblige','propose','waive')},{'charter':C1,'main':('all',('met',),C1)}))
    b,rep=rep_of(r)
    ok('A325 stall: s0 can stall main, nobody the charter',cell(rep,'main','a')[7]==(I(b,'s0'),) and cell(rep,'charter','note')[7]==() and rep[0][1][2]==(1,1) and rep[0][0][2] is None)
    checked('A325',r)
    # A326 a range, not a guess
    r=recipe(genesis(four,{'charter':C1,'main':('all',('count','approve',('s0','s2'),2,()),('count','approve',('s2','s4'),2,()))}))
    got={lim:cell(rep_of(r,limit=lim)[1],'main','a')[0] for lim in (1,6,10,model.LIMIT)}
    ok('A326 the search within its limit: [2, 4] with 1 set, [3, 4] with 6, exact with 10 or more',got=={1:(2,4),6:(3,4),10:(4,4),model.LIMIT:(4,4)})
    checked('A326',r,limit=1,growth=False); checked('A326 at 6',r,limit=6,growth=False)
    # A343 the floor is the text's
    r=recipe(genesis(four,{'charter':C1,'main':('all',('count','approve',ALL,3,()),('by','s0','approve'))}))
    r2=recipe(genesis(four,{'charter':C1,'main':cert(3,C1)}))
    ok('A343 with a limit of 1 set: floors 3 and 3, the first exact, the second [3, 4] since the maker is apart',cell(rep_of(r,limit=1)[1],'main','a')[0]==(3,3) and cell(rep_of(r2,limit=1)[1],'main','a')[0]==(3,4))
    checked('A343',r,limit=1,growth=False); checked('A343 certified',r2,limit=1,growth=False)
    # A344 a voice that can only waive is a candidate
    T3=ob('main','',None,('test',),t=3)
    r=recipe(genesis({'s0':NO('waive'),'w':['waive']},{'charter':C1,'main':('met',)},[T3]))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A344 fewest 2: s0 proposes, w waives, and both are needed',d[0]==(2,2) and d[2]==Is(b,'s0','w') and d[8][0][1]==(I(b,'w'),))
    checked('A344',r)
    # A345 a voice that can only give a pass is a candidate too
    r=recipe(genesis({'s0':NO('waive'),'e':['evidence/test']},{'charter':C1,'main':('met',)},[ob('main','',None,('test',),t=2)]))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A345 fewest 2: s0 proposes and passes, e passes, both needed',d[0]==(2,2) and d[2]==Is(b,'s0','e'))
    checked('A345',r)
    # A346 an obligation's region cuts cells
    r=recipe(genesis({'s0':NO('waive'),'s1':NO('waive')},{'charter':C1,'main':('met',)},[ob('main','m',None,('test',),t=3)]))
    b,rep=rep_of(r)
    ok('A346 below m, one; from m, never',cell(rep,'main','a')[0]==(1,1) and cell(rep,'main','x')[0] is None)
    checked('A346',r)
    # A347 an admitted seat counts through those who admitted it
    N1=('count','approve',('n','o'),1,())
    r=recipe(genesis({'s0':EVERY},{'charter':('all',('changes','root/','root0',N1),('changes','','root/',C1),('changes','root0',None,C1)),'main':C1}))
    b,rep=rep_of(r); gr=rep[4]
    ok('A347 s0 alone grows, the seat it admits confirming itself through s0',gr[0]==(1,1) and gr[1]==(I(b,'s0'),) and cell(rep,'charter','root/s0')[0] is None)
    checked('A347',r)
    # A336 the upper end is the text's
    r=recipe(genesis({'a':EVERY,'b':EVERY,'c':EVERY},{'charter':C1,'main':('any',('all',('by','a','approve'),('by','b','approve')),('by','c','approve'))}))
    b,rep=rep_of(r,limit=1); ids={n:I(b,n) for n in 'abc'}; left={'a','b','c'}
    works=lambda T: 'c' in T or {'a','b'}<=T
    for v in sorted(left,key=ids.get):
        if works(left-{v}): left=left-{v}
    ok('A336 with no room to search, [1, the size the removal in rising order of id leaves]',cell(rep,'main','x')[0]==(1,len(left)))
    checked('A336',r,limit=1,growth=False)
    # A327 never
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('by','gone','approve')}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A327 by a vacant name: never, its term null; the charter cuts its name',d[0] is None and d[1]==((2,None),) and d[2]==() and cell(rep,'charter','seat/gone')[0]==(1,1) and 'seat/gone' in model.Report(b.m,b.R()).breaks('charter'))
    checked('A327',r)
    # A338 a certified term needs its own rule
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':cert(1,('count','approve',ALL,3,()))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A338 certified over a rule that cannot hold: never, its judges still named',d[0] is None and d[1]==((5,1),(0,None)))
    checked('A338',r)
    # A339 an obligation of at-least 2 that nobody can waive
    T2=ob('main','',None,('test',),t=2)
    r=recipe(genesis({'s0':NO('waive'),'s1':NO('waive'),'s2':NO('waive')},{'charter':C1,'main':('met',)},[T2]))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A339 two passes, no waiver: fewest 2, its term 2, nobody to waive',d[0]==(2,2) and d[1]==((4,2),) and d[8][0][1]==())
    checked('A339',r)
    # A340 a none with the author apart
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('all',C1,('none','approve',ALL,('author',)))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A340 the author approves its own: fewest 1, each alone',d[0]==(1,1) and len(d[3])==2 and d[5]==Is(b,'s0','s1'))
    checked('A340',r)
    r2=recipe(genesis({'s0':NOSA,'s1':NOSA},{'charter':C1,'main':('all',C1,('none','approve',ALL,('author',)))}))
    b2,rep2=rep_of(r2); d=cell(rep2,'main','a')
    ok('A340 and where nobody can set rulings aside, the author is still not forbidden its own approval',d[0]==(1,1) and len(d[3])==2)
    checked('A340 without set-asides',r2)
    # A341 the maker matters
    def f341(b): b.charter(b.ch().live['s0'],[('seat/n0',None,('seat','kn0',EVERY))],{'s0'})
    r=recipe(genesis({'s0':EVERY,'s3':NO('verdict')},{'charter':C1,'main':cert(1,('met',),('n','o'))}),f341)
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A341 with s3 the maker, n0 judges alone through s0: fewest 2, s3 and n0 needed, s0 not acting',d[0]==(2,2) and d[3]==() and d[2]==Is(b,'s3','n0'))
    checked('A341',r)
    # A342 vetoes
    r=recipe(genesis({'s0':EVERY,'s1':NO('propose')},{'charter':C1,'main':('all',('none','veto',ALL,('author',)),C1)}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A342 vetoes: s1, not s0, whose own proposals are the only ones',d[5]==(I(b,'s1'),))
    r2=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('all',('by','gone','approve'),('none','veto',ALL,()))}))
    b2,rep2=rep_of(r2)
    ok('A342 a decision nobody can carry out has no vetoes, and nobody unsure',cell(rep2,'main','a')[5]==() and cell(rep2,'main','a')[10]==())
    main=('all',('count','approve',('s0','s0'+chr(0)),1,('author',)),('none','veto',ALL,('author',)))
    r3=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':main})); b3,rep3=rep_of(r3); d=cell(rep3,'main','a')
    ok('A342 and where only s1 proposes so that it opens, s1, spared as the author, is neither a veto nor unsure',d[5]==(I(b3,'s0'),) and d[10]==())
    checked('A342',r); checked('A342 one proposer opens',r3)
    # A328 sealed
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C1},more={'sealed':('v',1)}))
    b,rep=rep_of(r)
    ok('A328 sealed: every charter cell null but ended/; nobody grows; the sentence',all((d is None)!=lo.startswith('ended/') for lo,hi,d in ch_of(rep)) and rep[4][0] is None and 'The charter is sealed: of its entries, only endings of keys can change.' in sen(rep)
       and cell(rep,'main','a')[0]==(1,1))
    checked('A328',r)
    # A329 changes cut cells; capture by rotation
    r=recipe(genesis(four,{'charter':('all',('changes','rule/','rule0',('count','approve',ALL,4,())),('changes','','rule/',C1),('changes','rule0',None,C1)),'main':C1}))
    b,rep=rep_of(r)
    ok('A329 entrenchment: rule/ cells need all four, notes one',cell(rep,'charter','rule/main')[0]==(4,4) and cell(rep,'charter','note')[0]==(1,1) and cell(rep,'charter','seat/x')[0]==(1,1))
    ok("A329: one seat rotates the other three into its keys, so one seat alone can amend every clause",'One seat alone can amend every clause.' in sen(rep) and rep[4][2]==(1,1))
    checked('A329',r)
    # A330 vouches count, and a coalition's own vouch is one of its moves
    def f330(b): b.put(b.ch().live['s1'],'vouch',dict(seat=b.ch().live['s2']))
    r0=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':C2},roots=['s0','s1']))
    r1=recipe(r0['g'],f330)
    _,a=rep_of(r0); _,c=rep_of(r1)
    ok('A330 the graph at the reach: a vouch is another path, and a root lends it',cell(a,'main','a')[0]==(2,2) and cell(c,'main','a')[0]==(2,2))
    r2=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':('count','approve',('s2','s3'),1,())},roots=['s0']))
    b2,a=rep_of(r2); ok('A330 a voice nobody sponsored and no root: two, with the root vouching for it',cell(a,'main','a')[0]==(2,2) and cell(a,'main','a')[2]==Is(b2,'s0','s2'))
    r3=recipe(r2['g'],lambda b: b.put(b.ch().live['s0'],'vouch',dict(seat=b.ch().live['s2'])))
    _,c=rep_of(r3); ok('A330 a root vouched for it: one',cell(c,'main','a')[0]==(1,1))
    checked('A330 unvouched',r2); checked('A330 vouched',r3)
    # A331 a point of failure that the rule doesn't name: the only orderer
    r=recipe(genesis({'s0':EVERY,'s1':NO('order'),'s2':NO('order')},{'charter':C1,'main':C1}))
    b,rep=rep_of(r)
    ok('A331 the only orderer is needed everywhere and alone everywhere',all(d[2]==(I(b,'s0'),) and d[3]==(I(b,'s0'),) and d[0]==(1,1) for d in alld(rep))
       and "If this voice's key is lost, nothing can change." in sen(rep))
    checked('A331',r)
    # A332 growth without control: live seats rotate only with both
    O=('all',('by','owner','approve'),('by','s1','approve'))
    r=recipe(genesis({'owner':EVERY,'s1':EVERY},{'charter':('all',('changes','root/','root0',C1),('changes','seat/','seat0',C1),('changes','seat/owner','seat/owner\0',O),('changes','seat/s1','seat/s1\0',O),('changes','','root/',O),('changes','root0','seat/',O),('changes','seat0',None,O)),'main':C1}))
    b,rep=rep_of(r); gr=rep[4]
    ok('A332 unlimited voices, and still not the charter alone: the rule names two seats',gr[0]==(1,1) and len(gr[1])==2 and gr[2]==(2,2) and gr[3]==() and cell(rep,'charter','rule/charter')[2]==Is(b,'owner','s1'))
    ok('A332: the first sentence without its end','Any one seat can admit unlimited voices.' in sen(rep))
    checked('A332',r)
    # A337 growth needs the admission too
    O=('by','owner','approve')
    r=recipe(genesis({'owner':EVERY,'s1':EVERY},{'charter':('all',('changes','seat/','seat0',O),('changes','root/','root0',C1),('changes','','root/',O),('changes','root0','seat/',O),('changes','seat0',None,O)),'main':C1}))
    b,rep=rep_of(r); gr=rep[4]
    ok('A337 only the owner admits: it alone grows, though anyone confirms',gr[0]==(1,1) and gr[1]==(I(b,'owner'),) and cell(rep,'charter','root/s1')[3]==Is(b,'owner','s1'))
    ok('A337: "One seat can admit unlimited voices and then decide anything", naming the owner',('One seat can admit unlimited voices and then decide anything.',(I(b,'owner'),)) in model.sentences(rep))
    checked('A337',r)
    # A333 a rotation
    def f333(b): b.charter(b.ch().live['s0'],[('seat/s1',b.ch().state['seat/s1'],('seat','k1b',EVERY))])
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C2}),f333)
    b,rep=rep_of(r)
    ok('A333 a rotated seat is one voice, named by the seat that began it',I(b,'s1')==model.ids_of(b.m)(S('s1')) and cell(rep,'main','a')[0]==(2,2))
    checked('A333',r)
    # A348 a sponsor is one whose ruling counted; nobody can set rulings aside
    N1=('count','approve',('n','o'),1,())
    r=recipe(genesis({'s0':NOSA,'s1':NOSA},{'charter':('all',('changes','seat/','seat0',('all',('by','s0','approve'),('none','approve',('s1','s2'),()))),('changes','seat/s1','seat/s1\0',('by','s1','approve')),('changes','root/','root0',N1),('changes','','root/',('by','s0','approve')),('changes','root0','seat/',('by','s0','approve')),('changes','seat0',None,('by','s0','approve'))),'main':C1},roots=['s1']))
    b,rep=rep_of(r)
    ok('A348 s0 can\'t grow alone: s1, the only root, sponsors nothing it was forbidden to approve, and nobody rotates s1',I(b,'s0') not in rep[4][1] and rep[4][0]!=(1,1))
    checked('A348',r)
    # A349 roots it admitted set aside their own approvals: a none no longer forbids them
    r=recipe(genesis({'s0':NOSA},{'charter':('all',('changes','rule/','rule0',('all',('count','approve',('n','o'),1,()),('none','approve',('n','o'),()))),('changes','','rule/',C1),('changes','rule0',None,C1)),'main':C1}))
    b,rep=rep_of(r); gr=rep[4]
    ok('A349 s0 holds no set-aside, grows alone, and takes the charter: the roots it admits set aside their own approvals',gr[0]==(1,1) and gr[2]==(1,1) and cell(rep,'charter','rule/charter')[0] is None)
    checked('A349',r)
    # A350 unanimity can't be outgrown, where live seats rotate only with every voice
    U=('share','approve',ALL,1,1,())
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('changes','rule/','rule0',U),('changes','seat/s0','seat/s0\0',U),('changes','seat/s1','seat/s1\0',U),('changes','','rule/',C1),('changes','rule0',None,C1)),'main':C1}))
    b,rep=rep_of(r); gr=rep[4]
    ok('A350 one seat grows; taking the charter takes both',gr[0]==(1,1) and gr[2]==(2,2))
    checked('A350',r)
    # A351 after growth a root it admitted waives
    Tr=ob('charter','rule/','rule0',('test',),t=3)
    nw=NO('waive','evidence/test')
    r=recipe(genesis({'s0':nw,'s1':EVERY,'s2':EVERY},{'charter':('all',('met',),C1),'main':C1},[Tr]))
    b,rep=rep_of(r); gr=rep[4]
    ok('A351 s0 needs a waiver for rule/charter, but takes the charter alone by growth',I(b,'s0') not in cell(rep,'charter','rule/charter')[3] and I(b,'s0') in gr[3])
    checked('A351',r)
    # A353 after growth one of the coalition may still propose
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('none','approve',ALL,('author',)),C1),'main':C1}))
    b,rep=rep_of(r); gr=rep[4]
    ok('A353 each seat alone takes the charter by growth',gr[2]==(1,1) and len(gr[3])==2)
    checked('A353',r)
    # A334 question 7
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C2}),lambda b: b.put(b.ch().live['s0'],'vouch',dict(seat=b.ch().live['s1'])))
    b=build(r,model.Model); m=b.m; anchors=[max(b.all())]
    pr=model.prove(m,anchors,('strength',)); ck=lambda P: model.Checker(m.lid).check(P)
    ok('A334 question 7 accepted, with the report computed again',ck(pr)==('accepted',pr[5]) and pr[5][2]==model.report(m,model.reach(m,anchors)))
    bad_=dict(pr); res=list(pr[5][2]); res[2]=(); bad_[5]=pr[5][:2]+(tuple(res),)+pr[5][3:]
    ok('A334 a report that leaves out a silent voice differs',ck(bad_)==('refused','differs'))
    q7=dict(pr); q7[4]=('strength','x')
    ok('A334 question 7 with anything after it is malformed',ck(q7)==('refused','malformed'))
    ok('A334 at genesis alone, too',ck(model.prove(m,[min(b.all())],('strength',)))[0]=='accepted')
    # A335 the report is computed under the version in force: a checker lacking it holds
    pr2=model.prove(m,anchors,('strength',))
    ok('A335 question 7 held by a checker lacking the version in force',model.Checker(m.lid,impl={9}).check(pr2)==('held',1) and model.Checker(m.lid,impl={1}).check(pr2)[0]=='accepted')
    # A352 the envelope is every answer's
    Tc=ob('charter','',None,('test',),t=3)
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('met',),C1),'main':C1},[Tc]),
             lambda b: b.charter(b.ch().live['s0'],[('note',None,('v',1))]))
    b2=build(r,model.Model); m2=b2.m; an2=[max(b2.all())]
    pr3=model.prove(m2,an2,('strength',)); pin=model.prove(m2,an2,('in',min(b2.all())))
    ok('A352 question 7 names the line and its marks as every answer does, and they are there',pr3[5][:2]+pr3[5][3:]==pin[5][:2]+pin[5][3:] and pr3[5][4]!=() and model.Checker(m2.lid).check(pr3)[0]=='accepted')
    out.extend(new_scenarios(ok,checked,I,Is,sen,ch_of,alld))
    return out
def new_scenarios(ok,checked,I,Is,sen,ch_of,alld):
    """A354 on: each world round 1 found, with the value replay shows."""
    vb=lambda r: build(r,V.Model)
    NEW=lambda n: ('seat','k'+n,EVERY)
    def lands(b,who,change,K): return b.charter(b.ch().live[who],change(b) if callable(change) else change,set(K)) is not None
    RC=lambda b,rule: [('rule/charter',b.ch().state['rule/charter'],('rule',rule))]
    # A354 a voice only rule/charter counts is a candidate of taking it: j0 only judges rule/ changes
    rule=('all',('changes','seat/j','seat/k',('by','j9','approve')),('changes','rule/','rule0',cert(1,C1,('j','k'))),
          ('changes','','rule/',C1),('changes','rule0','seat/j',C1),('changes','seat/k',None,C1))
    r=recipe(genesis({'s0':EVERY,'j0':('verdict',)},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); gr=rep[4]
    b2=vb(r); x=lands(b2,'s0',[('seat/n',None,NEW('n'))],{'s0'}) and lands(b2,'s0',[('root/n',None,('root',))],{'s0','n'}) and lands(b2,'s0',lambda b: RC(b,C1),{'s0','j0'})
    ok('A354 take the charter: two, s0 and the judge j0, as replayed',gr[2]==(2,2) and gr[3]==() and x)
    checked('A354',r)
    # A355 subjects grow with the seats a change names: s2 bundles its own rotation
    SUBJ=('count','approve','subjects',1,())
    rule=('all',('changes','seat/','seat0',SUBJ),('changes','','seat/',C1),('changes','seat0',None,C1))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); d=cell(rep,'charter','seat/s1'); d2=cell(rep,'charter','seat/x')
    b2=vb(r); ch=b2.ch()
    x=b2.charter(ch.live['s2'],[('seat/s1',ch.state['seat/s1'],('seat','kX',EVERY)),('seat/s2',ch.state['seat/s2'],('seat','k2b',EVERY))],{'s2'}) is not None
    ok('A355 a seat changes "only with its own approval", yet any seat alone rotates it or admits, bundling its own seat',d[0]==(1,1) and len(d[3])==3 and d[2]==() and d2[0]==(1,1) and len(d2[3])==3 and rep[4][0]==(1,1) and x)
    checked('A355',r)
    # A356 a coalition sets aside its own rulings a none would count
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':('all',C2,('none','approve',('s1','s2'),()))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    r2=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('all',C1,('none','approve',ALL,()))}))
    b2,rep2=rep_of(r2)
    def opens(r,acts):
        b=vb(r); ch=b.ch(); p=b.propose(ch.live['s0'],[('a',None,('v',1))]); made=[]
        for who,a,tg in acts: made.append(b.say(ch.live[who],p,a) if tg=='p' else b.say(ch.live[who],made[tg],a))
        return b.opens_by(p,{'s0','s1'})
    x=opens(r,[('s0','approve','p'),('s1','approve','p'),('s0','set-aside',1)]) and opens(r2,[('s0','approve','p'),('s0','set-aside',0)])
    ok('A356 with set-asides: A320\'s world needs nobody, and all[count 1, none(approve, *)] takes one',d[0]==(2,2) and d[2]==() and d[5]==(I(b,'s1'),) and cell(rep2,'main','a')[0]==(1,1) and x)
    checked('A356',r); checked('A356 every approval a veto',r2)
    # A357 a coalition vouches: w, which can only vouch, gives x a second path
    def f357(b): b.put(b.ch().live['a'],'vouch',dict(seat=b.ch().live['x']))
    r=recipe(genesis({'a':EVERY,'b':EVERY,'x':EVERY,'w':('vouch',)},{'charter':C2,'main':C2},roots=['a','b','w']),f357)
    b,rep=rep_of(r); d=cell(rep,'charter','rule/charter')
    r2=recipe(genesis({'a':EVERY,'x':EVERY,'w':('vouch',)},{'charter':C1,'main':C2},roots=['a','w']),f357)
    b2,rep2=rep_of(r2)
    b3=vb(r); ch=b3.ch(); b3.put(ch.live['w'],'vouch',dict(seat=ch.live['x'])); x=lands(b3,'a',lambda b: RC(b,C1),{'a','x'})
    ok('A357 nobody is needed, so no key is a point of failure; and three carry out what two can\'t',d[2]==() and not any("this voice's key" in s for s in sen(rep)) and cell(rep2,'main','a')[0]==(3,3) and I(b2,'w') in cell(rep2,'main','a')[2] and x)
    checked('A357',r); checked('A357 three',r2)
    # A358 growth is a closure: admit the seat a by names, or grow in turn
    O=('any',('by','n0','approve'),('share','approve',ALL,1,1,()))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('changes','rule/','rule0',O),('changes','','rule/',C1),('changes','rule0',None,C1)),'main':C1}))
    b,rep=rep_of(r)
    b2=vb(r); x=lands(b2,'s0',[('seat/n0',None,NEW('n0'))],{'s0'}) and lands(b2,'s0',lambda b: RC(b,('by','s0','approve')),{'s0','n0'})
    ok('A358 one seat admits the seat a by names, then takes the charter',rep[4][2]==(1,1) and I(b,'s0') in rep[4][3] and cell(rep,'charter','rule/charter')[0]==(2,2) and x)
    checked('A358',r)
    rule=('all',('changes','seat/a','seat/b',('by','s0','approve')),('changes','seat/b','seat/c',('count','approve',('a','b'),2,())),
          ('changes','root/','root0',('by','s0','approve')),('changes','rule/','rule0',('count','approve',('b','c'),1,())),
          ('changes','','root/',('by','s0','approve')),('changes','root0','rule/',('by','s0','approve')),
          ('changes','rule0','seat/a',('by','s0','approve')),('changes','seat/c',None,('by','s0','approve')))
    r=recipe(genesis({'s0':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); b2=vb(r); y=[]
    for n in ('a1','a2'):
        y.append(lands(b2,'s0',[('seat/'+n,None,NEW(n))],{'s0'})); y.append(lands(b2,'s0',[('root/'+n,None,('root',))],{'s0'}))
    y.append(lands(b2,'s0',[('seat/b1',None,NEW('b1'))],{'s0','a1','a2'})); y.append(lands(b2,'s0',lambda b: RC(b,('by','s0','approve')),{'s0','a1','a2','b1'}))
    ok('A358 growth in turn: two a-roots admit a b-seat, which changes the rule',rep[4][2]==(1,1) and all(y))
    checked('A358 in turn',r)
    # A359 a proposal's own standing obligation stalls its commons
    nw=NO('oblige','waive')
    main=('all',('changes','a','a\0',C1),('changes','b',None,('all',('met',),C1)))
    r=recipe(genesis({'s0':nw,'s1':nw},{'charter':C1,'main':main}))
    b,rep=rep_of(r)
    b2=vb(r); ch=b2.ch(); trap=ob('main','b',None,('nobody-holds-this',),t=1,standing=True)
    p=b2.propose(ch.live['s1'],[('a',None,('v',1))],obliges=(trap,)); b2.say(ch.live['s1'],p,'approve'); blk=b2.land(ch.live['s1'],p)
    q=b2.propose(ch.live['s0'],[('b',None,('v',1))]); act(b2,q,{'s0','s1'})
    ok('A359 nobody holds oblige, yet either seat alone stalls the names that read met',cell(rep,'main','b')[7]==Is(b,'s0','s1') and cell(rep,'main','a')[7]==() and dict((X,s) for X,_,s,_,_,_ in rep[0])['main']==(1,1)
       and b2.status(blk)=='matched' and not b2.opens_by(q))
    checked('A359',r)
    # A360 capture by rotation: one approval rotates any seat, four change the rule
    C4=('count','approve',ALL,4,())
    rule=('all',('changes','seat/s','seat/t',C1),('changes','','seat/s',C4),('changes','seat/t',None,C4))
    r=recipe(genesis({'s%d'%i:EVERY for i in range(4)},{'charter':rule,'main':C4}))
    b,rep=rep_of(r); b2=vb(r); y=[]
    for n in ('s1','s2','s3'): y.append(lands(b2,'s0',lambda b,n=n: [('seat/'+n,b.ch().state['seat/'+n],('seat','mine-'+n,EVERY))],{'s0'}))
    y.append(lands(b2,'s0',lambda b: RC(b,('by','s0','approve')),{'s0','s1','s2','s3'}))
    ok('A360 one seat alone can amend every clause, through three rotations',cell(rep,'charter','rule/charter')[0]==(4,4) and rep[4][2]==(1,1) and 'One seat alone can amend every clause.' in sen(rep) and all(y))
    checked('A360',r)
    # A361 a veto binds an honest orderer: without a certified term, the maker leaves it out of its reach
    VET=('all',C1,('none','veto',ALL,('author',)))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':VET,'main':VET}))
    b,rep=rep_of(r); b2=vb(r); ch=b2.ch(); s0,s1=ch.live['s0'],ch.live['s1']
    p=b2.propose(s0,[('note',None,('v',1))],X='charter'); b2.say(s0,p,'approve'); v=b2.say(s1,p,'veto')
    blk=b2.land(s0,p,X='charter',seen=[j for j in b2.all() if j!=v])
    ok('A361 s1 is a veto of each change of s0\'s; s0 lands one past it, leaving the veto out',cell(rep,'charter','note')[5]==Is(b,'s0','s1') and not b2.opens_by(p) and blk is not None and b2.ch().state.get('note')==('v',1))
    checked('A361',r)
    # A362 the maker is one of the coalition
    r=recipe(genesis({'s0':EVERY,'s1':NO('order')},{'charter':('by','s1','approve'),'main':('by','s1','approve')}))
    b,rep=rep_of(r); d=cell(rep,'charter','rule/charter')
    ok('A362 s1 rules alone but can\'t make a block: two, both needed',d[0]==(2,2) and d[3]==() and d[2]==Is(b,'s0','s1') and '2 seats acting together can amend every clause.' in sen(rep))
    checked('A362',r)
    # A363 the kernel cell is a capture route the charter's rule may guard less
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('changes','kernel','kernel\0',C1),('changes','','kernel',C2),('changes','kernel\0',None,C2)),'main':C1}))
    b,rep=rep_of(r)
    ok('A363 one seat can change the kernel version, two the charter',cell(rep,'charter','kernel')[0]==(1,1) and rep[4][2]==(2,2) and 'One seat alone can change the kernel version.' in sen(rep))
    checked('A363',r)
    # A364 signed reads the live key: s0 rotates s1 to a key that never signed
    def f364(b):
        b.put(b.ch().live['s1'],'vouch',dict(seat=b.ch().live['s0']))
        b.charter(b.ch().live['s0'],[('seat/s1',b.ch().state['seat/s1'],('seat','k1-new',EVERY))],{'s0'})
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('any',C2,('by','s0','approve')),'main':C2}),f364)
    b,rep=rep_of(r)
    ok('A364 s1 never signed with its live key; main rests on it',rep[2]==(I(b,'s1'),) and cell(rep,'main','a')[4] is False)
    checked('A364',r)
    # A365 to A368 the blind implementer's probes
    r=recipe(genesis({'s0':EVERY,'s2':('verdict',)},{'charter':('all',('changes','rule/','rule0',cert(1,C1,('s2','s2\0'))),('changes','seat/s2','seat/s2\0',('by','s2','approve')),C1),'main':C1},roots=('s0','s2')))
    b,rep=rep_of(r); ok('A365 a judge only rule/ names read: take the charter two',rep[4][2]==(2,2)); checked('A365',r)
    rule=('all',('changes','seat/','seat0',('by','s0','approve')),('changes','seat/s1','seat/s1\0',('by','s1','approve')),('changes','root/','root0',('by','s0','approve')),('changes','rule/','rule0',('count','approve',('s0','s0\0'),1,('sponsors',))))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); ok('A366 a root s0 admitted sets s0 apart as its sponsor: take the charter two, exactly',rep[4][2]==(2,2) and rep[4][3]==() and rep[4][4]==()); checked('A366',r)
    rule=('all',('changes','rule/','rule0',('count','approve',('x','x\0'),2,())),('changes','','rule/',C1),('changes','rule0',None,C1))
    r=recipe(genesis({'s0':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); ok('A367 a cell of one name holds one root: nobody takes the charter',rep[4][0]==(1,1) and rep[4][2] is None); checked('A367',r)
    rule=('all',('changes','rule/','rule0',cert(1,('count','approve',('s0','s0\0'),2,()))),('changes','','rule/',C1),('changes','rule0',None,C1))
    r=recipe(genesis({'s0':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); ok('A368 a certified term still needs its own rule after growth: never',rep[4][2] is None); checked('A368',r)
    # A369 candidates are those a term can count: two holders of rule outside both seat ranges aren't
    main=('all',('count','approve',('s0','s2'),2,()),('count','approve',('s2','s4'),2,()))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY,'s3':EVERY,'t0':('rule',),'t1':('rule',)},{'charter':C1,'main':main}))
    got={lim:cell(rep_of(r,limit=lim)[1],'main','a')[0] for lim in (6,10,20)}
    ok('A369 four candidates, not six: [3, 4] with 6 sets, exact with 10',got=={6:(3,4),10:(4,4),20:(4,4)})
    checked('A369',r,limit=6,growth=False)
    # A370 to A374 the comparison's causes
    r=recipe(genesis({'s0':EVERY,'s1':NO('order'),'s2':NO('order')},{'charter':C1,'main':C1}))
    b,rep=rep_of(r); ok('A370 sentence 3 in one wording, naming the voice',("If this voice's key is lost, nothing can change.",(I(b,'s0'),)) in model.sentences(rep))
    r=recipe(genesis({'s%d'%i:EVERY for i in range(3)},{'charter':C2,'main':C1}))
    b,rep=rep_of(r); ok('A371 k in digits: 2 seats',[s for s in sen(rep) if 'amend' in s]==['2 seats acting together can amend every clause.']); checked('A371',r)
    SEAL={'sealed':('v',1)}                                                     # a genesis nobody could order or propose under is adopted only sealed
    r=recipe(genesis({'s0':NO('order'),'s1':NO('order')},{'charter':C1,'main':cert(1,C1)},more=SEAL))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A372 no orderer, on a sealed charter: a certified term reads nobody apart as the maker, and nothing is carried out',d[1]==((5,1),(0,1)) and d[0] is None
       and not V.Model(genesis({'s0':NO('order'),'s1':NO('order')},{'charter':C1,'main':cert(1,C1)}),[]).fit); checked('A372',r)
    r=recipe(genesis({'s0':NO('propose'),'s1':NO('propose')},{'charter':C1,'main':('met',)},[ob('main','',None,('test',),t=1)],more=SEAL))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A373 no proposer, on a sealed charter: nobody apart for an author, so both refute',d[8][0][2]==Is(b,'s0','s1') and d[0] is None); checked('A373',r)
    r=recipe(genesis({'s0':EVERY},{'charter':('all',('changes','rule/','rule0',('share','approve',('n','o'),1,1,())),('changes','','rule/',C1),('changes','rule0',None,C1)),'main':C1}))
    b,rep=rep_of(r); r2=recipe(genesis({'s0':EVERY},{'charter':C1,'main':('share','approve',('x','y'),1,1,())}))
    ok('A374 unanimity over an electorate only the roots it admits fill: one takes the charter; and over names where nobody lives, a decision nobody carries out',rep[4][2]==(1,1) and cell(rep_of(r2)[1],'main','a')[0] is None); checked('A374',r)
    # A376 a vouch can hurt under a share-of: y, counted through b, would free b's path to c, so a doesn't vouch
    def f376(b):
        for n in ('y','c'): b.charter(b.ch().live['b'],[('seat/'+n,None,('seat','k'+n,('rule',)))],{'b'})
    r=recipe(genesis({'a':('propose','order','vouch'),'b':NO('verdict')},{'charter':C1,'main':('share','approve',('c','z'),1,1,())}),f376)
    b,rep=rep_of(r); d=cell(rep,'main','x')
    b2=vb(r); ch=b2.ch(); p=b2.propose(ch.live['a'],[('x',None,('v',1))]); b2.say(ch.live['y'],p,'approve'); o1=bool(b2.opens_by(p,{'a'}))
    b3=vb(r); ch=b3.ch(); b3.put(ch.live['a'],'vouch',dict(seat=ch.live['y'])); p=b3.propose(ch.live['a'],[('x',None,('v',1))]); b3.say(ch.live['y'],p,'approve'); o2=bool(b3.opens_by(p,{'a'}))
    ok('A376 a and y carry it out without vouching, and with a\'s vouch they can\'t: fewest 2, exact; its floor 1',d[0]==(2,2) and d[1]==((1,1),) and d[10]==() and o1 and not o2)
    checked('A376',r,growth=False)
    # A377 the maker is chosen so the only judge isn't apart
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':cert(1,C1,('s0','s0\0'))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A377 s0 judges and s1 makes the block: fewest 2, both needed',d[0]==(2,2) and d[2]==Is(b,'s0','s1'))
    checked('A377',r,growth=False)
    # A378 one bundled seat, not none or all: a subject's approval and two of the others'
    rule=('all',('changes','seat/','seat0',('all',('count','approve','subjects',1,()),('count','approve',ALL,2,('subjects',)))),('changes','','seat/',C1),('changes','seat0',None,C1))
    r=recipe(genesis({'s0':EVERY,'s1':NO('rule'),'s2':EVERY,'s3':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); d=cell(rep,'charter','seat/s1')
    b2=vb(r); ch=b2.ch()
    x=b2.charter(ch.live['s2'],[('seat/s1',ch.state['seat/s1'],('seat','kX',EVERY)),('seat/s2',ch.state['seat/s2'],('seat','k2b',EVERY))],{'s0','s2','s3'}) is not None
    ok('A378 rotating s1 takes three, one bundling its own seat, as replayed; the readings part, so [2, 3] and the three unsure',d[0]==(2,3) and d[10]==Is(b,'s0','s2','s3') and d[2]==() and x)
    checked('A378',r,growth=False)
    note=('all',('count','approve','subjects',1,()),('count','approve',ALL,1,('subjects',)))
    r2=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('changes','note','note0',note),('changes','','note',C1),('changes','note0',None,C1)),'main':C1}))
    b2,rep2=rep_of(r2); d=cell(rep2,'charter','note')
    ok("A378 and a note that needs a subject's approval and another's, subjects apart: two carry it out, one bundling the other's seat; alone, each is unsure",d[0]==(1,2) and d[3]==() and set(d[10])>=set(Is(b2,'s0','s1')))
    checked('A378 alone',r2,growth=False)
    # A379 a proposal's own obligation must be cleared where its change reads met: nobody here can pass or waive
    nn=NO('waive','evidence/test','evidence/review','oblige')
    r=recipe(genesis({'s0':nn,'s1':nn},{'charter':C1,'main':('all',('met',),C1)}))
    b,rep=rep_of(r)
    ok('A379 either seat carries out main, and neither can stall it',cell(rep,'main','a')[0]==(1,1) and cell(rep,'main','a')[7]==() and dict((X,s_) for X,_,s_,_,_,_ in rep[0])['main'] is None)
    checked('A379',r,growth=False)
    # A380 a seat that can only set rulings aside is a candidate, and needed
    r=recipe(genesis({'s0':NOSA,'s1':NOSA,'w':('set-aside',)},{'charter':C1,'main':('all',C2,('none','approve',('s1','s2'),()))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A380 fewest 3: s1 approves, w sets its approval aside; all three needed',d[0]==(3,3) and d[2]==Is(b,'s0','s1','w'))
    checked('A380',r,growth=False)
    # A381 the root's own confirmation needs its own word: by(x) for root/ names; only x counts for rule/ names, once a root
    by=lambda n: ('by',n,'approve')
    rule=('all',('changes','seat/','seat/x',by('nobody')),('changes','seat/x','seat/x\0',by('s0')),('changes','seat/x\0','seat0',by('nobody')),('changes','root/','root0',by('x')),('changes','root/s0','root/s0\0',by('r')),('changes','rule/','rule0',('count','approve',('x','x\0'),1,())),
          ('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    r=recipe(genesis({'s0':EVERY,'r':()},{'charter':rule,'main':C1},roots=['r']))
    b,rep=rep_of(r)
    b2=vb(r); y=[lands(b2,'s0',[('seat/x',None,NEW('x'))],{'s0'}),lands(b2,'s0',[('root/x',None,('root',))],{'s0','x'}),lands(b2,'s0',lambda b: RC(b,C1),{'s0','x'})]
    ok('A381 s0 admits x, x confirms itself, and x then counts: one takes the charter, as replayed',rep[4][2]==(1,1) and cell(rep,'charter','rule/charter')[0] is None and all(y))
    checked('A381',r)
    # A382 a cell of one name is no growth
    rule=('all',('changes','seat/','seat/x',by('nobody')),('changes','seat/x','seat/x\0',C1),('changes','seat/x\0','seat0',by('nobody')),('changes','','seat/',C1),('changes','seat0',None,C1))
    r=recipe(genesis({'s0':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r)
    ok('A382 only x can be admitted, and s0 admits and confirms it: s0 takes the charter but never grows',rep[4][0] is None and rep[4][2]==(1,1) and cell(rep,'charter','seat/x')[0]==(1,1) and cell(rep,'charter','seat/y')[0] is None)
    checked('A382',r)
    # A383 unlimited is more than two: rule/ names need three approvals from names under n
    rule=('all',('changes','rule/','rule0',('count','approve',('n','o'),3,())),('changes','','rule/',C1),('changes','rule0',None,C1))
    r=recipe(genesis({'s0':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r)
    ok('A383 one seat grows under n and takes the charter with three roots there',rep[4][2]==(1,1))
    checked('A383',r)
    # A384 a second generation of roots sponsors the proposer: only s0 proposes, and rule/ names count only s0, sponsors apart
    rule=('all',('changes','rule/','rule0',('count','approve',('s0','s0\0'),1,('sponsors',))),('changes','seat/s1','seat/s1\0',by('s1')),('changes','','rule/',C1),('changes','rule0',None,C1))
    r=recipe(genesis({'s0':EVERY,'s1':NO('propose')},{'charter':rule,'main':C1}))
    b,rep=rep_of(r)
    ok('A384 s0 alone takes the charter: a seat it admitted admits another alone, which proposes, setting apart only seats it admitted',rep[4][2]==(1,1) and rep[4][3]==(I(b,'s0'),) and cell(rep,'charter','rule/charter')[0] is None)
    checked('A384',r)
    # A385 where no strategy the report reads is shown to work: only X proposes, rule/ names count only X with sponsors
    # apart, and an admission is any[by(s0), by(s1)]; X is the voice of higher id, which `can` keeps as the sponsor
    b0=build(recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C1})),model.Model)
    X,Y=sorted(('s0','s1'),key=lambda n: I(b0,n))[::-1]
    adm=('any',by('s0'),by('s1'))
    rule=('all',('changes','','rule/',C1),('changes','rule/','rule0',('count','approve',(X,X+'\0'),1,('sponsors',))),('changes','rule0','seat/',C1),('changes','seat/','seat0',adm),('changes','seat/'+Y,'seat/'+Y+'\0',by('nobody')),('changes','seat/nobody','seat/nobody\0',by('nobody')),('changes','seat0',None,C1))
    r=recipe(genesis({X:EVERY,Y:NO('propose')},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); gr=rep[4]
    b2=vb(r); ch=b2.ch(); q=b2.propose(ch.live[X],[('seat/h',None,NEW('h'))],X='charter'); b2.say(ch.live[Y],q,'approve'); y1=b2.land(ch.live[X],q,X='charter') is not None
    y2=lands(b2,X,[('root/h',None,('root',))],{'h'})
    ch=b2.ch(); q=b2.propose(ch.live['h'],RC(b2,C1),X='charter'); b2.say(ch.live[X],q,'approve'); y3=b2.land(ch.live['h'],q,X='charter') is not None
    ok('A385 the two take the charter, the seat they admit sponsored by Y alone, as replayed; can now removes rulers in falling order too, so exact',gr[2]==(2,2) and gr[3]==() and gr[4]==() and y1 and y2 and y3)
    checked('A385',r)
    # A386 a veto that also carries it out isn't one: main holds by s0's approval or with no approval at all
    r=recipe(genesis({'s0':NO('propose','set-aside'),'s1':NO('set-aside')},{'charter':C1,'main':('any',('by','s0','approve'),('none','approve',ALL,()))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok("A386 s1's approval closes it, s0's carries it: only s1 is a veto",d[5]==(I(b,'s1'),) and d[10]==())
    checked('A386',r,growth=False)
    # A387 to A399 round 2's repros. A387 a confirmation can hurt under a share-of: s0 takes the charter alone by admitting h
    # and never confirming it; confirming h makes it a root of its own and frees q's path for z
    imp=('count','approve',('a','a\0'),1,())
    tail=(('changes','root/','root0',by('s0')),('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    rule=('all',('changes','seat/h','seat/hz',by('s0')),('changes','seat/','seat/h',imp),('changes','seat/hz','seat0',imp),
          ('changes','rule/','rule0',('share','approve',('h','i'),1,1,())))+tail
    def f387(b):
        q=b.ch().live['q']; b.put(q,'vouch',dict(seat=b.ch().live['s0'])); b.put(q,'vouch',dict(seat=b.ch().live['hz']))
    r=recipe(genesis({'s0':EVERY,'q':('vouch',),'hz':('rule',)},{'charter':rule,'main':C1},roots=['q']),f387)
    b,rep=rep_of(r); gr=rep[4]
    b2=vb(r); x=lands(b2,'s0',[('seat/h',None,NEW('h'))],{'s0'}) and lands(b2,'s0',lambda b: RC(b,by('s0')),{'s0','h'})
    b3=vb(r); y=lands(b3,'s0',[('seat/h',None,NEW('h'))],{'s0'}) and lands(b3,'s0',[('root/h',None,('root',))],{'s0','h'}) and not lands(b3,'s0',lambda b: RC(b,by('s0')),{'s0','h'})
    r2=recipe(genesis({'s0':NO('vouch'),'q':('vouch',),'hz':('rule',)},{'charter':rule,'main':C1},roots=['q']),f387)
    b4,rep2=rep_of(r2)
    ok('A387 s0 alone takes the charter without confirming h, and confirming h first it can\'t, as replayed; the same where s0 can\'t vouch',
       gr[2]==(1,1) and gr[3]==(I(b,'s0'),) and x and y and rep2[4][2]==(1,1) and rep2[4][3]==(I(b4,'s0'),))
    R=model.Report(b.m,b.R()); ok('A387 and might, a relaxation, takes the charter with s0 alone too',R.closure({R.w.at['s0']},'might')[1])
    checked('A387',r)
    # A388 the take needs an order that skips a confirmation: admit h, rotate x, x admits bb, then h and bb approve
    rule=('all',('changes','seat/bb','seat/bb\0',by('x')),('changes','seat/h','seat/hz',by('s0')),('changes','seat/x','seat/x\0',by('s0')),
          ('changes','seat/','seat/bb',imp),('changes','seat/bb\0','seat/h',imp),('changes','seat/hz','seat/x',imp),('changes','seat/x\0','seat0',imp),
          ('changes','rule/','rule0',('all',('share','approve',('h','i'),1,1,()),by('bb'))))+tail
    r=recipe(genesis({'s0':EVERY,'q':('vouch',),'hz':('rule',),'x':()},{'charter':rule,'main':C1},roots=['q']),f387)
    b,rep=rep_of(r); gr=rep[4]
    b2=vb(r); y=[lands(b2,'s0',[('seat/h',None,NEW('h'))],{'s0'}),lands(b2,'s0',lambda b: [('seat/x',b.ch().state['seat/x'],NEW('x2'))],{'s0'}),
                 lands(b2,'s0',[('seat/bb',None,NEW('bb'))],{'s0','x'}),lands(b2,'s0',lambda b: RC(b,by('s0')),{'s0','h','x','bb'})]
    ok('A388 one seat alone can amend every clause, never confirming h, as replayed',gr[2]==(1,1) and gr[3]==(I(b,'s0'),) and 'One seat alone can amend every clause.' in sen(rep) and all(y))
    checked('A388',r)
    # A389 a vouch is an event and stays: once h vouches for cy, so that nb can be admitted, c's path is free and unanimity fails
    imp=('count','approve',('zz','zz\0'),1,())
    rule=('all',('changes','seat/cy','seat/cy\0',by('s0')),('changes','seat/h','seat/hz',by('s0')),
          ('changes','seat/nb','seat/nb\0',('count','approve',('cy','cy\0'),1,('sponsors',))),
          ('changes','seat/','seat/cy',imp),('changes','seat/cy\0','seat/h',imp),('changes','seat/hz','seat/nb',imp),('changes','seat/nb\0','seat0',imp),
          ('changes','root/h','root/hz',by('s0')),('changes','root/','root/h',imp),('changes','root/hz','root0',imp),
          ('changes','rule/','rule0',('all',('share','approve',('c','d'),1,1,()),by('nb'))),
          ('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    def f389(b):
        ch=b.ch(); b.put(ch.live['b'],'vouch',dict(seat=ch.live['s0'])); b.put(ch.live['s0'],'vouch',dict(seat=ch.live['c']))
    r=recipe(genesis({'s0':EVERY,'b':('vouch',),'c':('rule',)},{'charter':rule,'main':C1},roots=['b']),f389)
    b,rep=rep_of(r); gr=rep[4]
    def run389(extra=()):
        b2=vb(r); y=[lands(b2,'s0',[('seat/cy',None,NEW('cy'))],{'s0'}),lands(b2,'s0',[('seat/h',None,NEW('h'))],{'s0'}),lands(b2,'s0',[('root/h',None,('root',))],{'s0','h'})]
        ch=b2.ch(); b2.put(ch.live['h'],'vouch',dict(seat=ch.live['cy']))
        y.append(lands(b2,'s0',[('seat/nb',None,NEW('nb'))],{'s0','h','cy'})); y.append(lands(b2,'s0',lambda b: RC(b,by('s0')),{'s0','h','cy','nb'}|set(extra)))
        return y
    ok('A389 s0 alone can\'t be shown to take the charter, since the vouch nb needed stays: [1, 2], s0 unsure, no sentence 2; with c, replayed',
       gr[2]==(1,2) and gr[3]==() and I(b,'s0') in gr[4] and not any('amend' in t for t in sen(rep)) and run389()==[True]*4+[False] and all(run389(('c',))))
    checked('A389',r)
    # A390 the same in a coalition of three: a's vouch for cy admits nb and then stays; k0, a founder no one sponsored, proposes instead
    rule=('all',('changes','seat/k','seat/k\0',by('b')),('changes','seat/nb','seat/nb\0',('count','approve',('cy','cy\0'),1,('sponsors',))),
          ('changes','seat/','seat/k',imp),('changes','seat/k\0','seat/nb',imp),('changes','seat/nb\0','seat0',imp),
          ('changes','rule/','rule0',('all',('share','approve',('c','d'),1,1,()),by('nb'))),
          ('changes','note','note0',by('cy')),('changes','','note',imp),('changes','note0','rule/',imp),('changes','rule0','seat/',imp),('changes','seat0',None,imp))
    def f390(b):
        ch=b.ch(); B=ch.live['b']
        for t in ('c','cy'): b.put(B,'vouch',dict(seat=ch.live[t]))
        q=b.propose(ch.live['k0'],[('seat/k',None,('seat','kk',('propose',)))],X='charter'); b.say(B,q,'approve'); b.land(ch.live['a'],q,X='charter')
    r=recipe(genesis({'a':('order','vouch'),'b':('vouch','rule'),'c':('rule',),'cy':('rule',),'k0':('propose',)},{'charter':rule,'main':C1},roots=['a','b']),f390)
    b,rep=rep_of(r); R=model.Report(b.m,b.R()); K=frozenset(R.w.at[n] for n in ('a','cy','k'))
    def try390(prop,vouch):
        b2=vb(r); ch=b2.ch()
        if vouch: b2.put(ch.live['a'],'vouch',dict(seat=ch.live['cy']))
        ch=b2.ch(); q=b2.propose(ch.live[prop],[('seat/nb',None,NEW('nb'))],X='charter'); b2.say(ch.live['cy'],q,'approve')
        if b2.land(ch.live['a'],q,X='charter') is None: return False
        ch=b2.ch(); q=b2.propose(ch.live[prop],RC(b2,by('cy')),X='charter')
        for n in ('cy','nb'): b2.say(ch.live[n],q,'approve')
        return b2.land(ch.live['a'],q,X='charter') is not None
    ok('A390 {a, cy, k} can\'t take the charter either way, as replayed, and the report no longer says they can; {a, cy, k0} can: fewest 3',
       rep[4][2]==(3,3) and not R.closure(K,'can')[1] and not try390('k',False) and not try390('k',True) and try390('k0',False))
    checked('A390',r,growth=False)
    # A391 a coalition confirms a silent seat: s0 confirms t, whose vouch then gives u a path; with no roots, t's vouch gives s0 one
    imp=('count','approve',('zz','zz\0'),1,())
    conf=lambda t: ('all',('changes','root/t','root/t\0',by('s0')),('changes','root/','root/t',imp),('changes','root/t\0','root0',imp),
                    ('changes','seat/','seat0',imp),('changes','rule/','rule0',t),('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),
                    ('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    r=recipe(genesis({'s0':EVERY,'u':('rule',),'t':('vouch',)},{'charter':conf(C2),'main':C1},roots=['s0']),lambda b: b.put(b.ch().live['t'],'vouch',dict(seat=b.ch().live['u'])))
    b,rep=rep_of(r); b2=vb(r); x=lands(b2,'s0',[('root/t',None,('root',))],{'s0'}) and lands(b2,'s0',lambda b: RC(b,by('s0')),{'s0','u'})
    r2=recipe(genesis({'s0':EVERY,'t':('vouch',)},{'charter':conf(C1),'main':C1},roots=[]),lambda b: b.put(b.ch().live['t'],'vouch',dict(seat=b.ch().live['s0'])))
    b3,rep2=rep_of(r2); b4=vb(r2); y=lands(b4,'s0',[('root/t',None,('root',))],{'s0'}) and lands(b4,'s0',lambda b: RC(b,by('s0')),{'s0'})
    ok('A391 s0 and u take the charter, s0 confirming the silent t; with no roots, s0 alone, as replayed',
       rep[4][2]==(2,2) and x and rep2[4][2]==(1,1) and rep2[4][3]==(I(b3,'s0'),) and 'One seat alone can amend every clause.' in sen(rep2) and y)
    checked('A391',r); checked('A391 no roots',r2)
    # A392 the maker may leave others' vouches out: q's vouch for c raises a unanimous electorate only where a block cites it
    SH=('share','approve',ALL,1,1,())
    def f392(b): b.put(b.ch().live['q'],'vouch',dict(seat=b.ch().live['c']))
    r=recipe(genesis({'a':EVERY,'q':('vouch',),'c':('rule',)},{'charter':C1,'main':SH},roots=['a','q']),f392)
    b,rep=rep_of(r); d=cell(rep,'main','x')
    b2=vb(r); A=b2.ch().live['a']; p=b2.propose(A,[('x',None,('v',1))],seen=[]); j=b2.put(A,'ruling',dict(target=p,say='approve'),seen=[p]); blk=b2.land(A,p,seen=[p,j])
    r2=recipe(genesis({'a':EVERY,'q':('vouch',),'c':('rule',)},{'charter':SH,'main':SH},roots=['a','q']),f392)
    b3,rep2=rep_of(r2)
    ok('A392 a alone carries main out, citing only its own events, as replayed; c isn\'t needed, sentence 3 names a alone, and a alone takes the charter',
       d[0]==(1,1) and d[2]==(I(b,'a'),) and d[3]==(I(b,'a'),) and b2.status(blk)=='matched' and [v for t,v in model.sentences(rep2) if 'this voice' in t]==[(I(b3,'a'),)]
       and rep2[4][3]==(I(b3,'a'),))
    r4=recipe(genesis({'a':EVERY,'n':('rule','vouch')},{'charter':C1,'main':SH},roots=['n']),lambda b: b.put(b.ch().live['n'],'vouch',dict(seat=b.ch().live['a'])))
    b4,rep4=rep_of(r4); R4=model.Report(b4.m,b4.R()); a4=R4.w.at['a']; d4=cell(rep4,'main','x')
    ok('A392 and where n, a silent root, vouched for a, its only path: n is no path of its own, so a alone carries main out, and might holds for a alone',
       d4[0]==(1,1) and d4[2]==(I(b4,'a'),) and R4.might('main','x',{a4}))
    checked('A392',r); checked('A392 every rule',r2); checked('A392 a root with an edge out',r4,growth=False)
    # A393 the kernel cell reads genesis's version list: with one version listed, nobody can change it
    rule=('all',('changes','kernel','kernel\0',C1),('changes','','kernel',C2),('changes','kernel\0',None,C2))
    r=dict(recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':rule,'main':C1})),k=(1,))
    b,rep=rep_of(r); b2=vb(r); ch=b2.ch(); y=b2.charter(ch.live['s0'],[('kernel',None,('kernel',2))],{'s0'}) is None and b2.m.kv(b2.ch())==1
    ok('A393 one version listed: the kernel cell is null and no sentence says it can change; s0 can\'t set version 2, as replayed',
       cell(rep,'charter','kernel') is None and not any('kernel' in t for t in sen(rep)) and y)
    checked('A393',r)
    # A394 a stall needs a name that reads met: s0 holds oblige, but no rule of main reads it
    r=recipe(genesis({'s0':EVERY,'s1':NO('oblige')},{'charter':C1,'main':C1}))
    b,rep=rep_of(r); b2=vb(r); ch=b2.ch(); trap=ob('main','',None,(NOBODY,),t=1,standing=True)
    e=b2.put(ch.live['s0'],'obligation',{'def':trap,'target':None}); q=b2.propose(ch.live['s1'],[('a',None,('v',1))]); b2.say(ch.live['s1'],q,'approve'); blk=b2.land(ch.live['s1'],q)
    ok('A394 nothing reads met: main\'s stall is null, and after s0\'s obligation s1 still lands a change, as replayed',
       dict((X,s_) for X,_,s_,_,_,_ in rep[0])['main'] is None and cell(rep,'main','a')[7]==() and e is not None and b2.status(blk)=='matched')
    r2=recipe(genesis({'s0':EVERY,'s1':NO('oblige','waive')},{'charter':C1,'main':('all',('changes','a','a\0',C1),('changes','b',None,('all',('met',),('by','gone','approve'))))}))
    ok('A394 and where nobody carries out the names that read met, the stall is null too: it would stop nothing',dict((X,s_) for X,_,s_,_,_,_ in rep_of(r2)[1][0])['main'] is None)
    checked('A394',r); checked('A394 nothing to stop',r2)
    # A395 an obligation another can waive stalls nothing: s0 holds only oblige, s1 can waive
    r=recipe(genesis({'s0':('oblige',),'s1':NO('oblige')},{'charter':C1,'main':('all',('met',),C1)}))
    b,rep=rep_of(r); d=cell(rep,'main','a'); b2=vb(r); ch=b2.ch()
    b2.put(ch.live['s0'],'obligation',{'def':trap,'target':None}); q=b2.propose(ch.live['s1'],[('a',None,('v',1))]); b2.say(ch.live['s1'],q,'approve'); b2.say(ch.live['s1'],q,'waive',ob=oid(trap)); blk=b2.land(ch.live['s1'],q)
    nn=NO('waive','oblige','evidence/review'); r2=recipe(genesis({'s0':nn,'s1':NO('waive','oblige','evidence/review','propose')},{'charter':C1,'main':('all',('met',),C1)}))
    b5,rep5=rep_of(r2); d5=cell(rep5,'main','a')
    ok('A395 s0 isn\'t a stall, since s1 waives its obligation and lands, as replayed; s1, whom nobody else can waive against, is; and where s0 must pass its own obligation of a kind s1 holds too, s0 is unsure, not a stall',
       d[7]==(I(b,'s1'),) and b2.status(blk)=='matched' and d5[7]==() and I(b5,'s0') in d5[10] and not stalls(r2,'main',{'s0'}))
    checked('A395',r); checked('A395 a kind another holds',r2)
    # A396 a none that binds only a bundled change: count(subjects) on names a to m needs a bundle, and every bundle adds a
    # seat/ name, which brings in none(approve, s1 on)
    rule=('all',('changes','a','m',('count','approve','subjects',1,())),('changes','seat/','seat0',('none','approve',('s1',None),())))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); d=cell(rep,'charter','a')
    ok('A396 s1\'s approval closes every strategy, and the readings part, so s1 is unsure, not stated no veto',d[0]==(1,1) and d[5]==() and d[10]==(I(b,'s1'),))
    checked('A396',r)
    # A397 a proposal's own obligation binds it as any does: under any(count 1, met), the count holds without it
    r=recipe(genesis({'s0':NO('waive','evidence/test','evidence/review','oblige')},{'charter':C1,'main':('any',C1,('met',))}))
    b,rep=rep_of(r)
    ok('A397 s0 stalls main by an obligation it needn\'t clear; the commons\' stall is 1',cell(rep,'main','')[7]==(I(b,'s0'),) and dict((X,s_) for X,_,s_,_,_,_ in rep[0])['main']==(1,1) and stalls(r,'main',{'s0'}))
    checked('A397',r)
    # A398 a bundle of every seat of one admitted cell: rule/ names need three subjects' approvals and s0's, subjects apart
    rule=('all',('changes','','rule/',C1),('changes','rule/','rule0',('all',('count','approve','subjects',3,()),('count','approve',('s0','s0\0'),1,('subjects',)))),('changes','rule0',None,C1))
    r=recipe(genesis({'s0':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); b2=vb(r); s0=b2.ch().live['s0']
    y=[b2.charter(s0,[('seat/a%d'%i,None,('seat','ka%d'%i,EVERY)) for i in range(3)],{'s0'}) is not None,b2.charter(s0,[('root/a%d'%i,None,('root',)) for i in range(3)],{'s0'}) is not None]
    ch=b2.ch(); y.append(b2.charter(s0,[('rule/charter',ch.state['rule/charter'],('rule',C1))]+[('seat/a%d'%i,ch.state['seat/a%d'%i],('seat','kb%d'%i,EVERY)) for i in range(3)],{'s0','a0','a1','a2'}) is not None)
    ok('A398 one seat alone can amend every clause, bundling the rotations of three seats it admitted, as replayed',rep[4][2]==(1,1) and rep[4][3]==(I(b,'s0'),) and 'One seat alone can amend every clause.' in sen(rep) and all(y))
    checked('A398',r)
    # A399 a certified term whose by is subjects: rotating a seat takes its own verdict and another maker
    rule=('all',C1,('changes','seat/','seat0',('certified','subjects',1,(),C1)))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); d=cell(rep,'charter','seat/s0')
    ok('A399 fewest 2, its judges the seat rotated',d[0]==(2,2) and d[1]==((0,1),(5,1),(0,1)) and d[9]==((1,(I(b,'s0'),)),))
    checked('A399',r)
    # A400 to A402 the comparison's settlements. A400 a commons with no rule decides nothing, and lists no duties
    r=recipe(dict(genesis({'s0':EVERY},{'charter':C1,'main':C1},[ob('other','',None,('test',),t=1)]),**{'commons/other':('commons',)}))
    b,rep=rep_of(r); d=cell(rep,'other','')
    ok('A400 other has no rule: never, no terms, no duties, no stall',d[0] is None and d[1]==() and d[8]==() and dict((X,s_) for X,_,s_,_,_,_ in rep[0])['other'] is None)
    checked('A400',r)
    # A401 candidates come from obligations a rule reads through met; and a stall takes every holder of rule/waive
    r=recipe(genesis({'s0':('order','rule'),'s1':('waive',),'s2':('propose',)},{'charter':C1,'main':('changes','x','y',C1)},[ob('main','',None,('test',),t=1)],roots=['s0']))
    Nw=NO('oblige'); r2=recipe(genesis({'s0':Nw,'s1':Nw,'s2':Nw},{'charter':C1,'main':('all',C2,('met',))}))
    nw=NO('waive','oblige'); r3=recipe(genesis({'s0':nw,'s1':nw},{'charter':C1,'main':('all',('changes','a','a\0',C1),('changes','b',None,('all',('met',),C2)))}))
    ok('A401 with a limit of 2 sets: an obligation main\'s rule doesn\'t read adds no candidate, [2, 2]; main\'s stall takes all three, [3, 3]; with a limit of 1, a stall from a cell that reads no met, below the floor of those that do, [1, 1]',
       cell(rep_of(r,limit=2)[1],'main','')[0]==(2,2) and dict((X,s_) for X,_,s_,_,_,_ in rep_of(r2,limit=2)[1][0])['main']==(3,3) and dict((X,s_) for X,_,s_,_,_,_ in rep_of(r3,limit=1)[1][0])['main']==(1,1))
    checked('A401',r,limit=2); checked('A401 stall',r2,limit=2); checked('A401 any cell',r3,limit=1)
    # A402 veto-unsure only for a voice that may veto: two-thirds of a to c, only the author may approve; r1 vouched for a
    SC=('a','c'); main=('all',('share','approve',SC,2,3,()),('none','approve',SC,('author',)))
    r=recipe(genesis({'a':NOSA,'b':NOSA,'r1':NOSA,'r2':NOSA,'w':('propose',)},{'charter':C1,'main':main},roots=['r1','r2']),lambda b: b.put(b.ch().live['r1'],'vouch',dict(seat=b.ch().live['a'])))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A402 b is a veto; w, r1 and r2, outside the none\'s by or holding no rule, are neither vetoes nor unsure',d[5]==(I(b,'b'),) and not ({I(b,n) for n in ('w','r1','r2')}&set(d[10])))
    checked('A402',r)
    # A403 under might, an admitted seat has edges from every voice of K that may rule an action the charter's rule names,
    # whether or not its cell's rule counts it: s0 and u both approve n's admission, so n's path runs through s0
    U=('count','approve',('u','u\0'),1,())
    rule=('all',('changes','seat/','seat0',U),('changes','seat/s0','seat/s0\0',by('zz')),('changes','seat/zz','seat/zz\0',by('zz')),
          ('changes','root/','root0',by('zz')),('changes','root/s0','root/s0\0',U),('changes','root/u','root/u\0',U),
          ('changes','rule/','rule0',('count','approve',('n','o'),1,('sponsors',))),
          ('changes','','root/',C1),('changes','root0','rule/',C1),('changes','rule0','seat/',C1),('changes','seat0',None,C1))
    r=recipe(genesis({'s0':NO('propose','vouch'),'u':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); gr=rep[4]; b2=vb(r); u=b2.ch().live['u']
    y=[b2.charter(u,[('seat/n',None,('seat','kn',EVERY))],{'s0','u'}) is not None,b2.charter(u,[('seat/p',None,('seat','kp',EVERY))],{'u'}) is not None]
    ch=b2.ch(); q=b2.propose(ch.live['p'],RC(b2,C1),X='charter'); b2.say(ch.live['n'],q,'approve'); y.append(b2.land(u,q,X='charter') is not None)
    ok('A403 s0 and u take the charter, as replayed, and can now shows a strategy, so exact',gr[2]==(2,2) and all(y))
    checked('A403',r)
    # A404 under might, the seats being admitted in a cell rule too: s0 admits a, a alone admits b, b proposes and s0 approves
    rule=('all',('changes','','rule/',C1),('changes','rule/','rule0',('count','approve',('s0','s0\0'),1,('sponsors',))),
          ('changes','rule0','seat/',C1),('changes','seat/','seat/s0',C1),('changes','seat/s0','seat0',by('zz')),('changes','seat0',None,C1))
    r=recipe(genesis({'s0':EVERY},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); gr=rep[4]; b2=vb(r); s0=b2.ch().live['s0']; y=[b2.charter(s0,[('seat/a',None,('seat','ka',EVERY))],{'s0'}) is not None]
    ch=b2.ch(); q=b2.propose(ch.live['a'],[('seat/b',None,('seat','kb',EVERY))],X='charter'); b2.say(ch.live['a'],q,'approve'); y.append(b2.land(s0,q,X='charter') is not None)
    ch=b2.ch(); q=b2.propose(ch.live['b'],RC(b2,C1),X='charter'); b2.say(s0,q,'approve'); y.append(b2.land(s0,q,X='charter') is not None)
    ok('A404 s0 alone takes the charter a seat at a time, as replayed: [1, null], s0 unsure, and no kernel sentence',gr[2]==(1,None) and I(b,'s0') in gr[4] and not any('kernel' in t for t in sen(rep)) and all(y))
    checked('A404',r)
    # A405 under might, edges from a ruling the admission's cell doesn't count: seat/ names need no approval, rule/ names one
    # from under n; s0 can't vouch, rotate or confirm, so the seat it admits counts only if s0 approves its admission too
    z=chr(0); rule=('all',('changes','seat/gone','seat/gone'+z,by('gone')),('changes','seat/s0','seat/s0'+z,by('gone')),('changes','seat/','seat0',('none','veto',('zz','zz'+z),())),
          ('changes','root/','root0',by('gone')),('changes','rule/','rule0',('count','approve',('n','o'),1,())),('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),
          ('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    r=recipe(genesis({'s0':NO('vouch')},{'charter':rule,'main':C1}))
    b,rep=rep_of(r); gr=rep[4]; b2=vb(r); s0=b2.ch().live['s0']; y=[b2.charter(s0,[('seat/n',None,('seat','kn',EVERY))],{'s0'}) is not None]
    ch=b2.ch(); q=b2.propose(ch.live['n'],RC(b2,C1),X='charter'); b2.say(ch.live['n'],q,'approve'); y.append(b2.land(s0,q,X='charter') is not None)
    ok('A405 s0 alone takes the charter, approving the admission it needn\'t, so the seat it admits has a path, as replayed: [1, null], s0 unsure, not never',gr[2]==(1,None) and I(b,'s0') in gr[4] and all(y))
    checked('A405',r)
    # A406 a take that one confirmation makes and the next unmakes: rule/ names need two approvals from a1's cell of two
    # names, and unanimity over h to i, where hz is silent and q, the only root, vouched (on the line) for s0 and hz
    z=chr(0); imp=('count','approve',('zz','zz'+z),1,())
    rule=('all',('changes','seat/a1','seat/a1'+z+z,by('s0')),('changes','seat/h','seat/hz',by('s0')),
          ('changes','seat/','seat/a1',imp),('changes','seat/a1'+z+z,'seat/h',imp),('changes','seat/hz','seat0',imp),
          ('changes','root/','root0',by('s0')),('changes','rule/','rule0',('all',('share','approve',('h','i'),1,1,()),('count','approve',('a1','a1'+z+z),2,()))),
          ('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    def f406(b):
        q=b.ch().live['q']; b.put(q,'vouch',dict(seat=b.ch().live['s0'])); b.put(q,'vouch',dict(seat=b.ch().live['hz']))
        b.charter(b.ch().live['s0'],[('note',None,('v',1))],{'s0'})
    r=recipe(genesis({'s0':EVERY,'q':('vouch',),'hz':('rule',)},{'charter':rule,'main':C1},roots=['q']),f406)
    b,rep=rep_of(r); gr=rep[4]; b2=vb(r); s0=b2.ch().live['s0']
    y=[b2.charter(s0,[('seat/a1',None,('seat','ka1',EVERY)),('seat/a1'+z,None,('seat','ka2',EVERY))],{'s0'}) is not None,
       b2.charter(s0,[('seat/h',None,('seat','kh',EVERY))],{'s0'}) is not None,
       b2.charter(s0,[('root/a1',None,('root',)),('root/a1'+z,None,('root',))],{'s0'}) is not None]
    ch=b2.ch(); y.append(b2.charter(s0,[('rule/charter',ch.state['rule/charter'],('rule',C1))],{'s0','a1','a1'+z,'h'}) is not None)
    ok('A406 one seat alone can amend every clause, as replayed: it confirms the a1 seats and takes the charter before confirming h, which would free q\'s path for hz',
       gr[2]==(1,1) and gr[3]==(I(b,'s0'),) and all(y))
    checked('A406',r)
    # A407 under certified, the judges sign in a reach of their own choosing, so a silent voice's vouch the maker may leave out counts nowhere
    def f407(b): b.put(b.ch().live['q'],'vouch',dict(seat=b.ch().live['c']))
    r=recipe(genesis({'a':EVERY,'q':('vouch',),'c':('rule',),'j':('verdict',)},{'charter':cert(1,SH),'main':C1},roots=['a','q','j']),f407)
    b,rep=rep_of(r)
    ok('A407 the charter is certified unanimity, and K\'s judges choose their reach: q\'s vouch for c is in none, so a and j take it',rep[4][2]==(2,2))
    checked('A407',r)
    # A408 to A416 round 3's repros. A408 sponsors a strategy chooses after a rotation: s0 rotates x, x alone approves h,
    # so h's only sponsor is x and s0, approving h's proposal, counts with h and x apart
    z=chr(0); imp=('count','approve',('a','a'+z),1,())
    rule=('all',('changes','seat/h','seat/h'+z,('any',by('s0'),by('x'))),('changes','seat/x','seat/x'+z,by('s0')),
          ('changes','seat/','seat/h',imp),('changes','seat/h'+z,'seat/x',imp),('changes','seat/x'+z,'seat0',imp),
          ('changes','rule/','rule0',('count','approve',('s0','s0'+z),1,('author','sponsors'))),
          ('changes','','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    def f408(b): b.charter(b.ch().live['s0'],[('seat/x',None,('seat','kx',()))],{'s0'})
    r=recipe(genesis({'s0':EVERY},{'charter':rule,'main':C1},roots=['s0']),f408)
    b,rep=rep_of(r); gr=rep[4]
    def run408(r,more):
        b2=vb(r); y=[lands(b2,'s0',lambda b: [('seat/x',b.ch().state['seat/x'],NEW('x2'))],{'s0'}),lands(b2,'x',[('seat/h',None,NEW('h'))],{'x'})]
        return y+more(b2)
    y=run408(r,lambda b2: [lands(b2,'h',lambda b: RC(b,by('s0')),{'s0','x','h'})])
    ok('A408 s0 alone takes the charter, rotating x first so that x alone sponsors h, as replayed: exact, with its witness',
       gr[2]==(1,1) and gr[3]==(I(b,'s0'),) and all(y) and gr[6]!=())
    rule2=('all',('changes','seat/g','seat/h',by('s0')),('changes','seat/h','seat/h'+z,('any',by('s0'),by('x'))),('changes','seat/x','seat/x'+z,by('s0')),
           ('changes','seat/','seat/g',imp),('changes','seat/h'+z,'seat/x',imp),('changes','seat/x'+z,'seat0',imp),
           ('changes','root/','root0',('count','approve',('s0','s0'+z),1,('author','sponsors'))),('changes','rule/','rule0',imp),
           ('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    r2=recipe(genesis({'s0':EVERY},{'charter':rule2,'main':C1},roots=['s0']),f408)
    b2_,rep2=rep_of(r2)
    y=run408(r2,lambda b2: [lands(b2,'s0',[('seat/'+n,None,NEW(n))],{'s0'}) for n in ('g','g'+z)]+[lands(b2,'h',[('root/'+n,None,('root',))],{'s0','h'}) for n in ('g','g'+z)])
    ok('A408 and where only h confirms roots, s0 alone grows the same way, as replayed',rep2[4][0]==(1,1) and I(b2_,'s0') in rep2[4][1] and all(y))
    checked('A408',r); checked('A408 growth',r2)
    # A409 might is monotone in K: z, a founder holding rule, can also admit h with s0, which would make s0 h's sponsor; every
    # live voice takes the charter as s0 does, z silent
    rule=('all',('changes','seat/h','seat/h'+z,('any',('all',by('s0'),by('z')),by('x'))),('changes','seat/x','seat/x'+z,by('s0')),
          ('changes','seat/','seat/h',imp),('changes','seat/h'+z,'seat/x',imp),('changes','seat/x'+z,'seat0',imp),('changes','root/','root0',imp),
          ('changes','rule/','rule0',('count','approve',('s0','s0'+z),1,('author','sponsors'))),
          ('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    r=recipe(genesis({'s0':EVERY,'z':('rule',)},{'charter':rule,'main':C1},roots=['s0']),f408)
    b,rep=rep_of(r); gr=rep[4]
    y=run408(r,lambda b2: [lands(b2,'h',lambda b: RC(b,by('s0')),{'s0','x','h'})])
    ok('A409 the fewest that take the charter is 1, s0 alone, as replayed, and every live voice can too: no "never" beside "alone"',
       gr[2]==(1,1) and I(b,'s0') in gr[3] and all(y))
    checked('A409',r)
    # A410 under certified, K's own judges choose their reach: a and j carry out main, citing only what they must, so q's
    # vouch for c is in no reach they make; A407's world on main
    def f410(b): b.put(b.ch().live['q'],'vouch',dict(seat=b.ch().live['c']))
    r=recipe(genesis({'a':EVERY,'j':('rule','verdict'),'q':('vouch',),'c':('rule',)},{'charter':C1,'main':cert(1,SH)},roots=['a','j','q']),f410)
    b,rep=rep_of(r); d=cell(rep,'main','x')
    b2=vb(r); A,Jj=b2.ch().live['a'],b2.ch().live['j']
    p=b2.propose(A,[('x',None,('v',1))],seen=[]); ra=b2.put(A,'ruling',dict(target=p,say='approve'),seen=[p]); rj=b2.put(Jj,'ruling',dict(target=p,say='approve'),seen=[p])
    vj=b2.verdict(Jj,p,seen=[p,ra,rj]); blk=b2.land(A,p,seen=[p,ra,rj,vj])
    r2=recipe(genesis({'a':EVERY,'j':('rule','verdict'),'q':('vouch',),'c':('rule',)},{'charter':cert(1,SH),'main':cert(1,SH)},roots=['a','j','q']),f410)
    b3,rep2=rep_of(r2)
    ok('A410 a and j carry out main, as replayed; c is neither needed nor named by sentence 3',
       d[0]==(2,2) and set(d[2])==set(Is(b,'a','j')) and blk is not None and b2.status(blk)=='matched' and not any(I(b3,'c') in v for t,v in model.sentences(rep2) if 'this voice' in t))
    checked('A410',r,growth=False)
    # A411 the chains of K's voices whole: a vouched for q after seeing q's vouch for c, so every proposal of a reaches it
    def f411(b):
        ch=b.ch(); b.put(ch.live['q'],'vouch',dict(seat=ch.live['c'])); b.put(ch.live['a'],'vouch',dict(seat=ch.live['q']))
    r=recipe(genesis({'a':EVERY,'q':('vouch',),'c':('rule',)},{'charter':C1,'main':SH},roots=['a','q']),f411)
    b,rep=rep_of(r); d=cell(rep,'main','x')
    def try411(K):
        b2=vb(r); ch=b2.ch(); A=ch.live['a']; p=b2.propose(A,[('x',None,('v',1))],seen=[])
        js=[b2.put(ch.live[k],'ruling',dict(target=p,say='approve'),seen=[p]) for k in sorted(K)]
        blk=b2.land(A,p,seen=[p]+js); return blk is not None and b2.status(blk)=='matched'
    ok('A411 a alone can\'t carry out main, since its proposal reaches q\'s vouch for c; a and c can, as replayed: fewest 2, a and c needed',
       d[0]==(2,2) and set(d[2])==set(Is(b,'a','c')) and d[3]==() and not try411({'a'}) and try411({'a','c'}))
    checked('A411',r,growth=False)
    # A412 a confirmation outside every prefix order: s0 confirms itself, not ta, whose vouch for hz would then count
    rule=('all',('changes','root/','root0',by('s0')),('changes','seat/','seat0',imp),('changes','rule/','rule0',('share','approve',ALL,1,1,())),
          ('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    def f412(b):
        ch=b.ch(); b.put(ch.live['ta'],'vouch',dict(seat=ch.live['hz'])); b.charter(ch.live['s0'],[('note',None,('v',1))],{'s0'})
    r=recipe(genesis({'s0':EVERY,'ta':('vouch',),'hz':('rule',)},{'charter':rule,'main':C1},roots=[]),f412)
    b,rep=rep_of(r); gr=rep[4]
    b2=vb(r); y=[lands(b2,'s0',[('root/s0',None,('root',))],{'s0'}),lands(b2,'s0',lambda b: RC(b,by('s0')),{'s0'})]
    ok('A412 one seat alone can amend every clause: s0 confirms only itself, as replayed',gr[2]==(1,1) and gr[3]==(I(b,'s0'),) and 'One seat alone can amend every clause.' in sen(rep) and all(y))
    checked('A412',r)
    # A413 sponsors other than the fewest in id order: s0 rotates r1 to r3, and all three approve h, so h proposing sets every
    # relay apart and cuts their voters z1 to z3 off; zh is then the whole electorate
    rule=('all',('changes','seat/h','seat/h'+z,('any',by('r1'),by('r2'),by('r3'))),('changes','seat/zh','seat/zh'+z,by('s0')),
          ('changes','seat/r1','seat/r1'+z,by('s0')),('changes','seat/r2','seat/r2'+z,by('s0')),('changes','seat/r3','seat/r3'+z,by('s0')),
          ('changes','seat/','seat/h',imp),('changes','seat/h'+z,'seat/r1',imp),('changes','seat/r1'+z,'seat/r2',imp),('changes','seat/r2'+z,'seat/r3',imp),
          ('changes','seat/r3'+z,'seat/zh',imp),('changes','seat/zh'+z,'seat0',imp),('changes','root/','root0',imp),
          ('changes','rule/','rule0',('share','approve',('z',None),1,1,('sponsors',))),
          ('changes','','root/',by('s0')),('changes','root0','rule/',by('s0')),('changes','rule0','seat/',by('s0')),('changes','seat0',None,by('s0')))
    def f413(b):
        ch=b.ch()
        for i in '123': b.put(ch.live['r'+i],'vouch',dict(seat=ch.live['z'+i]))
        b.charter(ch.live['s0'],[('note',None,('v',1))],{'s0'})
    r=recipe(genesis({'s0':EVERY,'r1':('vouch',),'r2':('vouch',),'r3':('vouch',),'z1':('rule',),'z2':('rule',),'z3':('rule',)},{'charter':rule,'main':C1},roots=['s0','r1','r2','r3']),f413)
    b,rep=rep_of(r); gr=rep[4]
    b2=vb(r); y=[lands(b2,'s0',lambda b,x=x: [('seat/'+x,b.ch().state['seat/'+x],NEW(x+'2'))],{'s0'}) for x in ('r1','r2','r3')]
    ch=b2.ch(); q=b2.propose(ch.live['s0'],[('seat/h',None,NEW('h'))],X='charter'); act(b2,q,{'r1','r2','r3'}); y.append(b2.land(ch.live['s0'],q,X='charter') is not None)
    y.append(lands(b2,'s0',[('seat/zh',None,NEW('zh'))],{'s0'})); y.append(lands(b2,'h',lambda b: RC(b,by('s0')),{'s0','r1','r2','r3','h','zh'}))
    ok('A413 one seat alone can amend every clause, h sponsored by all three relays, as replayed',gr[2]==(1,1) and gr[3]==(I(b,'s0'),) and all(y))
    checked('A413',r)
    # A414 subjects only where bundles are read: off the charter a change has none, so count(approve, subjects, 1) is never
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('count','approve','subjects',1,())}))
    b,rep=rep_of(r); d=cell(rep,'main','x')
    ok('A414 count of subjects on main: never, its floor null, nobody unsure',d[0] is None and d[1]==((0,None),) and d[10]==())
    checked('A414',r,growth=False)
    # A415 bundle sparing only where bundles are read: off the charter s1's approval closes the none, so only s0's counts
    r=recipe(genesis({'s0':NO('set-aside'),'s1':NO('set-aside')},{'charter':C1,'main':('all',C1,('none','approve',('s1','s1'+z),('subjects',)))}))
    b,rep=rep_of(r); d=cell(rep,'main','x')
    ok('A415 s0 is needed and alone, exact, and s1 is a veto',d[0]==(1,1) and d[2]==(I(b,'s0'),) and d[3]==(I(b,'s0'),) and d[5]==(I(b,'s1'),) and d[10]==())
    checked('A415',r,growth=False)
    # A416 a veto K escapes by bundling the vetoer's own seat: s1 is a subject of every change that bundles its rotation
    r=recipe(genesis({'s0':NO('set-aside'),'s1':NO('set-aside')},{'charter':('all',C1,('none','approve',('s1','s1'+z),('subjects',))),'main':C1}))
    b,rep=rep_of(r); d=cell(rep,'charter','note')
    b2=vb(r); ch=b2.ch(); q=b2.propose(ch.live['s0'],[('note',None,('v',1)),('seat/s1',ch.state['seat/s1'],('seat','k1b',ch.state['seat/s1'][2]))],X='charter')
    for n in ('s0','s1'): b2.say(ch.live[n],q,'approve')
    ok("A416 s1 is no veto of a note, nor unsure: with s1's approval made, bundling s1 still lands it, as replayed",d[5]==() and d[10]==() and b2.land(ch.live['s0'],q,X='charter') is not None)
    checked('A416',r,growth=False)
    # A417 what every block must cite: q's vouch for c is in the reach of the charter line's last block, which o made,
    # so every block cites it, though no chain of a's saw it
    SH2=('share','approve',('a','d'),1,1,())
    def f417(b):
        ch=b.ch(); b.put(ch.live['q'],'vouch',dict(seat=ch.live['c'])); b.charter(ch.live['o'],[('note',None,('v',1))],{'o'})
        ch=b.ch(); b.put(ch.live['a'],'vouch',dict(seat=ch.live['o']))          # a's chain sees that block, so a can't cite the charter before
    r=recipe(genesis({'a':EVERY,'q':('vouch',),'c':('rule',),'o':('propose','order','rule')},{'charter':('by','o','approve'),'main':SH2},roots=['a','q']),f417)
    b,rep=rep_of(r); d=cell(rep,'main','x')
    def try417(K):
        b2=vb(r); ch=b2.ch(); A=ch.live['a']; p=b2.propose(A,[('x',None,('v',1))],seen=[ch.at])
        js=[b2.put(ch.live[k],'ruling',dict(target=p,say='approve'),seen=[p]) for k in sorted(K)]
        blk=b2.land(A,p,seen=[p]+js); return blk is not None and b2.status(blk)=='matched'
    ok('A417 a vouch on the line counts: a alone can\'t, citing the least a block may; a and c can, as replayed: fewest 2, both needed',
       d[0]==(2,2) and set(d[2])==set(Is(b,'a','c')) and d[10]==() and not try417({'a'}) and try417({'a','c'}))
    checked('A417',r,growth=False)
    # A418 to A430: round 4's findings, each world the attacker, the comparison or the blind implementer built, with the
    # true value by replay. A418 a block off the charter needs only some report of its commons' head, and its maker may
    # report the head again itself: q's vouch for c is in the reach of o1's report, not of o2's (blocks section 5)
    SH3=('share','approve',ALL,2,3,())
    def f418(b):
        ch=b.ch(); b.put(ch.live['q'],'vouch',dict(seat=ch.live['c']))
        ch=b.ch(); b.land(ch.live['o1'],None,change=[('x',None,('v',1))],X='main'); b.land(ch.live['o2'],None,change=[('x',None,('v',1))],X='main',seen=[])
    g418=lambda main: genesis({'a':('order','propose','rule'),'q':('vouch',),'c':('rule',),'o1':('order',),'o2':('order',)},{'charter':C1,'main':main},roots=['a','q'])
    def try418(r,cite_o2):
        b2=vb(r); m=b2.m; ch=b2.ch(); A=ch.live['a']; rs=sorted(j for j in m.valid if m.E[j].body['commons']=='main')
        p=b2.propose(A,[('x',('v',1),('v',2))],X='main',seen=[rs[-1]] if cite_o2 else None)
        y=b2.put(A,'ruling',dict(target=p,say='approve'),[p]); blk=b2.land(A,p,X='main',seen=[y])
        return blk is not None and b2.status(blk)=='matched'
    r=recipe(g418(SH3),f418); b,rep=rep_of(r); d=cell(rep,'main','x')
    ok("A418 a alone carries out main, citing o2's report of its head, which doesn't reach q's vouch, as replayed: fewest 1, a alone",
       d[0]==(1,1) and d[3]==Is(b,'a') and try418(r,True) and not try418(r,False))
    checked('A418',r,growth=False)
    r2=recipe(g418(('all',SH3,('none','approve',('c','c\0'),()))),f418); b2_,rep2=rep_of(r2); d2=cell(rep2,'main','x')
    ok("A418 and with c's approval forbidden too: a alone still, not never, as replayed; c a veto against an honest orderer",
       d2[0]==(1,1) and d2[3]==Is(b2_,'a') and d2[5]==Is(b2_,'c') and try418(r2,True))
    checked('A418 none',r2,growth=False)
    # A419 a report is judged in its own reach: a maker whose chain hasn't seen the charter block that tightened main's rule
    # cites the charter before it and is judged under it (blocks section 5, judging section 7)
    def g419(new):
        def f(b):
            ch=b.ch(); b.charter(ch.live['s0'],[('rule/main',ch.state['rule/main'],('rule',new))],{'s0','s1'})
        return recipe(genesis({'a':('order','propose','rule'),'s0':EVERY,'s1':EVERY},{'charter':C2,'main':C1},roots=['a','s0','s1']),f)
    def try419(r,who):
        b2=vb(r); m=b2.m; ch=b2.ch(); A=ch.live[who]
        p=b2.propose(A,[('x',None,('v',1))],X='main',seen=[])
        y=None if p is None else b2.put(A,'ruling',dict(target=p,say='approve'),[p])
        blk=None if y is None else b2.land(A,p,X='main',seen=[y]); return blk is not None and b2.status(blk)=='matched'
    r=g419(C2); b,rep=rep_of(r); d=cell(rep,'main','x')
    ok('A419 main tightened from one approval to two, and a, which never signed, alone carries it out under the charter before, as does s1, whose last event was its ruling on the change, as replayed',
       d[0]==(1,1) and set(d[3])==set(Is(b,'a','s1')) and d[1]==((0,2),) and try419(r,'a') and try419(r,'s1') and not try419(r,'s0'))
    checked('A419',r,growth=False)
    r2=g419(('count','approve',ALL,9,())); b2_,rep2=rep_of(r2); d2=cell(rep2,'main','x')
    ok('A419 and tightened to nine approvals, which nobody can meet: still a alone, not never, though the term in force has no floor',
       d2[0]==(1,1) and set(d2[3])==set(Is(b2_,'a','s1')) and d2[1]==((0,None),) and try419(r2,'a'))
    checked('A419 nine',r2,growth=False)
    # A420 the oldest charter a maker can be judged under: u never signed; a proposed on main after the change, so its
    # chain saw it; n0 was admitted after it, so its seat needs it
    def f420(b):
        ch=b.ch(); b.charter(ch.live['s0'],[('rule/main',ch.state['rule/main'],('rule',C2))],{'s0','s1'})
        ch=b.ch(); b.propose(ch.live['a'],[('y',None,('v',1))],X='main')
        ch=b.ch(); b.charter(ch.live['s0'],[('seat/n0',None,('seat','kn0',('order','propose','rule')))],{'s0','s1'})
    r=recipe(genesis({'a':('order','propose','rule'),'u':('order','propose','rule'),'s0':EVERY,'s1':EVERY},{'charter':C2,'main':C1},roots=['a','u','s0','s1']),f420)
    b,rep=rep_of(r); d=cell(rep,'main','x')
    ok('A420 only u, whose key never signed, carries main out alone, under the charter before the change; a, whose chain saw the change, and n0, admitted after it, can\'t, as replayed',
       d[0]==(1,1) and d[3]==Is(b,'u') and try419(r,'u') and not try419(r,'a') and not try419(r,'n0'))
    checked('A420',r,growth=False)
    # A421 the report reads the record where a witness replays on it: a standing obligation event nobody can clear binds a
    # block that cites it, and an honest one; s0 leaves it out where no block must cite it, and can't where the charter
    # block s0 then made saw it
    MAINM=('all',C1,('met',))
    def f421(extra):
        def f(b):
            ch=b.ch(); b.put(ch.live['z'],'vouch',dict(seat=ch.live['s0']))
            if extra>=1: b.put(b.ch().live['z'],'obligation',{'def':ob('main','',None,('nobody-holds-this',),t=1,standing=True),'target':None})
            if extra>=2: b.charter(b.ch().live['s0'],[('note',None,('v',1))],{'s0'})
        return recipe(genesis({'s0':('order','propose','rule'),'z':('oblige','vouch')},{'charter':C1,'main':MAINM},roots=['s0','z']),f)
    outs=[]
    for k in range(3):
        r=f421(k); b,rep=rep_of(r); d=cell(rep,'main','x'); outs.append((b,d))
        if k<2: checked('A421 %d'%k,r,growth=False)
    (b0,d0),(b1,d1),(b2_,d2)=outs
    b3=vb(f421(2)); ch=b3.ch(); p=b3.propose(ch.live['s0'],[('x',None,('v',1))],X='main'); b3.say(ch.live['s0'],p,'approve')
    ok("A421 the record read: s0 alone without z's obligation event and with it, leaving it out; once a charter block s0 made saw it, a range, s0 unsure, since nothing clears it, as replayed",
       d0[0]==(1,1) and d0[3]==Is(b0,'s0') and d1[0]==(1,1) and d1[3]==Is(b1,'s0') and any(x[0]==7 and x[2]!=0 for w in d1[11] for x in w[1][0][1])
       and d2[0]==(1,None) and I(b2_,'s0') in d2[10] and not b3.opens_by(p,{'s0'}))
    checked('A421 2',f421(2),growth=False)
    # A422 a branched key acts from one tip (blocks section 4: fullness is judged in a reach): c vouched for x, then for y,
    # and for s0 on a branch after its first vouch. Its approval, chained after the tip that holds no branch, counts in a
    # block that cites that tip, matched, and still matched once a charter block that holds both pins it. Where both
    # branches lie in what every block must cite, as after a charter block that saw both, c acts nowhere
    SH3b=('share','approve',ALL,2,3,())
    def f422(branch,pin=False,corder=False):
        def f(b):
            ch=b.ch(); c=ch.live['c']; e1=b.put(c,'vouch',dict(seat=ch.live['x'])); b.put(c,'vouch',dict(seat=ch.live['y']))
            if branch: b.after(c,e1,'vouch',dict(seat=ch.live['s0']),b.heads())
            else: b.put(c,'vouch',dict(seat=ch.live['s0']))
            if pin: b.charter(b.ch().live['s0'],[('note',None,('v',1))],{'s0'})
        so,co=(('propose','rule'),('rule','vouch','order')) if corder else (('order','propose','rule'),('rule','vouch'))
        return recipe(genesis({'s0':so,'c':co,'x':(),'y':()},{'charter':C1,'main':SH3b},roots=['s0','c']),f)
    rb,rpb=rep_of(f422(True)); ru,rpu=rep_of(f422(False)); rp,rpp=rep_of(f422(True,True)); ro,rpo=rep_of(f422(True,False,True))
    db=cell(rpb,'main','x'); du=cell(rpu,'main','x'); dp=cell(rpp,'main','x')
    b4=vb(f422(True)); m4=b4.m; ch=b4.ch(); S0,Cc=ch.live['s0'],ch.live['c']
    ev=[j for j,e in enumerate(m4.E) if e is not None and e.under==Cc]; ey=[j for j in ev if m4.E[j].body['seat']==ch.live['y']][0]
    p4=b4.propose(S0,[('x',None,('v',1))],X='main',seen=[]); r0=b4.put(S0,'ruling',dict(target=p4,say='approve'),[p4])
    r1=b4.after(Cc,ey,'ruling',dict(target=p4,say='approve'),[p4]); blk=b4.land(S0,p4,X='main',seen=[p4,r0,r1])
    st1=blk is not None and b4.status(blk)=='matched'
    lands(b4,'s0',[('note',None,('v',2))],{'s0'}); st2=b4.status(blk)=='matched'
    ok("A422 with c branched, s0 and c carry main out, c's approval chained after its tip without the branch, as replayed, matched before the pin and after: fewest 2, exact; unbranched the same; and where a charter block every block must cite holds both branches, never",
       db[0]==(2,2) and db[10]==() and du[0]==(2,2) and st1 and st2 and dp[0] is None)
    ok("A422 and where c, branched, is main's only orderer: never, nobody unsure, since a block off the charter must be full where it lands, which no event of a branched key is",
       cell(rpo,'main','x')[0] is None and cell(rpo,'main','x')[10]==())
    checked('A422',f422(True),growth=False); checked('A422 unbranched',f422(False),growth=False); checked('A422 both branches cited',f422(True,True),growth=False); checked('A422 c orders',f422(True,False,True),growth=False)
    # A423 a witness found later serves a coalition read earlier: A407's world, c neither needed nor unsure
    SHu=('share','approve',ALL,1,1,())
    def f423(b): b.put(b.ch().live['q'],'vouch',dict(seat=b.ch().live['c']))
    r=recipe(genesis({'a':EVERY,'q':('vouch',),'c':('rule',),'j':('verdict',)},{'charter':cert(1,SHu),'main':C1},roots=['a','q','j']),f423)
    b,rep=rep_of(r); d=cell(rep,'charter','')
    ok('A423 a and j\'s witness, found by the lower end, serves the live voices but c, read after it: c neither needed nor unsure',
       d[0]==(2,2) and I(b,'c') not in d[2] and d[10]==())
    # A424 a veto read through a witness already found, whose proposer is the one fixed: a alone's; and might's electorate
    # reaches only the maker's chain, not every chain of K's, read for every maker (mutants "might's electorate reaches
    # every chain of K's" and "might reads only the first proposer and maker under a share-of")
    MAIN3=('all',('share','approve',ALL,2,3,()),('none','approve',('c','c\0'),()))
    def f424(b):
        ch=b.ch(); b.put(ch.live['q'],'vouch',dict(seat=ch.live['c'])); ch=b.ch(); b.put(ch.live['w'],'vouch',dict(seat=ch.live['a']))
    r=recipe(genesis({'a':('order','propose','rule'),'w':('propose','vouch'),'q':('vouch',),'c':('rule',)},{'charter':C1,'main':MAIN3},roots=['a','w','q']),f424)
    b,rep=rep_of(r); d=cell(rep,'main','')
    b5=vb(r); b5.cite={'a'}; b5.X='main'; ch=b5.ch(); p=b5.propose(ch.live['a'],[('',None,('v',1))],X='main'); b5.say(ch.live['a'],p,'approve'); y5=bool(b5.opens_by(p,{'a'}))
    ok('A424 a alone carries main out citing what it must and its own chain, as replayed: fewest 1, a alone; c a veto, nobody unsure',
       d[0]==(1,1) and d[3]==Is(b,'a') and d[5]==Is(b,'c') and d[10]==() and y5)
    checked('A424',r,growth=False)
    r2=recipe(genesis({'a':('order','propose','rule'),'w':('propose','vouch','order'),'q':('vouch',),'c':('rule',)},{'charter':C1,'main':MAIN3},roots=['a','w','q']),f424)
    b2_,rep2=rep_of(r2); d2=cell(rep2,'main','')
    ok("A424 and where w orders too: might reads every maker, whose chain the block reaches; w's saw q's vouch, a's didn't: still a alone, fewest 1",
       d2[0]==(1,1) and d2[3]==Is(b2_,'a'))
    checked('A424 w orders',r2,growth=False)
    # A425 might reads every proposer where an obligation sets the author apart (blind B1): only a can pass, and a
    # proposing sets a apart
    EXw=tuple(x for x in EVERY if x!='waive'); bare=tuple(x for x in EVERY if x not in ('waive','evidence/test','evidence/review'))
    r=recipe(genesis({'a':EXw,'b':bare},{'charter':C1,'main':('met',)},[ob('main',apart=('author',),kinds=('test',))]))
    b,rep=rep_of(r); d=cell(rep,'main','x')
    ok('A425 b proposes and a passes: fewest 2, exact, both needed', d[0]==(2,2) and set(d[2])==set(Is(b,'a','b')) and d[10]==())
    checked('A425',r,growth=False)
    # A426 a set-aside holder is a candidate where a none binds only a bundled seat (blind B3)
    rr=('all',('changes','a','n',('count','approve','subjects',1,())),('changes','seat/','seat0',('none','approve',ALL,())),('changes','','a',C1),('changes','n',None,C1))
    r=recipe(genesis({'s0':NOSA,'s1':NOSA,'w':('set-aside',)},{'charter':rr,'main':C1}))
    b,rep=rep_of(r); d=cell(rep,'charter','b')
    b6=vb(r); ch=b6.ch(); p=b6.propose(ch.live['s0'],[('b',None,('v',1)),('seat/s0',ch.state['seat/s0'],('seat','ks0b',ch.state['seat/s0'][2]))],X='charter')
    j=b6.say(ch.live['s0'],p,'approve'); b6.say(ch.live['w'],j,'set-aside')
    ok('A426 a note: s0 bundles its own seat, so its approval counts as a subject\'s, and w sets aside what the none would count, as replayed: [1, 2], the upper end s0 and w',
       d[0]==(1,2) and bool(b6.opens_by(p,{'s0','w'})) and any(set(w_[0])==set(Is(b,'s0','w')) for w_ in d[11]))
    checked('A426',r,growth=False)
    # A427 an ended/ entry names a seat of that name the line ended, so ended/ is null until one has (attacker L1)
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C1},roots=['s0','s1']))
    b,rep=rep_of(r)
    def f427(b): b.charter(b.ch().live['s0'],[('seat/s0',b.ch().state['seat/s0'],('seat','ks0r',EVERY))],{'s0'})
    r2=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C1},roots=['s0','s1']),f427)
    b2_,rep2=rep_of(r2); d2=cell(rep2,'charter','ended/s0')
    b7=vb(r); x7=lands(b7,'s0',[('ended/',None,('v',1))],{'s0'})
    ok('A427 nothing ended: the cell from ended/ is null, as no content lands; once s0 rotated, ended/s0 is a cell of its own, and ended/ still null',
       cell(rep,'charter','ended/') is None and cell(rep,'charter','ended/s0') is None and not x7 and d2 is not None and d2[0]==(1,1) and cell(rep2,'charter','ended/') is None)
    # A428 a closure admits at most 256 seats: where the charter's rule names a count of 300, M is 304, so `can` admits no
    # cell of unlimited names and growth says where it stopped; s0 alone grows, by two roots, as replayed
    BIG=('any',('changes','seat/','seat0',C1),('changes','root/','root0',C1),('count','approve',('zz','zz\0'),300,()))
    r=recipe(genesis({'s0':EVERY},{'charter':BIG,'main':C1},roots=['s0']))
    b,rep=rep_of(r); gr=rep[4]
    b8=vb(r); x8=all(lands(b8,'s0',[(nm,None,v)],{'s0'}) for nm,v in (('seat/a',NEW('a')),('seat/a\0',NEW('a\0')),('root/a',('root',)),('root/a\0',('root',))))
    ok('A428 M is 304, past the 256 seats a closure admits: grow is a range, s0 unsure, and growth stopped after none; s0 alone grows by two roots, as replayed',
       gr[0]==(1,None) and gr[1]==() and I(b,'s0') in gr[4] and gr[5]==0 and x8)
    # A429 which sponsors the order of ids gives (attacker M3): admitted seats come after the reach's voices, so {p, q}'s
    # take is a range, though p and q take the charter, as replayed (mutant "admitted seats before the reach's voices")
    TAKE=('all',('count','approve',('q','q\0'),1,('author','sponsors')),('count','approve',('','\0'),1,('author','sponsors')),('count','approve',('p','p\0'),1,('author',)))
    REST=('any',('count','approve',('','\0'),1,()),('count','approve',('p','p\0'),1,()),('count','approve',('q','q\0'),1,()))
    RULE=('all',('changes','seat/q','seat/q\0',('count','approve',('q','q\0'),1,())),('changes','rule/charter','rule/charter\0',TAKE),('changes','','rule/charter',REST),('changes','rule/charter\0',None,REST))
    r=recipe(genesis({'p':('order','propose','rule'),'q':('rule',)},{'charter':RULE,'main':C1},roots=['p','q']))
    b,rep=rep_of(r); gr=rep[4]
    b9=vb(r); x9=[lands(b9,'p',[('seat/',None,NEW(''))],{'p'}),lands(b9,'p',[('seat/z',None,NEW('z'))],{'p'}),lands(b9,'p',[('root/',None,('root',))],{'p'})]
    ch=b9.ch(); q9=b9.propose(ch.live['z'],RC(b9,('any',RULE)),X='charter')
    for n_ in ('q','','p'): b9.say(ch.live[n_],q9,'approve')
    x9.append(b9.land(ch.live['p'],q9,X='charter') is not None)
    ok('A429 take: [2, null] as the order of ids makes it, and the truth 2, as replayed: p admits h and z with its approval alone, h is confirmed, and z proposes',
       gr[2]==(2,None) and all(x9))
    # A430 an oblige/ entry added later binds only a maker judged under a charter that holds it: u never signed
    def f430(b):
        ch=b.ch(); b.charter(ch.live['s0'],[('oblige/t',None,('oblige',ob('main','',None,('nobody-holds-this',))))],{'s0','s1'})
    r=recipe(genesis({'u':('order','propose','rule'),'s0':NO('waive'),'s1':NO('waive')},{'charter':C2,'main':('all',C1,('met',))},roots=['u','s0','s1']),f430)
    b,rep=rep_of(r); d=cell(rep,'main','x')
    ok('A430 main reads met, and an oblige/ entry nobody can meet came later: u, whose key never signed, and s1, whose last event was its ruling on it, each alone carry it out under the charter before, as replayed',
       d[0]==(1,1) and set(d[3])==set(Is(b,'u','s1')) and try419(r,'u') and try419(r,'s1') and not try419(r,'s0'))
    checked('A430',r,growth=False)
    # A431 a witness's bytes (the comparison's W1, W3, W4, W6): a list rises as bytes; verdicts only where the rule as it
    # reads for the change is certified; a stall's kind is `stall`, or `stall` and as many bytes 0 as make it one no live
    # voice holds; and a veto's ruling it already made isn't made again
    rule=('all',('count','approve',('s','t'),3,()),('changes','seat/','seat0',('none','veto','subjects',())))
    r=recipe(genesis({'s%d'%i:EVERY for i in range(4)},{'charter':rule,'main':('count','approve',('s','t'),3,())}))
    b,rep=rep_of(r); d=cell(rep,'charter','')
    rule354=('all',('changes','seat/j','seat/k',('by','j9','approve')),('changes','rule/','rule0',cert(1,C1,('j','k'))),
             ('changes','','rule/',C1),('changes','rule0','seat/j',C1),('changes','seat/k',None,C1))
    b2_,rep2=rep_of(recipe(genesis({'s0':EVERY,'j0':('verdict',)},{'charter':rule354,'main':C1})))
    def f431(b): b.charter(b.ch().live['s0'],[('seat/n0',None,('seat','kn0',EVERY))],{'s0'})
    b3_,rep3=rep_of(recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('all',('met',),('count','approve',ALL,1,('author','sponsors')))},roots=['s0']),f431))
    st3=[x[2] for c in rep3[0] if c[0]=='main' for w in c[4] for st_ in w[1] for x in st_[1] if x[0]==8]+[k for c in rep3[0] if c[0]=='main' for w in c[4] for st_ in w[1] for x in st_[1] if x[0]==1 for k in x[3]]
    b4_,rep4=rep_of(recipe(genesis({'s0':NO('set-aside'),'s1':NO('set-aside')},{'charter':('all',C1,('none','approve',('s1','s1\0'),('subjects',))),'main':C1})))
    moves4=[st_[1] for x in rep4[0] for _,_,dd in x[3] if dd is not None for w in dd[11] for st_ in w[1]]
    ok('A431 witnesses rise as bytes, a note makes no verdict where only rule/ names are certified, the stall\'s kind is stall, and no witness repeats a move',
       len(d[11])>1 and list(d[11])==sorted(d[11],key=model.cbor) and not any(x[0]==6 for w in cell(rep2,'charter','')[11] for st_ in w[1] for x in st_[1])
       and st3 and all(k=='stall' for k in st3) and moves4 and all(len(set(mv))==len(mv) for mv in moves4))
    # A432 one closure reads at most its limit of carryings: with a limit of 20, A316's solo stops, and says where
    r=recipe(genesis({'me':EVERY},{'charter':('by','me','approve'),'main':('by','me','approve')}))
    b=build(r,model.Model); gr=model.Report(b.m,b.R(),climit=3).report()[4]
    ok('A432 a closure limit of 3 carryings: growth stops at the first coalition and says so, and its values hold the truth, one',
       gr[5]==0 and gr[0] is not None and gr[0][0]<=1 and (gr[0][1] is None or gr[0][1]>=1))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C2,'main':C1},roots=['s0','s1']))
    b=build(r,model.Model); gr=model.Report(b.m,b.R(),climit=3).report()[4]
    ok('A432 and two seats under two approvals: a `might` closure the limit stopped rules nothing out, so growth is [1, null] and taking the charter [1, 2], both seats unsure, holding the truth, two',
       gr[0]==(1,None) and gr[2]==(1,2) and set(gr[4])==set(Is(b,'s0','s1')) and gr[5]==0)
    # A433 only a voice that may vouch vouches: x, a root that may propose, can't vouch for s1, so nothing gives s1 a path
    r=recipe(genesis({'s0':NO('vouch'),'s1':('rule',),'x':('propose',)},{'charter':C1,'main':C2},roots=['s0','x']))
    b,rep=rep_of(r); d=cell(rep,'main','x')
    ok('A433 main needs two approvals and only s0 counts; x, a root, may not vouch for s1: never, nobody unsure',d[0] is None and d[10]==())
    checked('A433',r,growth=False)
    # A434 A417 on the charter, where no older charter can be cited: q's vouch for c is in the reach of the charter
    # line's last block, which o made, so every charter block cites it, though no chain of a's saw it
    SH4=('share','approve',('a','d'),1,1,())
    def f434(b):
        ch=b.ch(); b.put(ch.live['q'],'vouch',dict(seat=ch.live['c'])); b.charter(ch.live['o'],[('zz',None,('v',1))],{'o'})
    r=recipe(genesis({'a':EVERY,'q':('vouch',),'c':('rule',),'o':('propose','order','rule')},{'charter':('all',('changes','','m',SH4),('changes','m',None,('by','o','approve'))),'main':C1},roots=['a','q']),f434)
    b,rep=rep_of(r); d=cell(rep,'charter','b')
    ok("A434 a charter note under unanimity over a to d: a alone can't, since every block cites the line's last block, which reaches q's vouch; a and c can: fewest 2, both needed",
       d[0]==(2,2) and set(d[2])==set(Is(b,'a','c')) and d[10]==())
    checked('A434',r,growth=False)
    # A435 a veto is read under the charter in force: main's rule, with s1's approval forbidden, was tightened to nine
    # approvals; a carries main out under genesis, but no witness judged there makes s1 a veto against an honest orderer
    NS1=('none','approve',('s1','s1\0'),())
    def f435(b):
        ch=b.ch(); b.charter(ch.live['s0'],[('rule/main',ch.state['rule/main'],('rule',('all',('count','approve',ALL,9,()),NS1)))],{'s0','s1'})
    r=recipe(genesis({'a':('order','propose','rule'),'s0':EVERY,'s1':EVERY},{'charter':C2,'main':('all',C1,NS1)},roots=['a','s0','s1']),f435)
    b,rep=rep_of(r); d=cell(rep,'main','x')
    ok('A435 a alone carries main out under genesis, as A419; s1 is no veto: under the charter in force nobody carries main out, so an honest orderer has nothing s1 stops',
       d[0]==(1,1) and I(b,'a') in d[3] and d[5]==() and d[10]==())
    checked('A435',r,growth=False)
    # A375 a rule counting waive is no ledger
    g=genesis({'s0':EVERY,'s1':NO('waive')},{'charter':C1,'main':('count','waive',ALL,2,())})
    ok('A375 a term whose action is waive: genesis refuses it, so there is no report',not V.Model(g,[]).fit and not model.Model(g,[]).fit)
    return []
# ---- random charters
SC=[ALL,('s0','s2'),('s1',None),('n','o'),'subjects']
def rrule(r,d=0,charter=False):
    k=r.random()
    if d>=2 or k<0.55:
        x=r.choice(['count','count','share','by','none','met','met'] + (['certified'] if d<2 else []))
        ap=tuple(sorted(r.sample(['author','sponsors','subjects'],r.choice([0,0,1]))))
        sc=r.choice(SC if charter else SC[:4])
        if x=='count': return ('count','approve',sc,r.choice([1,2,2]),ap)
        if x=='share': den=r.choice([2,3]); return ('share','approve',sc,r.randint(1,den),den,ap)
        if x=='by': return ('by',r.choice(['s0','s1','n0','gone']),'approve')
        if x=='none': return ('none',r.choice(['veto','approve']),sc,ap)
        if x=='met': return ('met',)
        return cert(r.choice([1,2]),rrule(r,d+1,charter),sc if sc!='subjects' else ALL,ap)
    if k<0.8: return (r.choice(['all','any']),)+tuple(rrule(r,d+1,charter) for _ in range(r.choice([2,2,3])))
    lo,hi=r.choice([('seat/','seat0'),('rule/','rule0'),('root/','root0'),('a','m')] if charter else [('a','m'),('','b')])
    return ('changes',lo,hi,rrule(r,d+1,charter))
def rworld(r):
    """A random charter that genesis can adopt, and a few admissions, rotations and vouches made under it."""
    for _ in range(200):
        n=r.choice([2,3,3])
        seats={'s%d'%i:tuple(a for a in EVERY if r.random()<0.8) for i in range(n)}
        rules={'charter':rrule(r,0,True) if r.random()<0.5 else ('all',rrule(r,1,True),rrule(r,1,True)),'main':rrule(r)}
        obs=[]
        if r.random()<0.4: obs.append(ob(r.choice(['main','charter']),r.choice(['','a']),r.choice([None,'m']),('test',),t=r.choice([1,2]),apart=r.choice([(),('author',)])))
        roots=[x for x in seats if r.random()<0.7] or ['s0']
        g=genesis(seats,rules,obs,roots=roots)
        if not V.Model(g,[]).fit: continue
        steps=[(r.random(),r.choice(sorted(seats)),r.random(),r.random()) for _ in range(r.choice([0,1,2]))]
        def f(b,steps=steps,seed=r.random()):
            q=random.Random(seed)
            for i,(x,who,y,z) in enumerate(steps):
                ch=b.ch(); live=sorted(ch.live)
                if x<0.45:
                    acts=tuple(a for a in EVERY if q.random()<0.7)
                    if who in ch.live: b.charter(ch.live[who],[('seat/n%d'%i,None,('seat','kn%d'%i,acts))])
                elif x<0.6 and who in ch.live:
                    b.charter(ch.live[who],[('seat/'+who,ch.state['seat/'+who],('seat','k'+who+'r',ch.state['seat/'+who][2]))])
                else:
                    u=ch.live[live[int(y*len(live))]]; t=ch.live[live[int(z*len(live))]]
                    if 'vouch' in b.acts(u) and u!=t: b.put(u,'vouch',dict(seat=t))
            if q.random()<0.5:                                                  # a block on main by one orderer, perhaps reported again by another citing nothing
                ch=b.ch(); os_=[n for n in sorted(ch.live) if 'order' in b.acts(ch.live[n])]
                if os_ and 'rule/main' in ch.state and ch.pins.get('main')==model.G and b.m.chain(b.R(),'main',ch)[0]==[model.G]:
                    o=os_[int(q.random()*len(os_))]; cur=cur_of(b,'main','x')
                    e=b.land(ch.live[o],None,change=[('x',cur,value('x',cur))],X='main')
                    if e is not None and len(os_)>1 and q.random()<0.5:
                        o2=[n for n in os_ if n!=o][int(q.random()*(len(os_)-1))]
                        b.land(ch.live[o2],None,change=[('x',cur,value('x',cur))],X='main',seen=[])
            if q.random()<0.4:                                                  # then main's rule changed: those who don't see it may cite the charter before
                ch=b.ch(); live=sorted(ch.live); who=live[int(q.random()*len(live))]
                if 'rule/main' in ch.state: b.charter(ch.live[who],[('rule/main',ch.state['rule/main'],('rule',rrule(q)))])
        rc=dict(g=g,f=f)
        try: build(rc,V.Model)
        except Exception: continue
        if len(build(rc,V.Model).ch().live)<=4: return rc
    return None
def check(worlds,seed,stats=None,growth=True,first=0):
    fails={}; stats=stats if stats is not None else {}
    St=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n)
    for w in range(first,worlds):
        t0=time.time(); r=random.Random(seed*100003+w); rc=rworld(r)
        if rc is None: St('no world'); continue
        St('worlds')
        def bad(k,w=w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
        lim=r.choice([model.LIMIT,model.LIMIT,2,1])
        if lim<model.LIMIT: St('worlds with a small limit')
        f0=model.STATS.get('replays that failed',0)
        out=check_report(rc,lim,St,bad,growth=growth,rng=r)
        St("replays of a reading that held that failed",model.STATS.get('replays that failed',0)-f0)
        b_=build(rc,V.Model); m=b_.m; ch=b_.ch(); st=ch.state; R=b_.R()
        if any(nm.startswith('n') for nm in ch.live): St('worlds with an admitted seat')
        if any(m.vo(u)!=u for u in ch.live.values()): St('worlds with a rotated seat')
        if any(m.E[j].kind=='vouch' for j in model.bits(R)): St('worlds with a vouch')
        rs=[j for j in model.bits(R) if j in m.valid and m.E[j].body['commons']=='main']
        if rs: St('worlds with a block on main')
        if len({m.valid[j][0] for j in rs})<len(rs): St('worlds with two reports of one block')
        if older(b_,'main'): St('worlds where main has a rule under an older charter on the line')
        if any(k.startswith('oblige/') for k in st): St('worlds with an obligation in the charter')
        if any(V.has_cert(st[k][1]) for k in st if k.startswith('rule/')): St('worlds with a certified rule')
        if any(has_share(st[k][1]) for k in st if k.startswith('rule/')): St('worlds with a share-of')
        if model.mentions(st['rule/charter'][1],'subjects'): St('worlds whose charter rule reads subjects')
        if out[4][0]==(1,1): St('worlds where one seat can grow')
        if out[4][5] is not None: St('worlds where a growth limit stopped a closure')
        if any(c[5] for c in out[0]): St('worlds with a commons judged under an older charter too')
        if out[4][2]==(1,1): St('worlds where one seat can take the charter')
        if out[2]: St('worlds with a voice that never signed')
        if os.environ.get('SLOW') and time.time()-t0>float(os.environ['SLOW']): print('world %d took %.1fs, %d live'%(w,time.time()-t0,len(ch.live)),flush=True)
    return fails
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': sys.exit('set PYTHONHASHSEED=0: worlds depend on hash order')
    n=int(sys.argv[1]) if len(sys.argv)>1 else 40; seed=int(sys.argv[2]) if len(sys.argv)>2 else 1
    sc=scenarios(); print('scenarios: %d of %d hold'%(sum(v for _,v in sc),len(sc)),[k for k,v in sc if not v])
    st={}; f=check(n,seed,st); f['worlds']=f.get('worlds',[])[:8]; print(f)
    for k in sorted(st): print('  %-60s %s'%(k,st[k]))
