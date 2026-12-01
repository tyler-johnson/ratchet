"""The rules of docs/strength.md, draft 5: the strength report, and question 7 of a proof. Built on
research/proofs/model.py, loaded as it is into a private copy (which loads the verdicts, judging and blocks models the same
way), so nothing there changes. Question 7 is taught to that copy only: its question form, its answer and its checker.

The report is a function of a reach: the charter in force there, genesis, the graph (sponsors at admission, full vouches,
roots), which live keys have signed and which have branched, and off the charter the older charter blocks a maker may
still be judged under (Report.worlds). Its readings read no evidence, ruling, obligation event or proposal; `can`'s
witnesses replay on the reach as it is, so the record binds them. Its world for a decision is one change in one cell of
a commons' names, judged under one charter, and a coalition K of live voices who alone act: one of them proposes it,
perhaps with rotations of their own seats in the same change; they make every ruling, pass, waiver and verdict they may,
the rulings a `none` would count only where one of them can set them aside; they vouch as they choose; and one of them
makes the block, choosing what it cites beyond what it must (off the charter, reporting its commons' blocks again where
that lacks the head), as its judges do.

Where K's choices aren't monotone, the report reads them two ways (section 4). `can` is a certificate: a strategy whose
reading holds is replayed, its events put on a copy of the reach in the verdicts model (Book, enact), and kept only where
the decision opens for its maker's block; the events are its witness, which the report carries. `might` is a relaxation
by construction, every term of it monotone in the world, so whatever it says K can't do, K can't (lemma 1). A value both
readings agree on is exact; one they part on is a range or `unsure`.

Growth and capture (section 7) are a closure: K admits seats (every capability, a key it holds) in the cells it can,
confirms roots, and rotates the seats it can into keys it holds, until nothing more opens; then it changes the charter's
rule or not. `can` follows up to nine orders, each step replayed and landed as it is taken, and tries the change of the
charter's rule after every step; `might` takes every step it might, twice (lemma 2), and counts electorates in the reach
as it was. Growth stops reading closures past GLIMIT carryings, stops a closure past CLIMIT, admits at most GSEATS seats
in one `can` closure, and says where it stopped.

The model's capabilities are the judging model's: a seat's entry lists actions, each on every name of every commons, and
`rule` stands for every opaque `rule/<action>`. The text's regional capabilities are the same tests on ranges; the model
can't express them, so they are listed in strength.md section 14 for the kernel's cases."""
import copy, importlib.util, itertools, math, os, sys, types
_p=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','proofs','model.py')
P=types.ModuleType('proofs'); P.__file__=_p; exec(compile(open(_p).read(),_p,'exec'),P.__dict__)
V,J,B=P.V,P.J,P.B
def _load(name,path,as_model):
    spec=importlib.util.spec_from_file_location(name,path); m=importlib.util.module_from_spec(spec)
    keep=sys.modules.get('model'); sys.modules['model']=as_model
    try: spec.loader.exec_module(m)
    finally: sys.modules['model']=keep
    return m
