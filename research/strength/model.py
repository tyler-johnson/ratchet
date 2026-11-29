"""The rules of docs/strength.md, draft 3: the strength report, and question 7 of a proof. Built on
research/proofs/model.py, loaded as it is into a private copy (which loads the verdicts, judging and blocks models the same
way), so nothing there changes. Question 7 is taught to that copy only: its question form, its answer and its checker.

The report is a function of a reach: the charter in force there, genesis, the graph (sponsors at admission, full vouches,
roots) and which live keys have signed. It reads no evidence, ruling, obligation event or proposal. Its world for a
decision is one change in one cell of a commons' names, and a coalition K of live voices who alone act: one of them
proposes it, perhaps with rotations of their own seats in the same change; they make every ruling, pass, waiver and
verdict they may, the rulings a `none` would count only where one of them can set them aside; they vouch as they choose;
and one of them makes the block, choosing what it cites beyond what it must.

Where K's choices aren't monotone, the report reads them two ways (section 4): `can`, a strategy it exhibits, so whatever
it says K can do, K can; and `might`, a relaxation every strategy fits, so whatever it says K can't do, K can't. A value
both readings agree on is exact; one they part on is a range or `unsure`.

Growth and capture (section 7) are a closure: K admits seats (every capability, a key it holds) in the cells it can,
confirms roots, and rotates the seats it can into keys it holds, until nothing more opens; then it changes the charter's
rule or not. `can` follows a few fixed orders, its vouches and citations kept from step to step, and tries the change of
the charter's rule after every step; `might` takes every step it might and counts electorates in the reach as it was.

The model's capabilities are the judging model's: a seat's entry lists actions, each on every name of every commons, and
`rule` stands for every opaque `rule/<action>`. The text's regional capabilities are the same tests on ranges; the model
can't express them, so they are listed in strength.md section 14 for the kernel's cases."""
import itertools, math, os, types
_p=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','proofs','model.py')
P=types.ModuleType('proofs'); P.__file__=_p; exec(compile(open(_p).read(),_p,'exec'),P.__dict__)
V,J,B=P.V,P.J,P.B
G,Ev,bits,inr,D,oid,ALL=P.G,P.Ev,P.bits,J.inr,J.D,J.oid,P.ALL
UNK,UNKLINE=P.UNK,P.UNKLINE
LIMIT=4096                                                  # sets of voices the search tries for one decision (section 6)
FAMILIES=('commons/','ended/','lifted/','oblige/','root/','rule/','seat/')
EXACT=('kernel','rule/charter','sealed')
TERMS=('count','share','by','none','obligation','certified')
SPECIAL=('waive','set-aside')
POWERS=(('rule/set-aside','set-aside'),('rule/waive','waive'),('oblige','oblige'))   # an action anywhere, as the text and the model name it
def after(p): return p[:-1]+chr(ord(p[-1])+1)               # the end of a prefix's range: 'seat/' -> 'seat0'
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
        s.key=key_of(P.ids_of(m)); s.memo={}
    def copy(s):
        w=World.__new__(World); w.__dict__.update(s.__dict__); w.memo={}; w.at=dict(s.at); w.nm=dict(s.nm); w.cap=dict(s.cap)
        w.spons=dict(s.spons); w.apart_spons=dict(s.apart_spons); w.most_spons=dict(s.most_spons); return w
    def must(s,X):
        """The vouches every block on commons X must cite: those in the reach of the charter line's last block and of X's
        last block. Others' vouches outside them a block may leave out."""
        if X not in s.mustm:
            m=s.m; ch=s.ch; mask=getattr(ch,'reach',0) or 0
            if X!='charter':
                b=m.chain(s.R,X,ch)[0][-1]
                if b!=G: mask|=m.reach[min(j for j in m.valid if m.valid[j][0]==b)]
            s.mustm[X]=frozenset(e for j,e in s.vj.items() if (mask>>j)&1)
        return s.mustm[X]
    def droppable(s,X): return bool(s.vouches-s.must(X))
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
            s.Ey=w.E|vo|w.vouched; s.Re=w.roots0
            s.Ee=w.E0 if chg.cert else w.Esp0|w.must(chg.X)                     # the electorate on what every block must cite
        else:
            made=w.vouched|(vo if vouch else frozenset())
            if cite=='min' and not chg.cert and not w.full:
                s.Ey=w.Esp|w.must(chg.X)|frozenset(e for e in w.vouches if e[0] in s.C)|made
            else: s.Ey=w.E|made
            s.Ee=s.Ey; s.Re=w.roots
        s.subj=chg.subj; s.subj_plus=chg.subj|frozenset(subj_plus) if mode=='might' else chg.subj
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
            v=s.veto; return not(v is not None and s.inside(v,r[2]) and v not in s.gone(r[3],a) and w.has(v,'rule/'+r[1]))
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
                e=w.count(El,g,s.Ee,s.Re)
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
        under `can` a pass of a kind no voice outside C holds counts for 1; under `might`, a pass of any kind C holds."""
        w=s.w; C=s.C
        if any(w.has(v,'waive') for v in C): return True
        out=w.live-C; ks=set()
        for v in C:
            k=w.kinds(v)
            if k: ks|=k
        for k in sorted(ks):
            if s.mode=='can' and any(w.has(v,'evidence/'+k) for v in out): continue
            if w.count({v for v in C if w.has(v,'evidence/'+k)},frozenset(),s.Ey)>=1: return True
        return False
def strategies(chg_of,X,n,C,w,mode,bundle,cite,subj0):
    """The changes a coalition may propose for a decision, and its choices: under `can`, the name alone and, where the
    charter's rule reads `subjects`, with rotations of none of C's own seats, each one, every seat of one cell it admitted,
    or all of them; no new vouches or every one, where that can hurt; and the citations, all or only what the block must,
    where that can matter. Under `might`, the name alone, with every seat of C as a subject where that helps."""
    alls=sorted((v for v in C if v in w.nm and ('seat/'+w.nm[v])!=n),key=w.key) if bundle else []
    if mode=='might':
        yield chg_of(X,(n,),subj0),True,frozenset(alls),'full'; return
    one=[v for v in alls if rep(v)]
    cells=[(v,hyp(v[1],1)) for v in one if is_hyp(v) and hyp(v[1],1) in C]
    Bs=[()]+[(v,) for v in one]+cells
    if len(alls)>1 and tuple(alls) not in Bs: Bs.append(tuple(alls))
    if subj0 is not None: base=set(subj0)
    else: base={w.at[n[5:]]} if X=='charter' and n.startswith('seat/') and n[5:] in w.at else set()
    for Bv in Bs:
        names=(n,)+tuple('seat/'+(w.nm[v]+'\0' if is_hyp(v) and v[2]==1 else w.nm[v]) for v in Bv)
        chg=chg_of(X,names,base|set(Bv))
        vs=(False,True) if (chg.share or w.persist) else (True,)
        cs=(cite,) if cite is not None else ('full','min') if chg.share and not chg.cert and w.droppable(X) else ('full',)
        for c in cs:
            for vouch in vs: yield chg,vouch,frozenset(),c
def carry(w,X,n,C,mode,rulers=None,veto=None,proposer=None,own=False,cite=None,subj0=None):
    """Whether C alone can carry out a change of name n of commons X in world w: one of C proposes it (perhaps bundling its
    own seats' rotations), the rule holds as C makes every ruling, pass, waiver and verdict it may, and one of C holding
    `order` makes the block, apart from every certified term. Under `can`, the strategy that works: (vouched, cited,
    certified), or None. subj0: the subjects the name alone has, where an admission is read in a world that holds it."""
    st=w.state
    if 'rule/'+X not in st or refused(w,X,n): return None
    C=frozenset(C); makers=sorted((v for v in C if w.has(v,'order') and rep(v)),key=w.key)
    au=sorted((v for v in C if w.has(v,'propose') and rep(v)),key=w.key) if proposer is None else [proposer]
    if not makers or not au: return None
    cache=w.memo.setdefault('chg',{})
    def chg_of(X,names,subj):
        k=(X,names,None if subj is None else frozenset(subj))
        if k not in cache: cache[k]=Change(w,X,names,subj)
        return cache[k]
    bundle=X=='charter' and mentions(st['rule/charter'][1],'subjects')
    for chg,vouch,plus,c in strategies(chg_of,X,n,C,w,mode,bundle,cite,subj0):
        rd=Reading(chg,C,mode,vouch,rulers,veto,plus,c,own)
        aa=au if chg.flags&{'author','sponsors'} else au[:1]                     # the author matters only where it is set apart
        ms=makers if chg.cert else makers[:1]                                    # the maker only where it is apart: certified
        for a in aa:
            for mk in ms:
                if rd.holds(chg.rule,a,mk): return (vouch,c,chg.cert)
    return None
def refused(w,X,n):
    """Section 3: a cell where adoption refuses every change, by its name alone."""
    if X!='charter': return False
    st=w.state
    if 'sealed' in st and not n.startswith('ended/'): return True
    if n.startswith('commons/') and n[8:] in commons_of(st): return True        # a commons is never removed, and its entry is {}
    if n.startswith('root/') and n[5:] not in w.at: return True                # a root/ entry names a live seat
    if n=='kernel' and len(w.m.kernels)==1: return True                        # an entry names only the one version the ledger lists
    return False
def commons_of(st): return sorted({k[8:] for k in st if k.startswith('commons/')}|{'charter'})
def fewest(can,might,cands,lb,key,limit=LIMIT):
    """Section 6: the fewest of cands for which the change is carried out. None: not even all of them might. Otherwise
    (lo, hi): hi from removing each voice in rising order of id where `can` still holds without it, None where `can` fails
    for all of them; lo the floor raised by trying every set of each size from it in turn, while the sets tried stay
    within the limit: a size is exact where `can` holds for some set of it, and passed where `might` fails for every
    set of it. Exact where lo == hi."""
    C=sorted(cands,key=key)
    if not might(frozenset(C)): return None
    hi=None
    if can(frozenset(C)):
        S=list(C)
        for v in C:
            T=[x for x in S if x!=v]
            if can(frozenset(T)): S=T
        hi=len(S)
    k=max(lb,1); used=0
    assert hi is None or k<=hi,(k,hi)
    while (hi is None or k<hi) and k<=len(C):
        c=math.comb(len(C),k)
        if used+c>limit: return (k,hi)
        used+=c; unsure=False
        for T in itertools.combinations(C,k):
            T=frozenset(T)
            if can(T): return (k,k)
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
class Report:
    def __init__(s,m,R,limit=LIMIT):
        s.m=m; s.R=R; s.limit=limit; s.w=World(m,R); s.I=P.ids_of(m); s.key=s.w.key
        w=s.w; ch=w.ch; live_seats=set(ch.live.values())
        s.signed=frozenset(m.vo(m.seat_of(j)) for j in bits(R) if m.E[j] is not None and m.seat_of(j) in live_seats)&w.live
    def ids(s,vs): return tuple(sorted(s.I(v) for v in vs if not is_hyp(v)))
    def commons(s): return commons_of(s.w.state)
    def breaks(s,X):
        """Section 3: where a commons' names are cut into cells."""
        st=s.w.state; out={''}; r=st.get('rule/'+X)
        if r is not None: ends(r[1],out)
        for k,v in st.items():
            if k.startswith('oblige/') and D(v[1])['commons']==X: out.update(x for x in (D(v[1])['lo'],D(v[1])['hi']) if x is not None)
        if X=='charter':
            for p in FAMILIES: out|={p,after(p)}
            for nm in EXACT: out|={nm,nm+'\0'}
            named=set(s.w.at)
            for k,v in st.items():
                if k.startswith('rule/'): bynames(v[1],named)
            for nm in named: out|={'seat/'+nm,'seat/'+nm+'\0','root/'+nm,'root/'+nm+'\0'}
            for Y in s.commons(): out|={'commons/'+Y,'commons/'+Y+'\0','rule/'+Y,'rule/'+Y+'\0'}
        return sorted(out)
    # ---- one decision
    def can(s,X,n,K,**kw): return carry(s.w,X,n,K,'can',**kw) is not None
    def might(s,X,n,K,**kw): return carry(s.w,X,n,K,'might',**kw) is not None
    def proposers(s,X,n): return sorted((v for v in s.w.live if s.w.has(v,'propose')),key=s.key)
    def orderers(s,X): return sorted((v for v in s.w.live if s.w.has(v,'order')),key=s.key)
    def bundling(s,X): return X=='charter' and mentions(s.w.state['rule/charter'][1],'subjects')
    def term(s,chg,t):
        """Section 5: a term's floor, read with every live voice acting under `might`: the fewest voices it counts that it
        takes. None: no set of voices can make it hold."""
        w=s.w; op=t[0]; L=w.live; au=s.proposers(chg.X,chg.n) or [None]; ms=s.orderers(chg.X) or [None]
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
        w=s.w; L=w.live; X=chg.X; out={v for v in L if w.has(v,'propose') or w.has(v,'order')}
        for t in chg.leaves:
            if t[0] in('count','share'): out|={v for v in L if (t[2]=='subjects' or inr(w.name(v),*t[2])) and w.has(v,'rule/'+t[1])}
            elif t[0]=='by' and t[1] in w.at and w.has(w.at[t[1]],'rule/'+t[2]): out.add(w.at[t[1]])
            elif t[0]=='certified': out|={v for v in L if (t[1]=='subjects' or inr(w.name(v),*t[1])) and w.has(v,'verdict')}
            elif t[0]=='obligation':
                x=D(t[2]); out|={v for v in L if w.has(v,'waive') or (inr(w.name(v),*x['scope']) and any(w.has(v,'evidence/'+k) for k in x['kinds']))}
        if any(t[0]=='share' and 'subjects' in t[5] for t in chg.leaves) and X=='charter': out|=set(L)
        if any(t[0]=='none' for t in chg.leaves): out|={v for v in L if w.has(v,'set-aside')}
        if any(t[0] in('count','share','certified','obligation') for t in chg.leaves): out|={v for v in L if w.has(v,'vouch')}
        return out
    def veto_changes(s,X,n):
        """The changes a proposal of n may be, as far as a `none` can bind them: n alone, and n with one of the live seats
        bundled, where bundling is read."""
        w=s.w; out=[Change(w,X,(n,))]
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
        vals={t:s.term(chg,t) for t in chg.leaves}
        lb=None if chg.rule is None else s.floor(chg,chg.rule,vals)
        can=lambda K: s.can(X,n,K); might=lambda K: s.might(X,n,K)
        few=None if chg.rule is None else fewest(can,might,s.candidates(chg),1 if lb is None else max(1,lb),key,s.limit)
        assert not(lb is None and few is not None),(X,n)
        unsure=set(); needs=[]
        if few is not None:
            for v in L:
                x=three(can(L-{v}),might(L-{v}))
                if x is False: needs.append(v)
                elif x is None: unsure.add(v)
        alone=[]
        for v in L:
            x=three(can({v}),might({v}))
            if x: alone.append(v)
            elif x is None: unsure.add(v)
        signed=three(can(s.signed),might(s.signed))
        terms=tuple((TERMS.index(t[0]),vals[t]) for t in chg.leaves)
        vetoes=[]
        if few is not None and any(t[0]=='none' for c in s.veto_changes(X,n) for t in c.leaves):
            for v in sorted(L,key=key):
                if not s.may_veto(X,n,v): continue
                got=False
                for a in s.proposers(X,n):
                    op=three(s.can(X,n,L,proposer=a),s.might(X,n,L,proposer=a))
                    if op is False: continue
                    cl=three(s.can(X,n,L,proposer=a,veto=v),s.might(X,n,L,proposer=a,veto=v))
                    if op and cl is False: got=True; break
                    if cl is not True: got=None
                if got: vetoes.append(v)
                elif got is None: unsure.add(v)
        aside=[v for v in L if w.has(v,'set-aside')]
        stall=[]
        if X!='charter' and chg.met:
            for v in L:
                x=three(s.stall(X,{v},'can'),s.stall(X,{v},'might'))
                if x: stall.append(v)
                elif x is None: unsure.add(v)
        duties=[]
        au=s.proposers(X,n) or [None]
        for i,d in (chg.obs if chg.rule is not None else ()):
            x=D(d); rd=Reading(chg,L,'can')
            duties.append((i,s.ids(v for v in L if w.has(v,'waive')),
                           s.ids(v for v in rd.evid(d,L) if any(w.count({v},rd.gone(x['apart'],a))>=1 for a in au)),
                           s.ids(v for v in L if w.has(v,'set-aside'))))
        benches=tuple((t[2],s.ids(v for v in L if rd_in(w,chg,v,t[1]) and w.has(v,'verdict'))) for t in chg.leaves if t[0]=='certified')
        return (few,terms,s.ids(needs),s.ids(alone),signed,s.ids(vetoes),s.ids(aside),s.ids(stall),tuple(duties),benches,s.ids(unsure))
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
        any obligation does."""
        k=('trap',X,frozenset(K),mode)
        if k not in s.w.memo:
            s.w.memo[k]=any(carry(s.w,X,lo,K,mode,own=True) is not None for lo in s.breaks(X))
        return s.w.memo[k]
    def stall(s,X,K,mode):
        """Whether K can bind every later proposal of X that reads `met` to an obligation no voice outside it can clear:
        nobody outside holds `rule/waive`, and K holds `oblige`, or carries out a change with a standing obligation of its
        own."""
        w=s.w; K=frozenset(K)
        if any(w.has(v,'waive') for v in w.live-K): return False
        return any(w.has(v,'oblige') for v in K) or s.trap(X,K,mode)
    def stall_fewest(s,X):
        if X=='charter': return None
        w=s.w; L=w.live; chs=[Change(w,X,(lo,)) for lo in s.breaks(X)]
        if not any(c.met for c in chs): return None
        lbs=[]; stops=False
        for c in chs:
            if c.rule is None: continue
            vals={t:s.term(c,t) for t in c.leaves}; f=s.floor(c,c.rule,vals)
            if f is not None: lbs.append(max(1,f))
            if c.met and f is not None and not stops: stops=carry(w,X,c.n,L,'might') is not None
        if not stops: return None                                               # no cell that reads met can be carried out: a stall stops nothing
        lb=max(1 if any(w.has(v,'oblige') for v in L) else min(lbs),len([v for v in L if w.has(v,'waive')]))   # every holder of rule/waive is in it
        cands=set()
        for c in chs: cands|=s.candidates(c)
        cands|={v for v in L if w.has(v,'waive') or w.has(v,'oblige') or w.kinds(v)}
        return fewest(lambda K: s.stall(X,K,'can'),lambda K: s.stall(X,K,'might'),cands,lb,s.key,s.limit)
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
    def run(s,K,mode,confirms,cite):
        """One pass of the closure to a fixed point: admissions in rising order of first name, then confirmations of every
        live seat that isn't a root, then rotations, each in rising order of id, repeated until nothing changes. Under
        `can`, each step is one K carries out with its vouches and citations so far, vouching now only where it must, and
        the change of rule/charter is tried after each; under `might`, at the fixed point. Gives (grows, takes)."""
        w=s.w.copy(); st=w.state; w.persist=mode=='can' and any(t[0]=='share' for t in terms_of(st['rule/charter'][1],[]))
        C=set(K); cs=s.growth_cells(); N=s.big(); inf=False; can=mode=='can'
        def keep(w,res):                                                         # a vouch made and a citation of everything stay
            if res is None or not can: return w
            if res[0] and not internal(w,C)<=w.vouched: w=w.vouch(C)
            if cite=='min' and res[2] and not w.full: w=w.copy(); w.full=True
            return w
        tk=lambda w: carry(w,'charter','rule/charter',C,mode,cite=cite if can else None) is not None
        after=lambda w,took: took or (can and tk(w))                             # under can, the take is tried after every step
        took=after(w,False)
        anyr=counted_anywhere(st['rule/charter'][1])
        changed=True
        while changed:
            changed=False
            for lo,hi in cs:
                if lo in w.at: continue
                res=carry(w,'charter','seat/'+lo,C,mode,cite=cite if can else None)
                if res is None: continue
                n=finite(lo,hi) or N
                if can:
                    rulers=sorted((v for v in C if any(w.has(v,'rule/'+a) for a in counted_as_read(Change(w,'charter',('seat/'+lo,))))),key=s.key)
                    sp=list(rulers)
                    for v in list(sp):
                        if carry(w,'charter','seat/'+lo,C,mode,rulers=[x for x in sp if x!=v],cite=cite) is not None: sp.remove(v)
                    res=carry(w,'charter','seat/'+lo,C,mode,rulers=sp,cite=cite) or res
                    w2,h=w.admit(lo,n,sp,sp,sp); w2=keep(w2,res)
                else:
                    rulers=[v for v in C if any(w.has(v,'rule/'+a) for a in anyr)]
                    w2,h=w.admit(lo,n,rulers,(),rulers)
                    nec=[v for v in rulers if carry(w2,'charter','seat/'+lo,C|set(h),mode,rulers=(C|set(h))-{v},subj0=()) is None]
                    for x in h: w2.apart_spons[x]=frozenset(nec)
                w=w2; C|=set(h); changed=True
                took=after(w,took)
            if confirms:
                for v in sorted(w.live,key=s.key):
                    if v in w.roots or not rep(v) or (confirms=='mine' and not is_hyp(v)): continue
                    res=carry(w,'charter','root/'+w.nm[v],C,mode,cite=cite if can else None)
                    if res is None: continue
                    grp=[x for x in w.live if is_hyp(x) and x[1]==v[1]] if is_hyp(v) else [v]
                    w=keep(w.confirm(grp),res); changed=True
                    if is_hyp(v) and finite(*next(c for c in cs if c[0]==v[1])) is None: inf=True
                    took=after(w,took)
            for v in sorted(w.real,key=s.key):
                if v in w.up: continue
                res=carry(w,'charter','seat/'+w.nm[v],C,mode,cite=cite if can else None)
                if res is None: continue
                w=keep(w.rotate(v),res); C.add(v); changed=True
                took=after(w,took)
        return (inf,took or tk(w))
    def closure(s,K,mode):
        """K's admissions, confirmations and rotations, each where it alone can carry it out, until nothing more opens.
        Gives (grows, takes): whether it confirmed roots in a cell of unlimited names, and whether it can then change
        rule/charter. Under `can`, the orders it tries confirm every seat they can, only seats K admitted, or none, each citing everything and,
        where a share-of is read and some vouch may be left out, only what it must; under `might`, one closure."""
        w=s.w; st=w.state
        if 'sealed' in st or 'rule/charter' not in st: return (False,False)
        if mode=='might': return s.run(K,'might','all',None)
        cites=['full']+(['min'] if any(t[0]=='share' for t in terms_of(st['rule/charter'][1],[])) and w.droppable('charter') else [])
        g=t=False
        for c in cites:
            for conf in ('all','mine',None):
                if t and (g or not conf): continue
                x=s.run(K,'can',conf,c); g=g or x[0]; t=t or x[1]
        return (g,t)
    def growth(s):
        w=s.w; L=w.live; key=s.key
        cache={}
        def cl(K,mode):
            k=(frozenset(K),mode)
            if k not in cache: cache[k]=s.closure(K,mode)
            return cache[k]
        cands=set()
        names=['seat/'+lo for lo,_ in s.growth_cells()]+['root/'+lo for lo,_ in s.growth_cells()]+['seat/'+nm for nm in w.at]+['root/'+nm for nm in w.at]+['rule/charter']
        for nm in names:
            if 'rule/charter' in w.state: cands|=s.candidates(Change(w,'charter',(nm,)))
        a=fewest(lambda K: cl(K,'can')[0],lambda K: cl(K,'might')[0],cands,1,key,s.limit) if 'rule/charter' in w.state and 'sealed' not in w.state else None
        b=fewest(lambda K: cl(K,'can')[1],lambda K: cl(K,'might')[1],cands,1,key,s.limit) if 'rule/charter' in w.state and 'sealed' not in w.state else None
        ga=[]; ta=[]; uns=set()
        for v in L:
            x=three(cl({v},'can')[0],cl({v},'might')[0])
            if x: ga.append(v)
            elif x is None: uns.add(v)
            y=three(cl({v},'can')[1],cl({v},'might')[1])
            if y: ta.append(v)
            elif y is None: uns.add(v)
        return (a,s.ids(ga),b,s.ids(ta),s.ids(uns))
    def powers(s):
        w=s.w; return tuple((name,s.ids(v for v in w.live if w.has(v,a))) for name,a in POWERS)
    def report(s):
        w=s.w
        cs=tuple((X,s.ids(v for v in w.live if w.has(v,'order')),s.stall_fewest(X),s.cells(X)) for X in s.commons())
        return (cs,s.ids(w.live),s.ids(w.live-s.signed),s.powers(),s.growth())
def rd_in(w,chg,v,sc):
    """Whether a live voice is in a term's `by`: the single-name change's subjects where it is `subjects`."""
    return v in chg.subj if sc=='subjects' else inr(w.name(v),*sc)
def report(m,R,limit=LIMIT): return Report(m,R,limit).report()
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
    for Y,_,_,cs in rep[0]:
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
    ds=[d for X,_,_,c in cs for lo,hi,d in c if d is not None and d[0] is not None]
    if ds:
        common=set(ds[0][2]).intersection(*[set(d[2]) for d in ds])
        for v in sorted(common): out.append(("If this voice's key is lost, nothing can change.",(v,)))
        if unsigned and all(d[4] is False for d in ds): out.append(('If the keys that never signed are lost, nothing can change.',unsigned))
    aside=dict(powers)['rule/set-aside']
    if aside: out.append(('One seat can set aside any evidence or veto.' if len(aside)==1 else '%d seats can each set aside any evidence or veto.'%len(aside),aside))
    ch=[c for X,_,_,c in cs if X=='charter'][0]
    if all(d is None for lo,hi,d in ch if not lo.startswith('ended/')): out.append(('The charter is sealed: of its entries, only endings of keys can change.',()))
    kd=cell_of(rep,'charter','kernel')
    if kd is not None and kd[0] is not None and kd[0][0]==kd[0][1] and (tk is None or kd[0][0]<tk[0]):
        k=kd[0][0]; out.append(('One seat alone can change the kernel version.' if k==1 else '%d seats acting together can change the kernel version.'%k,kd[3] if k==1 else ()))
    return out