VS=_load('strength_verdicts_sim',os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','verdicts','sim.py'),V)   # its Book makes events
G,Ev,bits,inr,D,oid,ALL=P.G,P.Ev,P.bits,J.inr,J.D,J.oid,P.ALL
UNK,UNKLINE=P.UNK,P.UNKLINE
LIMIT=4096                                                  # sets of voices the search tries for one decision (section 6)
STATS={}                                                    # counts the sims read: replays of a reading that held that failed
GLIMIT=5000                                                 # carryings growth's closures read before a coalition's are run (section 7)
CLIMIT=1000                                                 # carryings one closure reads before it stops (section 7)
GSEATS=256                                                  # seats one `can` closure admits in all (section 7)
NAMECAP=1024                                                # formats caps a name at 1 KiB
FAMILIES=('commons/','ended/','lifted/','oblige/','root/','rule/','seat/')
EXACT=('kernel','rule/charter','sealed')
TERMS=('count','share','by','none','obligation','certified')
SPECIAL=('waive','set-aside')
POWERS=(('rule/set-aside','set-aside'),('rule/waive','waive'),('oblige','oblige'))   # an action anywhere, as the text and the model name it
def after(p): return p[:-1]+chr(ord(p[-1])+1)               # the end of a prefix's range: 'seat/' -> 'seat0'
def cbor(x):
    """Deterministic bytes of a value of section 9: an unsigned integer, a byte string (names, ids, actions and kinds),
    null, a bool, or an array. Witnesses in a list, and voices in a citation, rise as these bytes."""
    def head(t,n):
        if n<24: return bytes([t<<5|n])
        for k,ai in ((1,24),(2,25),(4,26),(8,27)):
            if n<256**k: return bytes([t<<5|ai])+n.to_bytes(k,'big')
    if x is None: return b'\xf6'
    if x is True: return b'\xf5'
    if x is False: return b'\xf4'
    if isinstance(x,int): return head(0,x)
    if isinstance(x,str): b=x.encode('utf-8'); return head(2,len(b))+b
    if isinstance(x,(tuple,list)): return head(4,len(x))+b''.join(cbor(y) for y in x)
    raise TypeError(x)
def ends(r,out):
    """Every end of every `changes` range in a rule, certified terms' rules included."""
    if r[0] in('all','any'): [ends(x,out) for x in r[1:]]
    elif r[0]=='changes': out.update(x for x in r[1:3] if x is not None); ends(r[3],out)
    elif r[0]=='certified': ends(r[4],out)
    return out
def scopes(r,out):
    """Every end of every seat range a term reads: count, share-of, none and certified."""
    if r[0] in('all','any'): [scopes(x,out) for x in r[1:]]
    elif r[0]=='changes': scopes(r[3],out)
    elif r[0] in('count','share','none','certified'):
        sc=r[1] if r[0]=='certified' else r[2]
        if sc!='subjects': out.update(x for x in sc if x is not None)
        if r[0]=='certified': scopes(r[4],out)
    return out
def bynames(r,out):
    """Every seat name a `by` term names."""
    if r[0] in('all','any'): [bynames(x,out) for x in r[1:]]
    elif r[0]=='changes': bynames(r[3],out)
    elif r[0]=='certified': bynames(r[4],out)
    elif r[0]=='by': out.add(r[1])
    return out
def mentions(r,word):
    """Whether any term of a rule names a word as its seats or in its apart: `subjects`, or `sponsors`."""
    if r[0] in('all','any'): return any(mentions(x,word) for x in r[1:])
    if r[0]=='changes': return mentions(r[3],word)
    if r[0]=='certified': return r[1]==word or word in r[3] or mentions(r[4],word)
    if r[0] in('count','share','none'): return r[2]==word or word in r[-1]
    return False
def terms_of(r,out):
    if r[0] in('all','any'): [terms_of(x,out) for x in r[1:]]
    elif r[0]=='changes': terms_of(r[3],out)
    else:
        out.append(r)
        if r[0]=='certified': terms_of(r[4],out)
    return out
def counted_anywhere(r):
    """The actions a `count`, `share-of` or `by` term anywhere in a rule counts: whose rulings make sponsors (judging section 5)."""
    return {t[2] if t[0]=='by' else t[1] for t in terms_of(r,[]) if t[0] in('count','share','by')}
def finite(lo,hi):
    """How many names [lo, hi) holds, or None where they are unlimited: hi is lo followed by k zero bytes, or it isn't."""
    if hi is None or not hi.startswith(lo) or len(hi)==len(lo) or set(hi[len(lo):])!={'\0'}: return None
    return len(hi)-len(lo)
# ---- counting, with voices that stand for many (section 7)
def flow(E,roots,S,gone,cap):
    """The largest number of paths from roots to S that share no voice, a voice of capacity c standing for c voices:
    a flow with each voice split in two, augmenting by the bottleneck."""
    S=set(S)-gone; nodes=({x for e in E for x in e}|set(roots)|S)-gone; c={}; adj={}
    def add(a,b,k): c[a,b]=c.get((a,b),0)+k; c.setdefault((b,a),0); adj.setdefault(a,set()).add(b); adj.setdefault(b,set()).add(a)
    for v in nodes: add(('i',v),('o',v),cap.get(v,1))
    for a,b in E:
        if a in nodes and b in nodes and a!=b: add(('o',a),('i',b),10**9)
    for r in set(roots)-gone:
        if r in nodes: add('s',('i',r),cap.get(r,1))
    for v in S: add(('o',v),'t',cap.get(v,1))
    f=0
    while True:
        par={'s':None}; q=['s']
        for u in q:
            for w in sorted(adj.get(u,()),key=repr):
                if c[u,w]>0 and w not in par: par[w]=u; q.append(w)
        if 't' not in par: return f
        path=[]; v='t'
        while par[v] is not None: path.append((par[v],v)); v=par[v]
        k=min(c[e] for e in path)
        for a,b in path: c[a,b]-=k; c[b,a]+=k
        f+=k
def hyp(name,i): return ('hyp',name,i)
def is_hyp(v): return v[0]=='hyp'
def rep(v): return not(is_hyp(v) and v[2]==1)              # one seat stands for the rest of its admitted cell
def key_of(I):
    """Voices in rising order of id: the reach's voices by seat id as bytes, then the seats a coalition admitted, by their
    cell's first name, the cell's first seat before the rest."""
    return lambda v: (1,v[1],v[2]) if is_hyp(v) else (0,I(v))
class World:
    """The voices of a reach and what they hold, and the counting graph; and the same after a coalition's admissions,
    rotations, confirmations and vouches (section 7). Voices are the judging model's, named by the seat that began them; a
    seat a coalition admitted is ('hyp', name, i): i 0 the one at the cell's first name, 1 the rest of the cell, standing
    for as many as `cap` says. E is the reach's graph and the admissions' sponsorships; Esp its sponsorships alone;
    vouched the coalition's own vouches so far, which stay. E0, Esp0, roots0 and real are the reach's, which `might`
    counts electorates on."""
    def __init__(s,m,R):
        s.m=m; ch=s.ch=m.line(R); s.state=ch.state; E,roots=m.graph(R,ch)
        s.E=s.E0=frozenset(E); s.roots=s.roots0=frozenset(roots)
        s.Esp=s.Esp0=frozenset((a,t) for c in m.path(ch)[1:] for t,sp in c.sponsors.items() for a in sp)
        vj={j:(m.vo(m.seat_of(j)),m.vo(m.E[j].body['seat'])) for j in bits(R) if m.E[j].kind=='vouch' and m.level(j,R,ch)==2}
        s.vouches=frozenset(vj.values()); s.vj=vj; s.R=R; s.outs=frozenset(a for a,_ in s.E0)
        s.at={nm:m.vo(x) for nm,x in ch.live.items()}; s.nm={v:nm for nm,v in s.at.items()}
        s.live=frozenset(s.at.values()); s.real=s.live; s.up=frozenset(); s.cap={}
        s.spons={v:frozenset(m.admitted(v,ch)) for v in s.live}; s.apart_spons=dict(s.spons); s.most_spons=dict(s.spons)
        s.vouched=frozenset(); s.full=False; s.persist=False; s.mustm={}
        s.I=P.ids_of(m); s.key=key_of(s.I); s.memo={}; s.bk=None
        seqs={}; evs={}
        for j in bits(R):
            if m.E[j] is not None: seqs.setdefault(m.E[j].under,[]).append(m.E[j].seq); evs.setdefault(m.E[j].under,[]).append(j)
        s.point={}; s.chainm={}; lastev={}
        for nm,v in s.at.items():
            u=ch.live[nm]; pt,_=points_of(m,evs.get(u,[]),s.I)
            s.point[u]=pt; s.chainm[v]=m.reach[pt] if pt is not None else 0       # where its events chain on: its last event, or a branched key's clean tip of lowest id
            if u in evs: lastev[v]=max(evs[u])
        s.branched=frozenset(v for nm,v in s.at.items() if len(seqs.get(ch.live[nm],()))!=len(set(seqs.get(ch.live[nm],()))))   # two events of one seq
        s.vjall=dict(vj)                                                         # and a branched key's vouches after the branch, full where a block cites one tip
        for v in s.branched:
            for j in evs.get(ch.live[s.nm[v]],()):
                if m.E[j].kind=='vouch' and j not in vj and m.level(j,R,ch)>=1: s.vjall[j]=(v,m.vo(m.E[j].body['seat']))
        s.bvouch=frozenset(e for j,e in s.vjall.items() if j not in vj)
        s.ended=frozenset(x[2] for c in m.path(ch) for x in getattr(c,'ends',{}))   # names of the seats ended on the line, which an `ended/` entry may name
        held={a[9:] for nm in s.at for a in m.grants[ch.live[nm]]['acts'] if a.startswith('evidence/')}
        s.nobody='stall'
        while s.nobody in held: s.nobody+='0'                                      # the kind of a stall's obligation: one no live voice holds
        mk=getattr(ch,'reach',0) or 0
        s.stuck=frozenset(v for nm,v in s.at.items() if (lambda q: len(q)!=len(set(q)))([m.E[j].seq for j in evs.get(ch.live[nm],()) if (mk>>j)&1]))   # both branches in what every block must cite: no event of it is full again
        s.glob=s; s.cid=ch.at; s.able=s.live-s.stuck                      # the reach's own world; under an older charter (section 2) its world
        s.makerok=s.able-s.branched                                              # off the charter a maker's block must be full where it lands, which no fork of its key is; a charter block needs no such thing (blocks section 3)
        ht=lambda R_: m.line(R_).height
        s.lb={v:0 if ch.live[nm][1]==G else m.blocks[ch.live[nm][1]].height for nm,v in s.at.items()}   # the oldest charter its seat lets it act under
        s.lbm={v:max(s.lb[v],ht(m.reach[lastev[v]]) if v in lastev else 0) for v in s.live}   # and as a maker, whose whole chain its block reaches
    def seats(s,v,bk):
        """The seats on the replay book that a voice acts under, with how a witness names each: a voice of the reach by its
        id; a seat the coalition admitted by its name, every seat of its cell for the one that stands for the rest."""
        live=bk.ch().live
        if is_hyp(v):
            nms=[v[1]] if v[2]==0 else [v[1]+'\0'*i for i in range(1,s.cap.get(v,1)+1)]
            return [(live[x],(x,)) for x in nms]
        return [(live[s.nm[v]],s.I(v))]
    def copy(s):
        w=World.__new__(World); w.__dict__.update(s.__dict__); w.memo={}; w.at=dict(s.at); w.nm=dict(s.nm); w.cap=dict(s.cap)
        w.spons=dict(s.spons); w.apart_spons=dict(s.apart_spons); w.most_spons=dict(s.most_spons); return w
    def must(s,X):
        """The vouches every block on commons X judged under this world's charter must cite: those in that charter block's
        reach. Off the charter a block needs some report of X's head, and its maker may report X's blocks again itself
        (blocks section 5), so no other report is a must. Others' vouches outside it a block may leave out."""
        if X not in s.mustm:
            mask=getattr(s.ch,'reach',0) or 0
            s.mustm[X]=frozenset(e for j,e in s.vj.items() if (mask>>j)&1)
        return s.mustm[X]
    def droppable(s,X): return bool(s.vouches-s.must(X))
    def obl_record(s,X):
        """Whether the record holds an obligation a block of X may leave out: an `obligation` event on X outside the
        charter block's reach, or, off the charter, a proposal on X that lists a standing obligation of its own."""
        if X=='charter': return False
        k=('oblrec',X)
        if k not in s.mustm:
            m=s.m; mask=getattr(s.ch,'reach',0) or 0
            s.mustm[k]=any(m.E[j] is not None and ((m.E[j].kind=='obligation' and not (mask>>j)&1 and D(m.E[j].body['def'])['commons']==X)
                or (m.E[j].kind=='proposal' and m.E[j].body.get('commons')==X and any(D(d).get('standing') for d in m.E[j].body.get('obliges',())))) for j in bits(s.R))
        return s.mustm[k]
    def name(s,v): return s.nm[v]
    def has(s,v,a,orig=False):
        """Whether a voice holds an action, on the names in question. A seat a coalition admitted or rotated into a key
        it holds holds every one; orig: as the reach has it."""
        if is_hyp(v) or (v in s.up and not orig): return True
        x=s.m.grants[s.seat_of(v)]['acts']
        if a.startswith('rule/'): a=a[5:] if a[5:] in SPECIAL else 'rule'
        return a in x
    def kinds(s,v):
        if is_hyp(v) or v in s.up: return None                                  # every kind
        return {a[9:] for a in s.m.grants[s.seat_of(v)]['acts'] if a.startswith('evidence/')}
    def seat_of(s,v): return s.ch.live[s.nm[v]]
    def count(s,S,gone=frozenset(),E=None,roots=None):
        E=s.E if E is None else E; roots=s.roots if roots is None else roots
        key=(E,roots,frozenset(S),frozenset(gone))
        if key not in s.memo: s.memo[key]=flow(E,roots,key[2],key[3],s.cap)
        return s.memo[key]
    # ---- what a coalition's steps change
    def admit(s,lo,n,sponsors,apart,most):
        """Seats admitted at the free names of a cell: one at its first name, and the rest, n in all, each holding every
        capability, with edges from `sponsors`; set apart as its sponsors, `apart`, or at most `most`; live, no root."""
        w=s.copy(); h=[hyp(lo,0)]+([hyp(lo,1)] if n>1 else [])
        if n>1: w.cap[hyp(lo,1)]=n-1
        ed={(a,x) for a in sponsors for x in h}
        w.E=frozenset(s.E|ed); w.Esp=frozenset(s.Esp|ed); w.live=s.live|set(h); w.at[lo]=h[0]
        for x in h: w.nm[x]=lo; w.spons[x]=frozenset(sponsors); w.apart_spons[x]=frozenset(apart); w.most_spons[x]=frozenset(most)
        return w,h
    def confirm(s,vs):
        w=s.copy(); w.roots=s.roots|set(vs); return w
    def rotate(s,v):
        w=s.copy(); w.up=s.up|{v}; return w
    def vouch(s,C):
        w=s.copy(); w.vouched=s.vouched|internal(s,C); return w
def internal(w,C):
    """Every vouch a coalition's voices may make for one another."""
    return frozenset((u,x) for u in C if w.has(u,'vouch') for x in C if u!=x)
class Change:
    """A change of a commons: its names, the rule as it reads for them, its subjects and the obligations that bind it."""
    def __init__(s,w,X,names,subj=None):
        s.w=w; s.X=X; s.names=tuple(names); s.n=names[0]; st=w.state; r=st.get('rule/'+X); s.rule=None if r is None else r[1]
        if subj is None:
            subj={w.at[x[5:]] for x in names if X=='charter' and x.startswith('seat/') and x[5:] in w.at}
        s.subj=frozenset(subj)
        s.obs=sorted({(oid(v[1]),v[1]) for k,v in st.items() if k.startswith('oblige/') and D(v[1])['commons']==X and any(inr(x,D(v[1])['lo'],D(v[1])['hi']) for x in names)})
        s.leaves=[]; s.flags=set()
        if s.rule is not None: s.walk(s.rule)
        for t in s.leaves:
            if t[0]=='obligation': s.flags|=set(D(t[2])['apart'])
        s.cert=any(t[0]=='certified' for t in s.leaves); s.share=any(t[0]=='share' for t in s.leaves)
        s.met=s.rule is not None and s.reads_met(s.rule)
    def binds(s,lo,hi): return any(inr(x,lo,hi) for x in s.names)
    def reads_met(s,r):
        if r[0] in('all','any'): return any(s.reads_met(x) for x in r[1:])
        if r[0]=='changes': return s.binds(r[1],r[2]) and s.reads_met(r[3])
        if r[0]=='certified': return s.reads_met(r[4])
        return r[0]=='met'
    def walk(s,r):
        """The rule as it reads for these names: its leaves in order, a `changes` that misses every name left out, `met`
        read as each obligation that binds them; and which `apart` flags it uses."""
        op=r[0]
        if op in('all','any'): [s.walk(x) for x in r[1:]]
        elif op=='changes':
            if s.binds(r[1],r[2]): s.walk(r[3])
        elif op=='met': s.leaves.extend(('obligation',i,d) for i,d in s.obs)
        elif op=='certified': s.leaves.append(r); s.flags|=set(r[3]); s.walk(r[4])
        else:
            s.leaves.append(r)
            if op in('count','share','none'): s.flags|=set(r[-1])
# ---- the rule, with only the coalition acting (section 4)
class Reading:
    """One reading of one change for a coalition C in a world: `can` is one strategy (vouch: whether each voice of C that
    may vouch vouches now for each other voice of C, beside the vouches it made before; cite: 'full', the block cites
    everything, or 'min', only what it must and C's own chains); `might` relaxes every choice that isn't monotone.
    rulers: those of C whose rulings count (every one by default); veto: a voice that also makes a ruling of each none
    action, not set aside; subj_plus: under `might`, the seats C could bundle; own: the proposal lists an obligation of
    C's own, which binds it as any does."""
    def __init__(s,chg,C,mode,vouch=True,rulers=None,veto=None,subj_plus=frozenset(),cite='full',own=False):
        w=s.w=chg.w; s.chg=chg; s.C=frozenset(C); s.mode=mode; s.veto=veto; s.own=own
        s.rulers=s.C if rulers is None else frozenset(rulers)
        s.aside=any(w.has(v,'set-aside') for v in s.C)
        vo=internal(w,s.C)
        if mode=='might':
            s.Ey=w.E|vo|w.vouched|w.bvouch; s.Re=w.roots0                         # a branched key's vouches count where a block cites their tip
            s.Ee=w.Esp0|w.must(chg.X)                                           # the electorate on what every block must cite, certified too
        else:
            made=w.vouched|(vo if vouch else frozenset())
            if cite=='min' and not w.full:                                      # what it must, and the whole reach of K's live keys' chains
                mask=0
                for v in s.C:
                    if v not in w.up: mask|=w.chainm.get(v,0)
                s.Ey=w.Esp|w.must(chg.X)|frozenset(e for j,e in w.vjall.items() if (mask>>j)&1)|made
            else: s.Ey=w.E|made
            s.Ee=s.Ey; s.Re=w.roots
        s.subj=chg.subj; s.subj_plus=chg.subj|frozenset(subj_plus) if mode=='might' else chg.subj
    def chainv(s,*vs):   # called with the maker alone: any other voice may fork its key and cite less
        """The vouches every strategy's block reaches through the events these voices must make: the reach of their live
        keys' chains, where a key K holds hasn't replaced them."""
        w=s.w; mask=0
        for v in vs:
            if v is not None and v not in w.up: mask|=w.chainm.get(v,0)
        return frozenset(e for j,e in w.vj.items() if (mask>>j)&1)
    def gone(s,fl,a,most=False):
        w=s.w; out=set()
        if a is not None and ('author' in fl or 'sponsors' in fl): out.add(a)
        if a is not None and 'sponsors' in fl: out|=set((w.most_spons if most else w.apart_spons).get(a,()))
        if 'subjects' in fl: out|=(s.subj_plus if most else s.subj)
        return frozenset(out)
    def inside(s,v,sc,plus=False):
        if sc=='subjects': return v in (s.subj_plus if plus else s.subj)
        return inr(s.w.name(v),*sc)
    def forbid(s,act,a):
        """The voices of C a binding none of act would count, for proposer a: they make no ruling of it, unless one of C
        can set rulings aside, and then none is forbidden."""
        if s.aside: return frozenset()
        out=set()
        for t in s.chg.leaves:
            if t[0]=='none' and t[1]==act: out|={v for v in s.C if s.inside(v,t[2])}-s.gone(t[3],a,s.mode=='might')
        return frozenset(out-{s.veto})                                         # a veto being tried makes its ruling, and it counts
    def evid(s,d,among):
        x=D(d); return {v for v in among if inr(s.w.name(v),*x['scope']) and any(s.w.has(v,'evidence/'+k) for k in x['kinds'])}
    def holds(s,r,a,mk):
        w=s.w; op=r[0]; f=lambda x: s.holds(x,a,mk); C=s.C
        if op=='all': return all(f(x) for x in r[1:])
        if op=='any': return any(f(x) for x in r[1:])
        if op=='changes': return not s.chg.binds(r[1],r[2]) or f(r[3])
        if op=='none':                                                          # nobody makes an unset-aside ruling of it but a veto being tried
            v=s.veto; return not(v is not None and s.inside(v,r[2]) and v not in s.gone(r[3],a,s.mode=='might') and w.has(v,'rule/'+r[1]))   # might spares a seat K could bundle
        if op=='by': v=w.at.get(r[1]); return v is not None and v in s.rulers and w.has(v,'rule/'+r[2]) and v not in s.forbid(r[2],a)
        if op=='met': return all(s.duty(d,a) for _,d in s.chg.obs) and (not s.own or s.clears())
        if op=='count':
            Y={v for v in s.rulers if s.inside(v,r[2],True) and w.has(v,'rule/'+r[1])}-s.forbid(r[1],a)
            if r[2]=='subjects' and 'subjects' in r[4]: Y=set()                   # its seats are the very voices it sets apart
            return w.count(Y,s.gone(r[4],a),s.Ey)>=r[3]
        if op=='share':
            Y={v for v in s.rulers if s.inside(v,r[2],True) and w.has(v,'rule/'+r[1])}-s.forbid(r[1],a)
            if r[2]=='subjects' and 'subjects' in r[5]: Y=set()
            y=w.count(Y,s.gone(r[5],a),s.Ey)
            if s.mode=='might':                                                 # the reach's voices, roots and must-cite edges: no step adds less
                El={v for v in w.real if s.inside(v,r[2]) and w.has(v,'rule/'+r[1],orig=True)}; g=s.gone(r[5],a,True)
                e=w.count(El,g,s.Ee|s.chainv(mk),s.Re)                           # the block reaches its maker's whole chain; a proposer may fork
                i=len({v for v in El-C-g if v in w.roots0 and v not in w.outs})     # silent roots with no edge out: a path each, never K's
                return y>=1 and y*r[4]>=r[3]*e and y*(r[4]-r[3])>=r[3]*i
            else:
                El={v for v in w.live if s.inside(v,r[2]) and w.has(v,'rule/'+r[1])}
                e=w.count(El,s.gone(r[5],a),s.Ee,s.Re)
            return y>=1 and y*r[4]>=r[3]*e
        if op=='certified':
            if not f(r[4]): return False
            Y={v for v in C if s.inside(v,r[1],True) and w.has(v,'verdict')}
            return w.count(Y,s.gone(r[3],a)|{mk},s.Ey)>=r[2]
        raise ValueError(op)
    def duty(s,d,a):
        """An obligation C can clear: one of C holds `rule/waive` on its region, or C's passes count for its at-least."""
        w=s.w; x=D(d)
        if any(w.has(v,'waive') for v in s.C): return True
        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=x['t']
    def clears(s):
        """C's own standing obligation on its own proposal, of at-least 1 and kinds of its choosing: one of C waives it, or
        under `can` a pass of a kind no live voice of the reach outside C holds counts for 1; under `might`, a pass of any
        kind C holds."""
        w=s.w; C=s.C; g=w.glob
        if any(w.has(v,'waive') for v in C): return True
        out=g.live-C; ks=set()
        for v in C:
            k=w.kinds(v)
            if k: ks|=k
        for k in sorted(ks):
            if s.mode=='can' and any(g.has(v,'evidence/'+k) for v in out): continue
            if w.count({v for v in C if w.has(v,'evidence/'+k)},frozenset(),s.Ey)>=1: return True
        return False
    def clear_kind(s):
        """The kind of C's own obligation in its strategy: one nobody holds where C waives it or needn't clear it, else
        the first kind C clears it by, as clears reads."""
        w=s.w; C=s.C; g=w.glob
        if not s.chg.met or any(w.has(v,'waive') for v in C): return g.nobody
        out=g.live-C; ks=set()
        for v in C: ks|=(w.kinds(v) or set())
        for k in sorted(ks):
            if any(g.has(v,'evidence/'+k) for v in out): continue
            if w.count({v for v in C if w.has(v,'evidence/'+k)},frozenset(),s.Ey)>=1: return k
        return g.nobody
def strategies(chg_of,X,n,C,w,mode,bundle,cite,subj0):
    """The changes a coalition may propose for a decision, and its choices: under `can`, the name alone and, where the
    charter's rule reads `subjects`, with rotations of none of C's own seats, each one, every seat of one cell it admitted,
    or all of them; no new vouches or every one, where that can hurt; and the citations, all or only what the block must,
    where that can matter. Under `might`, the name alone, with every seat of C as a subject where bundles are read."""
    alls=sorted((v for v in C if v in w.nm and ('seat/'+w.nm[v])!=n),key=w.key) if bundle else []
    if mode=='might':
        yield chg_of(X,(n,),subj0),True,frozenset(alls),'full',(); return
    one=[v for v in alls if rep(v)]
    cells=[(v,hyp(v[1],1)) for v in one if is_hyp(v) and hyp(v[1],1) in C]
    Bs=[()]+[(v,) for v in one]+cells
    if len(alls)>1 and tuple(alls) not in Bs: Bs.append(tuple(alls))
    if subj0 is not None: base=set(subj0)
    else: base={w.at[n[5:]]} if X=='charter' and n.startswith('seat/') and n[5:] in w.at else set()
    for Bv in Bs:
        names=(n,)+tuple('seat/'+(w.nm[v]+'\0' if is_hyp(v) and v[2]==1 else w.nm[v]) for v in Bv)
        chg=chg_of(X,names,base|set(Bv))
        vs=(False,True)                                                         # no new vouch first: the witness is shortest
        cs=(cite,) if cite is not None else ('full','min') if chg.share and w.droppable(X) or chg.met and w.obl_record(X) else ('full',)
        for c in cs:
            for vouch in vs: yield chg,vouch,frozenset(),c,Bv
def carry(w,X,n,C,mode,rulers=None,veto=None,proposer=None,own=False,cite=None,subj0=None,check=True,change=None,land=False):
    """Whether C alone can carry out a change of name n of commons X in world w: one of C proposes it (perhaps bundling its
    own seats' rotations), the rule holds as C makes every ruling, pass, waiver and verdict it may, and one of C holding
    `order` makes the block, apart from every certified term. Under `can`, the strategy that works and whose events, put
    on w's replay book, open the decision (or, with land, land the block): (vouched, cited, certified, moves, the book
    after them), or None. A strategy whose replay fails is dropped and the next tried. check: false, the reading alone,
    with no replay. subj0: the subjects the name alone has, where an admission is read in a world that holds it."""
    st=w.state
    if 'rule/'+X not in st or refused(w,X,n): return None
    C=frozenset(C)
    makers=sorted((v for v in C if w.has(v,'order') and rep(v) and (X=='charter' or v in w.makerok or is_hyp(v) or v in w.up)),key=w.key)
    au=sorted((v for v in C if w.has(v,'propose') and rep(v)),key=w.key) if proposer is None else [proposer]
    if not makers or not au or proposer is not None and proposer not in C: return None
    cache=w.memo.setdefault('chg',{})
    def chg_of(X,names,subj):
        k=(X,names,None if subj is None else frozenset(subj))
        if k not in cache: cache[k]=Change(w,X,names,subj)
        return cache[k]
    bundle=X=='charter' and mentions(st['rule/charter'][1],'subjects')
    replay=mode=='can' and check and w.bk is not None
    for chg,vouch,plus,c,Bv in strategies(chg_of,X,n,C,w,mode,bundle,cite,subj0):
        rd=Reading(chg,C,mode,vouch,rulers,veto,plus,c,own)
        sh=mode=='might' and chg.share                                           # might's electorate reaches the proposer's and maker's chains
        aa=au if chg.flags&{'author','sponsors'} or sh else au[:1]               # the author matters only where it is set apart
        ms=makers if chg.cert or sh else makers[:1]                              # the maker only where it is apart: certified
        for a in aa:
            for mk in ms:
                if not rd.holds(chg.rule,a,mk): continue
                if not replay: return (vouch,c,chg.cert,None,None)
                obl=(J.ob(X,'',None,(rd.clear_kind(),),t=1,standing=True),) if own else ()
                bk=w.bk.copy()
                mv=enact(bk,w,X,n,C,a,mk,rulers,c,vouch,veto,obl,Bv,None if change is None else list(change),land,counted_as_read(chg),chg.cert)
                if mv is not None: return (vouch,c,chg.cert,mv,bk,tuple(r for v in Bv for _,r in w.seats(v,bk)),a)
                STATS['replays that failed']=STATS.get('replays that failed',0)+1   # a reading that held, and events that didn't
    return None
def refused(w,X,n):
    """Section 3: a cell where adoption refuses every change, by its name alone."""
    if X!='charter': return False
    st=w.state
    if 'sealed' in st and not n.startswith('ended/'): return True
    if n.startswith('commons/') and n[8:] in commons_of(st): return True        # a commons is never removed, and its entry is {}
    if n.startswith('root/') and n[5:] not in w.at: return True                # a root/ entry names a live seat
    if n=='kernel' and len(w.m.kernels)==1: return True                        # an entry names only the one version the ledger lists
    if n.startswith('ended/') and n[6:] not in w.ended: return True           # an entry names a seat of that name the line ended
    return False
def commons_of(st): return sorted({k[8:] for k in st if k.startswith('commons/')}|{'charter'})
# ---- witnesses (sections 4 and 9): what `can` shows is replayed as events on the verdicts model, and kept
class Book(VS.Book):
    """A replay: the reach's events on a copy of the verdicts model, and the events a strategy adds. cite: None, a new
    event cites everything; else the live seats whose chains it cites, beside what a block of commons X must."""
    def __init__(s,m,mask,last,vouched,extra=()): s.m=m; s.mask=mask; s.last=dict(last); s.vouched=set(vouched); s.cite=None; s.X='charter'; s.extra=frozenset(extra)
    def copy(s):
        b=Book.__new__(Book); b.__dict__.update(s.__dict__); b.m=fork(s.m); b.last=dict(s.last); b.vouched=set(s.vouched); return b
    def all(s): return list(bits(s.mask))
    def put(s,u,kind,body,seen=None):
        i=super().put(u,kind,body,s.heads() if seen is None else seen)
        if i is not None: s.mask|=1<<i
        return i
    def heads(s):
        """What an event cites: the last event of each key, or only the charter line's last block, X's last block and the
        chains of the seats in cite; each left out where another holds it."""
        m=s.m; h=s.last                                                         # the last event of each key, kept as events are put
        if s.cite is None: out=set(h.values())|s.extra                           # everything: every tip of a branched chain too
        else:
            ch=s.ch(); out={h[u] for u in s.cite if u in h}
            if ch.at!=G: out.add(ch.at)
        return sorted(j for j in out if not any(k!=j and (m.reach[k]>>j)&1 for k in out))
    def reach_of(s,seen):
        R=0
        for j in seen: R|=s.m.reach[j]
        return R
    def head(s,X='main'):
        """The head of a commons, as the base a pass names: its lowest valid report within what the strategy cites."""
        m=s.m; R=s.reach_of(s.heads()); b=m.chain(R,X,m.line(R))[0][-1]
        return G if b==G else min(j for j in bits(R) if j in m.valid and m.valid[j][0]==b)
def fork(m):
    """A copy of a verdicts model that new events can be added to without touching m. Events are only ever added, and
    what the model remembers is keyed by reaches, so its memories hold in the copy: each container is copied, not what
    it holds; a bare-validity table is copied onto the new model."""
    c=object.__new__(type(m))
    for k,v in m.__dict__.items():
        if isinstance(v,(list,dict,set)): v=type(v)(v)
        elif isinstance(v,J.BareValid):
            x=object.__new__(J.BareValid); x.__dict__.update(v.__dict__); x.m=c; x.d=dict(v.d); x.busy=set(v.busy); v=x
        c.__dict__[k]=v
    return c
def base_book(m,R):
    """The reach's events, at their own indices, on a fresh verdicts model."""
    b=V.Model(m.gen,[],kernels=m.kernels); evs={}; vouched=set()
    for j,e in enumerate(m.E):
        if e is not None and (R>>j)&1:
            i=b.admit(copy.copy(e)); assert i==j,(i,j)
            evs.setdefault(e.under,[]).append(j)
            if e.kind=='vouch': vouched.add((e.under,e.body['seat']))
        else: b.E.append(None); b.reach.append(0)
    I=P.ids_of(m); last={}; extra=set()
    for u,js in evs.items():
        pt,tips=points_of(m,js,I)
        if pt is not None: last[u]=pt
        extra|=set(tips)-{pt}                                                    # citing everything cites every tip of a chain
    return Book(b,R,last,vouched,extra)
def points_of(m,js,I):
    """Of a key's events js in a reach: the event its new events chain after, and its chain's tips (those no other of
    them reaches). The point is its last event; where it has branched, the tip of lowest id as bytes whose own reach
    holds no two of its events of one seq, and where none is, the last such event of lowest id; None where none is."""
    tips=[j for j in js if not any(k!=j and (m.reach[k]>>j)&1 for k in js)]
    def clean(j):
        q=[m.E[k].seq for k in js if (m.reach[j]>>k)&1]; return len(q)==len(set(q))
    ok=[j for j in js if clean(j)]
    top=[j for j in ok if not any(k!=j and (m.reach[k]>>j)&1 for k in ok)]
    pt=min(top,key=lambda j: I(j).encode()) if top else None
    return pt,tips
def nones_for(r,names,out=None):
    """For the names a change changes, the (seats, apart) each action is forbidden from by the none terms that bind it."""
    out={} if out is None else out
    if r[0] in('all','any'): [nones_for(x,names,out) for x in r[1:]]
    elif r[0]=='changes':
        if any(inr(n,r[1],r[2]) for n in names): nones_for(r[3],names,out)
    elif r[0]=='certified': nones_for(r[4],names,out)
    elif r[0]=='none': out.setdefault(r[1],[]).append((r[2],r[3]))
    return out
def forbidden(m,nos,p,ch,E,v):
    """Whether a none binding the proposal would count v's ruling: the judging model's own apart, on the real proposal."""
    for sc,ap in nos:
        inside=v in m.apart(('subjects',),p,ch,E) if sc=='subjects' else inr(v[2],*sc)
        if inside and v not in m.apart(ap,p,ch,E): return True
    return False
def content(n,cur,kv=None,kernels=()):
    """A change of name n from what it holds: any content will do for a decision, which reads names (section 2)."""
    if n.startswith('root/') and cur is not None: return None
    if n=='kernel':
        k=[x for x in kernels if ('kernel',x)!=cur and x!=kv]
        if k: return ('kernel',k[0])
    return ('v',1) if cur!=('v',1) else ('v',2)
def rereport(bk,w,X,mk):
    """Off the charter: the maker reports X's blocks again, from the head of X's chain in what the strategy cites so far
    up to X's head in the reach, each citing what the block cites (blocks section 5: several observers report one block,
    under one id). Returns the moves, or None where one isn't an event."""
    m=bk.m; g=w.glob; full=g.m.chain(g.R,X,g.ch)[0]; mv=[]
    R=bk.reach_of(bk.heads()); have=m.chain(R,X,m.line(R))[0]
    if have!=full[:len(have)]: return None
    (u,ref),=w.seats(mk,bk)[:1]
    for h in range(len(have),len(full)):
        body=dict(g.m.body[full[h]]); body['proposal']=None
        if bk.put(u,'block',body) is None: return None
        mv.append((9,ref,h))
    return mv
def enact(bk,w,X,n,C,a,mk,rulers=None,cite='full',vouch=True,veto=None,obliges=(),bundle=(),change=None,land=False,counted=(),cert=False):
    """A strategy's events, put on the replay book bk: K's vouches; off the charter, the maker's reports of X's blocks
    the citation lacks; the proposal (the change of n, or `change`, with the rotations of the bundled seats); each ruling
    of an action the rule counts by the rulers (those a binding none would count made and set aside where one of K can,
    and otherwise not made); every waiver and pass of each obligation that binds it; every verdict where the rule as it
    reads for the change is certified; a veto's rulings it hasn't made; and the block by the maker, citing everything or
    only what it must. Returns the moves, or None where the decision isn't open for that block (land: the block lands)."""
    m=bk.m; mv=[]; C=sorted(C,key=w.key); rulers=C if rulers is None else sorted(rulers,key=w.key)
    S=lambda v: w.seats(v,bk)
    bk.X=X; bk.cite=None if cite=='full' else {u for v in C for u,_ in S(v)}
    if vouch:
        for u in C:
            if not w.has(u,'vouch'): continue
            for su,ru in S(u):
                for x in C:
                    if x==u: continue
                    for sx,rx in S(x):
                        if (su,sx) in bk.vouched: continue
                        if bk.put(su,'vouch',dict(seat=sx)) is not None: bk.vouched.add((su,sx)); mv.append((0,ru,rx))
    if X!='charter':
        x=rereport(bk,w,X,mk)
        if x is None: return None
        mv+=x
    ch=bk.ch(); st=ch.state
    cur=(lambda x: st.get(x)) if X=='charter' else (lambda x,M=m.manifest(m.chain(bk.R(),X,ch)[0][-1]): M.get(x))
    if change is None: change=[(n,cur(n),content(n,cur(n),m.kv(ch),m.kernels))]
    for v in bundle:
        for su,_ in S(v):
            x='seat/'+su[2]; change.append((x,st[x],('seat','k%s-b%d'%(su[2],len(m.E)),st[x][2])))
    change=sorted(change)
    sa=S(a)[0]; kw={'obliges':tuple(obliges)} if obliges else {}
    p=bk.propose(sa[0],change,X=X,seen=bk.heads(),**kw)
    if p is None: return None
    mv.append((1,sa[1],tuple(x for x,_,_ in change if x!=n),tuple(D(d)['kinds'][0] for d in obliges)))
    ch=bk.ch(); rule=ch.state['rule/'+X][1]; names=[x for x,_,_ in change]; nos=nones_for(rule,names); E=m.graph(bk.R(),ch)[0]
    vs=S(veto)[0][0] if veto is not None else None
    aside=[u for v in C if w.has(v,'set-aside') for u in S(v)]; forb=[]; said=set()
    for v in rulers:
        for su,ru in S(v):
            if 'rule' not in m.grants[su]['acts']: continue
            for act in sorted(counted):
                f=su!=vs and forbidden(m,nos.get(act,()),p,ch,E,m.vo(su))
                if f and not aside: continue
                j=bk.say(su,p,act)
                if j is not None:
                    mv.append((2,ru,act)); said.add((su,act))
                    if f: forb.append((j,ru,act))
    for j,ru,act in forb:
        if bk.say(aside[0][0],j,'set-aside') is not None: mv.append((3,aside[0][1],ru,act))
    for d in sorted(m.obligations(p,bk.R(),bk.ch()).values(),key=oid):
        for v in C:
            for su,ru in S(v):
                acts=m.grants[su]['acts']
                if 'waive' in acts and bk.say(su,p,'waive',ob=oid(d)) is not None: mv.append((4,ru,oid(d)))
                k=[k for k in D(d)['kinds'] if 'evidence/'+k in acts]
                if k and bk.evidence(su,d,'pass',p,kind=k[0]) is not None: mv.append((5,ru,oid(d),k[0]))
    if cert:
        for v in C:
            for su,ru in S(v):
                if 'verdict' in m.grants[su]['acts'] and bk.verdict(su,p,seen=bk.heads()) is not None: mv.append((6,ru))
    if vs is not None and 'rule' in m.grants[vs]['acts']:
        for act in sorted(nos):
            if (vs,act) not in said and bk.say(vs,p,act) is not None: mv.append((2,S(veto)[0][1],act))
    sm=S(mk)[0]; seen=bk.heads()
    if land:
        if bk.land(sm[0],p,X=X,seen=seen) is None: return None
    else:
        R=bk.reach_of(seen)
        if m.judge1(p,R,m.line(R),None,False,(m.vo(sm[0]),False))['open'] is not True: return None
    mv.append((7,sm[1],0 if cite=='full' else tuple(sorted({r for v in C for _,r in S(v)},key=cbor)))+((w.glob.I(w.cid),) if w.cid!=w.glob.cid else ()))   # everything, or whose chains; and an older charter it is judged under
    return tuple(mv)
def acting(mv,bundled=()):
    """A decision's witness's coalition: the voices that make its events, and those whose seats it bundles."""
    return tuple(sorted({x[1] for x in mv}|set(bundled),key=cbor))
def fewest(can,might,cands,lb,key,limit=LIMIT,found=None):
    """Section 6: the fewest of cands for which the change is carried out. None: not even all of them might. Otherwise
    (lo, hi): hi from removing each voice in rising order of id where `can` still holds without it, None where `can` fails
    for all of them; lo the floor raised by trying every set of each size from it in turn, while the sets tried stay
    within the limit: a size is exact where `can` holds for some set of it, and passed where `might` fails for every
    set of it. Exact where lo == hi. found: given a list, the coalition shown to work is put in it."""
    found=[] if found is None else found
    C=sorted(cands,key=key)
    if not might(frozenset(C)): return None
    hi=None
    if can(frozenset(C)):
        S=list(C)
        for v in C:
            T=[x for x in S if x!=v]
            if can(frozenset(T)): S=T
        hi=len(S); found.append(frozenset(S))
    k=max(lb,1); used=0
    assert hi is None or k<=hi,(k,hi)
    while (hi is None or k<hi) and k<=len(C):
        c=math.comb(len(C),k)
        if used+c>limit: return (k,hi)
        used+=c; unsure=False
        for T in itertools.combinations(C,k):
            T=frozenset(T)
            if can(T): found[:]=[T]; return (k,k)
            if might(T): unsure=True
        if unsure: return (k,hi)
        k+=1
    return (hi,hi) if hi is not None else (len(C),None)
def counted_as_read(chg):
    """The actions a change's rule, as it reads for it, counts toward opening: the rulings a coalition makes."""
    return {t[2] if t[0]=='by' else t[1] for t in chg.leaves if t[0] in('count','share','by')}
def three(can,might):
    """A value both readings settle, or None."""
    return True if can else False if not might else None
# ---- the report
class Stopped(Exception): pass
class Report:
    def __init__(s,m,R,limit=LIMIT,glimit=GLIMIT,climit=CLIMIT):
        s.m=m; s.R=R; s.limit=limit; s.w=World(m,R); s.I=P.ids_of(m); s.key=s.w.key; s.cmemo={}; s.wgroup={}; s.glimit=glimit; s.gsteps=0; s.climit=climit
        s.wx={}; s.brk={}; s.gstop=None
        s.w.bk=base_book(m,R) if m.fit else None
        w=s.w; ch=w.ch; live_seats=set(ch.live.values())
        s.signed=frozenset(m.vo(m.seat_of(j)) for j in bits(R) if m.E[j] is not None and m.seat_of(j) in live_seats)&w.live
    def ids(s,vs): return tuple(sorted(s.I(v) for v in vs if not is_hyp(v)))
    def commons(s): return commons_of(s.w.state)
    def worlds(s,X):
        """Section 2: the worlds a decision of X is judged in. On the charter, the reach under the charter in force. Off it,
        that, and for each older charter block on the line down to the oldest some live orderer of X can be judged under,
        newest first, where X has a rule there: the events of the reach whose own reach holds no later charter block,
        under that charter. A voice acts there only where its live seat was made at or before that block and its live
        key's chain has seen no later one, from some tip of it where it has branched."""
        if X=='charter': return [s.w]
        if X not in s.wx:
            m=s.m; w=s.w; out=[w]
            lo=min((w.lbm[v] for v in w.makerok if w.has(v,'order')),default=w.ch.height)
            hts={j:m.line(m.reach[j]).height for j in bits(s.R) if m.E[j] is not None}
            for c in reversed(m.path(w.ch)[:-1]):
                if c.height<lo: break
                if 'rule/'+X not in c.state: continue
                Rc=0
                for j,h in hts.items():
                    if h<=c.height: Rc|=1<<j
                x=World(m,Rc); x.glob=w; x.cid=c.at; x.lb=w.lb; x.lbm=w.lbm; x.nobody=w.nobody
                x.able=frozenset(v for v in w.live if w.lb[v]<=c.height and v in x.nm and x.ch.live[x.nm[v]]==w.ch.live[w.nm[v]] and v not in x.stuck)
                x.makerok=frozenset(v for v in x.able if v in w.makerok and w.lbm[v]<=c.height)
                x.bk=base_book(m,Rc) if m.fit else None
                out.append(x)
            s.wx[X]=out
        return s.wx[X]
    def breaks(s,X):
        """Section 3: where a commons' names are cut into cells, under every charter its decisions are judged in."""
        if X in s.brk: return s.brk[X]
        out={''}
        for w in s.worlds(X):
            st=w.state; r=st.get('rule/'+X)
            if r is not None: ends(r[1],out)
            for k,v in st.items():
                if k.startswith('oblige/') and D(v[1])['commons']==X: out.update(x for x in (D(v[1])['lo'],D(v[1])['hi']) if x is not None)
        if X=='charter':
            st=s.w.state
            for p in FAMILIES: out|={p,after(p)}
            for nm in EXACT: out|={nm,nm+'\0'}
            named=set(s.w.at)
            for k,v in st.items():
                if k.startswith('rule/'): bynames(v[1],named)
            for nm in named: out|={'seat/'+nm,'seat/'+nm+'\0','root/'+nm,'root/'+nm+'\0'}
            for nm in s.w.ended: out|={'ended/'+nm,'ended/'+nm+'\0'}
            for Y in s.commons(): out|={'commons/'+Y,'commons/'+Y+'\0','rule/'+Y,'rule/'+Y+'\0'}
        s.brk[X]=sorted(out); return s.brk[X]
    # ---- one decision
    def can(s,X,n,K,**kw): return s.wit(X,n,K,**kw) is not None
    def wit(s,X,n,K,proposer=None,veto=None):
        """Under `can`, the witness of a strategy of K that replays: (the voices that act, ((None, its moves),)), or None.
        Every witness found so far for the decision (with the same veto) serves K where its coalition is within K, its
        proposer the one fixed, and, where a proposer or veto is fixed, it was judged under the charter in force: the first
        found that fits. Otherwise K's own strategies, read once, in each world in turn."""
        cur=proposer is not None or veto is not None
        g=(X,n,veto); ids={s.I(v) for v in K}
        for x in s.wgroup.get(g,()):
            if set(x[0])<=ids and (proposer is None or x[2]==proposer) and (not cur or x[3] is None): return x[:2]
        k=(X,n,frozenset(K),proposer,veto)
        if k not in s.cmemo:
            s.cmemo[k]=None
            for w in s.worlds(X)[:1 if cur else None]:
                r=carry(w,X,n,frozenset(K)&w.able,'can',proposer=proposer,veto=veto)
                if r is not None:
                    e=(acting(r[3],r[5]),((None,r[3]),),r[6],None if w.cid==s.w.cid else w.cid)
                    s.wgroup.setdefault(g,[]).append(e); s.cmemo[k]=e[:2]; break
        return s.cmemo[k]
    def might(s,X,n,K,proposer=None,veto=None):
        cur=proposer is not None or veto is not None
        return any(carry(w,X,n,frozenset(K)&w.able,'might',proposer=proposer,veto=veto) is not None for w in s.worlds(X)[:1 if cur else None])
    def proposers(s,X,n,w=None):
        w=w or s.w; return sorted((v for v in w.live if w.has(v,'propose')),key=s.key)
    def orderers(s,X,w=None):
        w=w or s.w; return sorted((v for v in w.live if w.has(v,'order')),key=s.key)
    def bundling(s,X): return X=='charter' and mentions(s.w.state['rule/charter'][1],'subjects')
    def term(s,chg,t):
        """Section 5: a term's floor, read with every live voice acting under `might`: the fewest voices it counts that it
        takes. None: no set of voices can make it hold."""
        w=chg.w; op=t[0]; L=w.live; au=s.proposers(chg.X,chg.n,w) or [None]; ms=s.orderers(chg.X,w) or [None]
        rd=Reading(chg,L,'might',subj_plus=L if s.bundling(chg.X) else ())
        if op=='none': return 0
        if op=='by': v=w.at.get(t[1]); return 1 if v is not None and w.has(v,'rule/'+t[2]) and any(v not in rd.forbid(t[2],a) for a in au) else None
        if op=='count':
            if t[2]=='subjects' and 'subjects' in t[4]: return None
            return t[3] if any(w.count({v for v in L if rd.inside(v,t[2],True) and w.has(v,'rule/'+t[1])}-rd.forbid(t[1],a),rd.gone(t[4],a),rd.Ey)>=t[3] for a in au) else None
        if op=='share':
            out=[]
            if t[2]=='subjects' and 'subjects' in t[5]: return None
            for a in au:
                El={v for v in L if rd.inside(v,t[2]) and w.has(v,'rule/'+t[1])}
                y=w.count({v for v in L if rd.inside(v,t[2],True) and w.has(v,'rule/'+t[1])}-rd.forbid(t[1],a),rd.gone(t[5],a),rd.Ey); e=w.count(El,rd.gone(t[5],a,True),rd.Ee,rd.Re)
                if y>=1 and y*t[4]>=t[3]*e: out.append(max(1,-(-t[3]*e//t[4])))
            return min(out) if out else None
        if op=='obligation':
            x=D(t[2])
            if any(w.has(v,'waive') for v in L): return 1
            return x['t'] if any(w.count(rd.evid(t[2],L),rd.gone(x['apart'],a),rd.Ey)>=x['t'] for a in au) else None
        if op=='certified':
            return t[2] if any(w.count({v for v in L if rd.inside(v,t[1],True) and w.has(v,'verdict')},rd.gone(t[3],a)|({mk} if mk is not None else set()),rd.Ey)>=t[2] for a in au for mk in ms) else None
        raise ValueError(op)
    def floor(s,chg,r,vals):
        """The rule's floor: its terms' values, all by the largest, any by the smallest, met by its obligations' largest.
        None: no set of voices can make it hold."""
        op=r[0]; f=lambda x: s.floor(chg,x,vals)
        mx=lambda xs: None if any(x is None for x in xs) else max(xs,default=0)
        if op=='all': return mx([f(x) for x in r[1:]])
        if op=='any': xs=[y for y in (f(x) for x in r[1:]) if y is not None]; return min(xs) if xs else None
        if op=='changes': return f(r[3]) if chg.binds(r[1],r[2]) else 0
        if op=='met': return mx([vals[('obligation',i,d)] for i,d in chg.obs])
        if op=='certified': return mx([vals[r],f(r[4])])
        return vals[r]
    def candidates(s,chg):
        """Section 6: the voices that can do anything the decision counts."""
        w=chg.w; L=w.live; X=chg.X; out={v for v in L if w.has(v,'propose') or w.has(v,'order')}
        for t in chg.leaves:
            if t[0] in('count','share'): out|={v for v in L if (t[2]=='subjects' or inr(w.name(v),*t[2])) and w.has(v,'rule/'+t[1])}
            elif t[0]=='by' and t[1] in w.at and w.has(w.at[t[1]],'rule/'+t[2]): out.add(w.at[t[1]])
            elif t[0]=='certified': out|={v for v in L if (t[1]=='subjects' or inr(w.name(v),*t[1])) and w.has(v,'verdict')}
            elif t[0]=='obligation':
                x=D(t[2]); out|={v for v in L if w.has(v,'waive') or (inr(w.name(v),*x['scope']) and any(w.has(v,'evidence/'+k) for k in x['kinds']))}
        if any(t[0]=='share' and 'subjects' in t[5] for t in chg.leaves) and X=='charter': out|=set(L)
        if any(t[0]=='none' for c in s.veto_changes(X,chg.n,w) for t in c.leaves): out|={v for v in L if w.has(v,'set-aside')}   # a none binding n, or n with one seat bundled
        if any(t[0] in('count','share','certified','obligation') for t in chg.leaves): out|={v for v in L if w.has(v,'vouch')}
        return out
    def veto_changes(s,X,n,w=None):
        """The changes a proposal of n may be, as far as a `none` can bind them: n alone, and n with one of the live seats
        bundled, where bundling is read."""
        w=w or s.w; out=[Change(w,X,(n,))]
        if s.bundling(X):
            base={w.at[n[5:]]} if n.startswith('seat/') and n[5:] in w.at else set()
            for v in sorted(w.live,key=s.key):
                if 'seat/'+w.nm[v]!=n: out.append(Change(w,X,(n,'seat/'+w.nm[v]),base|{v}))
        return out
    def may_veto(s,X,n,v):
        """Whether v is in the `by` of a `none` that binds a change of n K may propose, holds its action and isn't set
        apart by it for some proposer: only such a voice's rulings can close anything."""
        w=s.w; au=s.proposers(X,n) or [None]
        for chg in s.veto_changes(X,n):
            rd=Reading(chg,w.live,'can')
            for t in chg.leaves:
                if t[0]=='none' and rd.inside(v,t[2]) and w.has(v,'rule/'+t[1]) and any(v not in rd.gone(t[3],a) for a in au): return True
        return False
    def decision(s,X,n):
        w=s.w
        if refused(w,X,n): return None
        chg=Change(w,X,(n,)); key=s.key; L=w.live
        chs=[chg]+[Change(x,X,(n,)) for x in s.worlds(X)[1:]]
        vals={t:s.term(chg,t) for t in chg.leaves}
        lbs=[]; ruled=False; cands=set()
        for c in chs:                                                            # the floor and the candidates under every charter it may be judged under
            if c.rule is None: continue
            ruled=True; cands|=s.candidates(c)
            f=s.floor(c,c.rule,vals if c is chg else {t:s.term(c,t) for t in c.leaves})
            if f is not None: lbs.append(f)
        lb=min(lbs) if lbs else None; cands&=L
        can=lambda K: s.can(X,n,K); might=lambda K: s.might(X,n,K); found=[]; wits=set()
        few=None if not ruled else fewest(can,might,cands,1 if lb is None else max(1,lb),key,s.limit,found)
        assert not(lb is None and few is not None),(X,n)
        if few is not None and few[1] is not None: wits.add(s.wit(X,n,found[-1]))
        unsure=set(); needs=[]
        if few is not None:
            for v in L:
                x=three(can(L-{v}),might(L-{v}))
                if x is False: needs.append(v)
                elif x is None: unsure.add(v)
                else: wits.add(s.wit(X,n,L-{v}))
        alone=[]
        for v in L:
            x=three(can({v}),might({v}))
            if x: alone.append(v); wits.add(s.wit(X,n,{v}))
            elif x is None: unsure.add(v)
        signed=three(can(s.signed),might(s.signed))
        if signed: wits.add(s.wit(X,n,s.signed))
        terms=tuple((TERMS.index(t[0]),vals[t]) for t in chg.leaves)
        vetoes=[]
        if few is not None and chg.rule is not None and any(t[0]=='none' for c in s.veto_changes(X,n) for t in c.leaves):
            for v in sorted(L,key=key):
                if not s.may_veto(X,n,v): continue
                got=False; ws=set()
                for a in s.proposers(X,n):
                    op=three(s.can(X,n,L,proposer=a),s.might(X,n,L,proposer=a))
                    if op is False: continue
                    cl=three(s.can(X,n,L,proposer=a,veto=v),s.might(X,n,L,proposer=a,veto=v))
                    if op and cl is False: got=True; ws={s.wit(X,n,L,proposer=a)}; break
                    if cl is not True: got=None
                    else: ws.add(s.wit(X,n,L,proposer=a,veto=v))
                if got: vetoes.append(v)
                elif got is None: unsure.add(v)
                if got is not None: wits|=ws
        aside=[v for v in L if w.has(v,'set-aside')]
        stall=[]
        if X!='charter' and chg.met:
            for v in L:
                x=three(s.stall(X,{v},'can'),s.stall(X,{v},'might'))
                if x: stall.append(v); wits.add(s.stallw(X,{v}))
                elif x is None: unsure.add(v)
        duties=[]
        au=s.proposers(X,n) or [None]
        for i,d in (chg.obs if chg.rule is not None else ()):
            x=D(d); rd=Reading(chg,L,'can')
            duties.append((i,s.ids(v for v in L if w.has(v,'waive')),
                           s.ids(v for v in rd.evid(d,L) if any(w.count({v},rd.gone(x['apart'],a))>=1 for a in au)),
                           s.ids(v for v in L if w.has(v,'set-aside'))))
        benches=tuple((t[2],s.ids(v for v in L if rd_in(w,chg,v,t[1]) and w.has(v,'verdict'))) for t in chg.leaves if t[0]=='certified')
        return (few,terms,s.ids(needs),s.ids(alone),signed,s.ids(vetoes),s.ids(aside),s.ids(stall),tuple(duties),benches,s.ids(unsure),
                tuple(sorted(wits,key=cbor)))
    def cells(s,X):
        b=s.breaks(X); out=[]
        for lo,hi in zip(b,b[1:]+[None]):
            d=s.decision(X,lo)
            if out and out[-1][2]==d: out[-1]=(out[-1][0],hi,d)               # equal neighbors merge
            else: out.append((lo,hi,d))
        return tuple(out)
    # ---- stall (section 5)
    def trap(s,X,K,mode):
        """Whether K can carry out some change of X with a standing obligation of its own on its list, which binds it as
        any obligation does, under any charter it may be judged under."""
        k=('trap',X,frozenset(K),mode)
        if k not in s.w.memo:
            s.w.memo[k]=any(carry(w,X,lo,frozenset(K)&w.able,mode,own=True) is not None for w in s.worlds(X) for lo in s.breaks(X))
        return s.w.memo[k]
    def stallw(s,X,K):
        """The witness of a stall under `can`: an obligation event of a kind nobody holds, by the first of K holding
        `oblige`, replayed; or the change K carries out with its own standing obligation listed, under the charter in force
        or else an older one, in each cell in rising order."""
        k=('stallw',X,frozenset(K))
        if k in s.cmemo: return s.cmemo[k]
        w=s.w; out=None; coal=tuple(sorted((s.I(v) for v in K),key=cbor))     # the coalition that stalls: no voice outside it may waive
        for v in sorted(K,key=s.key):
            if w.has(v,'oblige') and w.bk is not None:
                bk=w.bk.copy(); bk.cite=None; (u,ref),=w.seats(v,bk)
                if bk.put(u,'obligation',{'def':J.ob(X,'',None,(w.nobody,),t=1,standing=True),'target':None}) is not None:
                    out=(coal,((None,((8,ref,w.nobody),)),)); break
        if out is None:
            for x in s.worlds(X):
                for lo in s.breaks(X):
                    r=carry(x,X,lo,frozenset(K)&x.able,'can',own=True)
                    if r is not None: out=(coal,((lo,r[3]),)); break
                if out is not None: break
        s.cmemo[k]=out; return out
    def stall(s,X,K,mode):
        """Whether K can bind every later proposal of X that reads `met` to an obligation no voice outside it can clear:
        nobody outside holds `rule/waive`, and K holds `oblige`, or carries out a change with a standing obligation of its
        own."""
        w=s.w; K=frozenset(K)
        if any(w.has(v,'waive') for v in w.live-K): return False
        if mode=='can': return s.stallw(X,K) is not None
        return any(w.has(v,'oblige') for v in K) or s.trap(X,K,mode)
    def stall_fewest(s,X):
        if X=='charter': return None
        w=s.w; L=w.live; chs=[Change(w,X,(lo,)) for lo in s.breaks(X)]
        if not any(c.met for c in chs): return None
        stops=False
        for c in chs:
            if c.rule is None: continue
            if c.met and not stops: stops=s.might(X,c.n,L)                         # some coalition might carry it out, under any charter it may be judged under
        if not stops: return None                                               # no cell that reads met can be carried out: a stall stops nothing
        lbs=[]; cands=set()
        for x in s.worlds(X):
            for lo in s.breaks(X):
                c=Change(x,X,(lo,))
                if c.rule is None: continue
                cands|=s.candidates(c)
                f=s.floor(c,c.rule,{t:s.term(c,t) for t in c.leaves})
                if f is not None: lbs.append(max(1,f))
        lb=max(1 if any(w.has(v,'oblige') for v in L) else min(lbs),len([v for v in L if w.has(v,'waive')]))   # every holder of rule/waive is in it
        cands&=L
        cands|={v for v in L if w.has(v,'waive') or w.has(v,'oblige') or w.kinds(v)}
        found=[]; f=fewest(lambda K: s.stall(X,K,'can'),lambda K: s.stall(X,K,'might'),cands,lb,s.key,s.limit,found)
        if f is not None and f[1] is not None: s.sfw[X]=(s.stallw(X,found[-1]),)
        return f
    # ---- growth and capture (section 7)
    def growth_cells(s):
        """The seat names cut where the charter's seat/ and root/ cells are, and where a counting term of rule/charter reads."""
        st=s.w.state; b={''}
        for x in s.breaks('charter'):
            for p in ('seat/','root/'):
                if x.startswith(p): b.add(x[5:])
        r=st.get('rule/charter')
        if r is not None: scopes(r[1],b)
        b=sorted(b); return [(lo,hi) for lo,hi in zip(b,b[1:]+[None]) if lo not in s.w.at]
    def big(s):
        """How many roots a cell of unlimited names is read as holding: past it no term of the charter's rule reads more."""
        st=s.w.state; r=st.get('rule/charter'); L=len(s.w.live)
        F=sum(finite(lo,hi) or 0 for lo,hi in s.growth_cells()); T=1; Sh=0
        for t in ([] if r is None else terms_of(r[1],[])):
            if t[0]=='count': T=max(T,t[3])
            elif t[0]=='certified': T=max(T,t[2])
            elif t[0]=='share' and t[3]<t[4]: Sh=max(Sh,-(-t[3]*(L+F)//(t[4]-t[3])))
        for k,v in st.items():
            if k.startswith('oblige/'): T=max(T,D(v[1])['t'])
        return T+Sh+L+3
    def acts_all(s):
        """Every action, as a seat the coalition admits or rotates into a key it holds is given: the kernel's actions, every
        action a seat of the reach holds, and a pass of every kind an obligation of the charter names."""
        st=s.w.state; out=set(VS.EVERY)
        for k,v in st.items():
            if k.startswith('seat/'): out|=set(v[2])
            if k.startswith('oblige/'): out|={'evidence/'+x for x in D(v[1])['kinds']}
        return tuple(sorted(out))
    def run_might(s,K):
        """`might`'s closure, twice: first with no sponsor of a seat K admitted set apart on K's side, reaching W0; then
        with, for each cell, the voices of K without whose ruling its admission fails in W0 (the cell's own seats ruling
        too), which every strategy's admission of that cell counts, and so has as sponsors."""
        try:
            inf,took,nec=s.run_might1(K,None)
            if not nec: return (inf,took)
            return s.run_might1(K,nec)[:2]
        except Stopped: s.stopped=True; return (True,True)                      # a closure the limit stopped rules nothing out
    def run_might1(s,K,nec):
        """`might`'s closure (section 7): every step it allows, to a fixed point, with every seat K admitted holding edges
        from every voice of K so far that may rule an action the charter's rule counts, none of them set apart for K's
        side and all of them for an electorate; then the change of rule/charter. Gives (grows, takes)."""
        w=s.w.copy(); st=w.state; C=set(K); cs=s.growth_cells(); N=s.big(); inf=False; start=s.gsteps
        anyr=counted_anywhere(st['rule/charter'][1])
        def go(w,n):
            s.gsteps+=1
            if s.gsteps-start>s.climit: raise Stopped()
            return carry(w,'charter',n,C,'might') is not None
        def refresh(w):
            R=frozenset(v for v in C if any(w.has(v,'rule/'+a) for a in anyr)); hs=[x for x in w.live if is_hyp(x)]
            ed=frozenset((u,x) for u in R for x in hs if u!=x)
            w.E=w.E0|ed; w.Esp=w.Esp0|ed; w.memo={}
            for x in hs: w.spons[x]=w.most_spons[x]=R; w.apart_spons[x]=frozenset(nec.get(x[1],())) if nec else frozenset()
        changed=True
        while changed:
            changed=False
            for lo,hi in cs:
                if lo in w.at or not go(w,'seat/'+lo): continue
                w,h=w.admit(lo,finite(lo,hi) or N,(),(),()); C|=set(h); refresh(w); changed=True
            for v in sorted(w.live,key=s.key):
                if v in w.roots or not rep(v) or not go(w,'root/'+w.nm[v]): continue
                w=w.confirm([x for x in w.live if is_hyp(x) and x[1]==v[1]] if is_hyp(v) else [v]); changed=True
                if is_hyp(v) and finite(*next(c for c in cs if c[0]==v[1])) is None: inf=True
            for v in sorted(w.real,key=s.key):
                if v in w.up or not go(w,'seat/'+w.nm[v]): continue
                w=w.rotate(v); C.add(v); refresh(w); changed=True
        took=go(w,'rule/charter')
        if nec is not None: return (inf,took,None)
        out={}                                                                   # in W0, whose rulings each admission can't do without
        for lo in {x[1] for x in w.live if is_hyp(x)}:
            R=[v for v in C if any(w.has(v,'rule/'+a) for a in anyr)]
            out[lo]=frozenset(u for u in R if carry(w,'charter','seat/'+lo,C,'might',rulers=set(C)-{u},subj0=()) is None)
            s.gsteps+=len(R)
            if s.gsteps-start>s.climit: raise Stopped()
        return (inf,took,{lo:v for lo,v in out.items() if v})
    def run_can(s,K,confirms,cite,first,spons):
        """One order of `can`'s closure (section 7), each step replayed as it is taken: passes of admissions in rising
        order of first name, confirmations (of every live seat that isn't a root, 'all'; of K's own, 'own'; of seats K
        admitted, 'mine'; or none) and rotations in rising order of id, rotations first where first is 'rotate', repeated
        until a pass takes no step. An admission is sponsored by the rulers it must have (removed in rising order of id,
        spons 'min'), in falling order ('fall'), by every voice of K whose ruling its rule counts ('all'), or by those of them
        K took over by rotation, where they suffice, and otherwise as 'min' ('rest'). The change of rule/charter is tried at the
        start and after every step. Gives (grew, took, flags): the steps that grow and that take, each or None, and which
        choices the run met, so that orders that can't differ are skipped."""
        w=s.w.copy(); st=w.state; w.persist=any(t[0]=='share' for t in terms_of(st['rule/charter'][1],[]))
        C=set(K); cs=s.growth_cells(); N=s.big(); steps=[]; flags=set(); ACTS=s.acts_all(); got={'grew':None,'took':None}
        start=s.gsteps; seats=[0]
        def go(w,n,**kw):
            s.gsteps+=1
            if s.gsteps-start>s.climit: raise Stopped()
            return carry(w,'charter',n,C,'can',cite=cite,**kw)
        def keep(w,res):                                                         # a vouch made stays
            w=w.copy(); w.bk=res[4]
            if res[0] and not internal(w,C)<=w.vouched: w=w.vouch(C)
            return w
        def tk(w):
            cur=w.bk.ch().state['rule/charter']
            res=go(w,'rule/charter',change=[('rule/charter',cur,('rule',('any',cur[1])))],land=True)
            return None if res is None else steps+[('rule/charter',res[3])]
        def tag(): return '-w%d'%len(steps)
        def admit(w):
            for lo,hi in cs:
                if lo in w.at or go(w,'seat/'+lo,check=False) is None: continue
                flags.add('admit')
                n=finite(lo,hi) or N; names=[lo]+[lo+'\0'*i for i in range(1,n)]
                if seats[0]+n>GSEATS or len('seat/'+lo)+n-1>NAMECAP: s.stopped=True; continue   # past the seats a closure admits, or a name formats refuses
                rulers=sorted((v for v in C if any(w.has(v,'rule/'+a) for a in counted_as_read(Change(w,'charter',('seat/'+lo,))))),key=s.key)
                sp=list(rulers)
                if len(rulers)>1: flags.add('spons')
                if [v for v in rulers if v not in K and not is_hyp(v)]: flags.add('rest')
                took_over=[v for v in sp if v not in K and not is_hyp(v)]
                if spons=='rest' and took_over and go(w,'seat/'+lo,rulers=took_over,check=False) is not None:
                    sp=took_over                                                 # the voices K took over by rotation, where they suffice
                elif spons in('min','fall','rest'):
                    for v in (sp[::-1] if spons=='fall' else list(sp)):
                        if go(w,'seat/'+lo,rulers=[x for x in sp if x!=v],check=False) is not None: sp.remove(v)
                res=go(w,'seat/'+lo,rulers=sp,change=[('seat/'+x,None,('seat','k'+x+tag(),ACTS)) for x in names],land=True)
                if res is None: continue
                bk=res[4]; m=bk.m; ch=bk.ch(); hn={x:i for i,x in enumerate(names)}
                def back(r):
                    nm=r[2]
                    if nm in hn: return hyp(lo,0 if hn[nm]==0 else 1)
                    for x in w.live:
                        if is_hyp(x) and nm.startswith(x[1]) and set(nm[len(x[1]):])<={'\0'}: return hyp(x[1],0 if nm==x[1] else 1)
                    return r
                spr=frozenset(back(r) for r in m.admitted(m.vo(ch.live[lo]),ch))   # the sponsors the replay gave it
                w2,h=w.admit(lo,n,spr,spr,spr); w=keep(w2,res)
                C.update(h); steps.append(('seat/'+lo,res[3])); seats[0]+=n
                yield w
        def confirm(w):
            if not confirms: return
            for v in sorted(w.live,key=s.key):
                if v in w.roots or not rep(v): continue
                if confirms=='own' and v not in C or confirms=='mine' and not is_hyp(v): continue
                grp=[x for x in w.live if is_hyp(x) and x[1]==v[1]] if is_hyp(v) else [v]
                rn=sorted(u[2] for x in grp for u,_ in w.seats(x,w.bk))
                res=go(w,'root/'+w.nm[v],change=[('root/'+x,None,('root',)) for x in rn],land=True)
                if res is None: continue
                if v not in C: flags.add('silent')
                elif not is_hyp(v): flags.add('reach')
                w=keep(w.confirm(grp),res); steps.append(('root/'+w.nm[v],res[3]))
                if is_hyp(v) and finite(*next(c for c in cs if c[0]==v[1])) is None and got['grew'] is None: got['grew']=list(steps)
                yield w
        def rotate(w):
            for v in sorted(w.real,key=s.key):
                if v in w.up: continue
                nm=w.nm[v]
                if go(w,'seat/'+nm,check=False) is None: continue
                flags.add('rotate'); cur=w.bk.ch().state['seat/'+nm]
                res=go(w,'seat/'+nm,change=[('seat/'+nm,cur,('seat','k'+nm+'-K'+tag(),ACTS))],land=True)
                if res is None: continue
                w=keep(w.rotate(v),res); C.add(v); steps.append(('seat/'+nm,res[3]))
                yield w
        try:
            got['took']=tk(w)
            order=(rotate,admit,confirm) if first=='rotate' else (admit,confirm,rotate)
            changed=True
            while changed and not (got['took'] and got['grew']):
                changed=False
                for kind in order:
                    for w2 in kind(w):
                        w=w2; changed=True
                        if got['took'] is None: got['took']=tk(w)
        except Stopped: s.stopped=True                                           # what it replayed before the limit still shows
        s.last_steps=steps; return (got["grew"],got["took"],flags)
    def closure(s,K,mode):
        """K's admissions, confirmations and rotations, each where it alone can carry it out, until nothing more opens.
        Under `might`, (grows, takes). Under `can`, (grew, took): the witness of each, the voices that act and the steps,
        or None; the orders tried cite everything, or only what they must where a share-of is read and some vouch may be
        left out; sponsor admissions by the rulers they must have, or by every ruler; take admissions or rotations first;
        and confirm every seat they can, K's own, those K admitted, or none: each order skipped where the runs before
        show it can't differ."""
        w=s.w; st=w.state
        if 'sealed' in st or 'rule/charter' not in st: return (False,False) if mode=='might' else (None,None)
        if mode=='might': return s.run_might(K)
        cites=['full']+(['min'] if any(t[0]=='share' for t in terms_of(st['rule/charter'][1],[])) and w.droppable('charter') else [])
        g=t=None; seen=set()
        base=('full','min','admit','all')                                       # cite, sponsors, which first, confirmations
        orders=[base]+[('min',)+base[1:]]*(len(cites)>1)+[(base[0],sp)+base[2:] for sp in ('fall','all')]+[base[:2]+('rotate',base[3])]+[(base[0],'rest','rotate',base[3])]+[base[:3]+(cf,) for cf in ('own','mine',None)]
        need=({'fall':'spons','all':'spons','rest':'rest'},{'rotate':'rotate'},{'own':'silent','mine':'reach'})
        for c,sp,first,conf in orders:
            if any(x in nd and nd[x] not in seen for x,nd in zip((sp,first,conf),need)): continue
            if t and (g or not conf): continue
            if t and g: break
            x=s.run_can(K,conf,c,first,sp); seen|=x[2]
            g=g or x[0]; t=t or x[1]
        wit=lambda st_: None if st_ is None else (s.ids(K),tuple(st_))          # the coalition it starts from, and its steps
        return (wit(g),wit(t))
    def growth(s):
        """Section 7's values, the closures run in a fixed order: for the fewest that can grow, then the fewest that can
        take the charter, then each voice alone, each coalition's closures run once. Before a coalition's closures are run,
        if more than glimit carryings have been read by closures, they aren't: its `can` shows nothing and its `might`
        rules nothing out; and a closure that reads more than climit carryings stops, as does a `can` closure at the seats
        it may admit. The sixth value is null, or how many coalitions' closures were run before the first a limit stopped;
        the seventh, the witnesses of the values `can` gives."""
        w=s.w; L=w.live; key=s.key; s.gsteps=0; stop=[None]; n=[0]
        cache={}
        def cl(K,mode):
            k=frozenset(K)
            if k not in cache:
                sub=[cache[j]['can'] for j in cache if j<k]                     # a coalition holding one that can does too
                got=tuple(next((x[i] for x in sub if x[i] is not None),None) for i in (0,1))
                if s.glimit is not None and s.gsteps>s.glimit:
                    if stop[0] is None: stop[0]=n[0]
                    cache[k]={'can':got,'might':(True,True)}
                else:
                    n[0]+=1; s.stopped=False; mi=s.closure(K,'might')
                    c=got if all(got) or not any(mi) else s.closure(K,'can')
                    cache[k]={'might':mi,'can':tuple(c[i] or got[i] for i in (0,1))}
                    if s.stopped and stop[0] is None: stop[0]=n[0]-1
            return cache[k][mode]
        ok=lambda K,i: cl(K,'can')[i] is not None
        cands=set()
        names=['seat/'+lo for lo,_ in s.growth_cells()]+['root/'+lo for lo,_ in s.growth_cells()]+['seat/'+nm for nm in w.at]+['root/'+nm for nm in w.at]+['rule/charter']
        for nm in names:
            if 'rule/charter' in w.state: cands|=s.candidates(Change(w,'charter',(nm,)))
        live='rule/charter' in w.state and 'sealed' not in w.state; fa=[]; fb=[]; wits=set()
        a=fewest(lambda K: ok(K,0),lambda K: cl(K,'might')[0],cands,1,key,s.limit,fa) if live else None
        b=fewest(lambda K: ok(K,1),lambda K: cl(K,'might')[1],cands,1,key,s.limit,fb) if live else None
        if a is not None and a[1] is not None: wits.add(cl(fa[-1],'can')[0])
        if b is not None and b[1] is not None: wits.add(cl(fb[-1],'can')[1])
        ga=[]; ta=[]; uns=set()
        for v in sorted(L,key=key):
            for i,lst in ((0,ga),(1,ta)):
                x=three(ok({v},i),cl({v},'might')[i])
                if x: lst.append(v); wits.add(cl({v},'can')[i])
                elif x is None: uns.add(v)
        return (a,s.ids(ga),b,s.ids(ta),s.ids(uns),stop[0],tuple(sorted(wits,key=cbor)))
    def powers(s):
        w=s.w; return tuple((name,s.ids(v for v in w.live if w.has(v,a))) for name,a in POWERS)
    def report(s):
        w=s.w
        s.sfw={}
        cs=tuple((X,s.ids(v for v in w.live if w.has(v,'order')),s.stall_fewest(X),s.cells(X),s.sfw.get(X,()),tuple(s.I(x.cid) for x in s.worlds(X)[1:])) for X in s.commons())
        return (cs,s.ids(w.live),s.ids(w.live-s.signed),s.powers(),s.growth())
def rd_in(w,chg,v,sc):
    """Whether a live voice is in a term's `by`: the single-name change's subjects where it is `subjects`."""
    return v in chg.subj if sc=='subjects' else inr(w.name(v),*sc)
def report(m,R,limit=LIMIT,glimit=GLIMIT): return Report(m,R,limit,glimit).report()
# ---- question 7, in the proofs model's copy only
_answer,_qshape,_qids,_question=P.answer,P.qshape,P.question_ids,P.Checker.question
P.QUESTIONS=P.QUESTIONS+('strength',)
def qshape(q): return q==('strength',) or (isinstance(q,tuple) and bool(q) and q[0]!='strength' and _qshape(q))
def answer(m,R,q,I):
    """Question 7: the report in R, in the envelope every answer has. It is computed under the version in force there,
    so a checker that lacks it holds; it has no subject."""
    if q[0]!='strength': return _answer(m,R,q,I)
    ch=m.line(R); P.hold(m,{m.kv(ch)})
    return (I(ch.at),m.kv(ch),report(m,R),P.kvb(m,ch),tuple(sorted(I(x) for x in m.line_marks(ch))))
def question_ids(m,q): return q if q[0]=='strength' else _qids(m,q)
def question(q,idx,stab): return q if q[0]=='strength' else _question(q,idx,stab)
P.qshape,P.answer,P.question_ids,P.Checker.question=qshape,answer,question_ids,staticmethod(question)
Model,Checker,prove,reach,ids_of,sid=P.Model,P.Checker,P.prove,P.reach,P.ids_of,P.sid
# ---- the sentences, read off a report (section 8)
def cell_of(rep,X,n):
    for c in rep[0]:
        Y,cs=c[0],c[3]
        if Y==X:
            for lo,hi,d in cs:
                if lo<=n and (hi is None or n<hi): return d
def sentences(rep):
    """The constitution's four sentences, and two more, where the report says them, each with the voices it names."""
    cs,voices,unsigned,powers,gr=rep; out=[]
    ga,ta=set(gr[1]),set(gr[3]); both=ga&ta
    one=lambda vs: 'Any one seat' if set(vs)==set(voices) else 'One seat'
    if both: out.append((one(both)+' can admit unlimited voices and then decide anything.',tuple(sorted(both))))
    elif ga: out.append((one(ga)+' can admit unlimited voices.',gr[1]))
    tk=gr[2]
    if tk is not None and tk[0]==tk[1]:
        k=tk[0]; out.append(('One seat alone can amend every clause.' if k==1 else '%d seats acting together can amend every clause.'%k,gr[3] if k==1 else ()))
    ds=[d for x in cs for lo,hi,d in x[3] if d is not None and d[0] is not None]
    if ds:
        common=set(ds[0][2]).intersection(*[set(d[2]) for d in ds])
        for v in sorted(common): out.append(("If this voice's key is lost, nothing can change.",(v,)))
        if unsigned and all(d[4] is False for d in ds): out.append(('If the keys that never signed are lost, nothing can change.',unsigned))
    aside=dict(powers)['rule/set-aside']
    if aside: out.append(('One seat can set aside any evidence or veto.' if len(aside)==1 else '%d seats can each set aside any evidence or veto.'%len(aside),aside))
    ch=[x[3] for x in cs if x[0]=='charter'][0]
    if all(d is None for lo,hi,d in ch if not lo.startswith('ended/')): out.append(('The charter is sealed: of its entries, only endings of keys can change.',()))
    kd=cell_of(rep,'charter','kernel')
    if kd is not None and kd[0] is not None and kd[0][0]==kd[0][1] and (tk is None or kd[0][0]<tk[0]):
        k=kd[0][0]; out.append(('One seat alone can change the kernel version.' if k==1 else '%d seats acting together can change the kernel version.'%k,kd[3] if k==1 else ()))
    return out
