"""The rules of docs/strength.md, draft 1: the strength report, and question 7 of a proof. Built on
research/proofs/model.py, loaded as it is into a private copy (which loads the verdicts, judging and blocks models the same
way), so nothing there changes. Question 7 is taught to that copy only: its question form, its answer and its checker.

The report is a function of a reach: the charter in force there, genesis, and the graph (sponsors at admission, full
vouches, roots). It reads no evidence, ruling, obligation event or proposal: it says what the charter lets voices do,
starting from a record with none of them. Its world for a decision is a single-name change in one cell of a commons'
names, and a coalition K of live voices who alone act: one of them proposes it, they make every ruling, pass, waiver and
verdict they may and no ruling a `none` term counts, nobody else does anything, and a live orderer of the commons, one of
them or not, makes the block, apart from every `certified` term as a maker is.

The model's capabilities are the judging model's: a seat's entry lists actions, each on every name of every commons, and
`rule` stands for every opaque `rule/<action>`. The text's regional capabilities are the same tests on ranges; the model
can't express them, so they are listed in strength.md section 13 for the kernel's cases."""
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
POWERS=(('rule/set-aside','set-aside'),('rule/waive','waive'),('oblige','oblige'))   # an action anywhere, as the text and the model name it
HYP=('seat','hypothetical',None)                             # growth: the seat a coalition admits, before it exists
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
def meets(sc,lo,hi):
    """Whether a seat range and the names [lo, hi) share a name."""
    a,b=sc
    return (b is None or lo<b) and (hi is None or a<hi)
class Graph:
    """The voices of a reach and what they hold, and the counting graph; or the same with one more voice, a seat a coalition
    admitted (growth). Voices are the judging model's: a voice is named by the seat that began it."""
    def __init__(s,m,R):
        s.m=m; ch=s.ch=m.line(R); s.state=ch.state; E,roots=m.graph(R,ch); s.E=E; s.roots=roots
        s.seat={m.vo(x):x for x in ch.live.values()}; s.live=frozenset(s.seat); s.memo={}
        s.at={x[2]:m.vo(x) for x in ch.live.values()}; s.extra=None
    def name(s,v): return v[2] if v!=HYP else s.extra[0]
    def acts(s,v): return None if v==HYP else s.m.grants[s.seat[v]]['acts']
    def has(s,v,a):
        """Whether a voice holds an action, on the names in question. A seat a coalition admits holds every one."""
        if v==HYP: return True
        x=s.acts(v)
        if a.startswith('rule/'): a='rule'
        return a in x
    def spons(s,v): return s.extra[1] if v==HYP else s.m.admitted(v,s.ch)
    def count(s,S,gone=frozenset()):
        key=(frozenset(S),frozenset(gone))
        if key not in s.memo: s.memo[key]=J.count(s.E,s.roots,key[0],key[1])
        return s.memo[key]
    def admit(s,name,sponsors):
        """The graph after a coalition admits a seat at a free name, holding every capability, sponsored by those of it
        whose rulings counted: one more voice, live, no root."""
        g=Graph.__new__(Graph); g.__dict__.update(s.__dict__); g.memo={}
        g.E=frozenset(s.E|{(a,HYP) for a in sponsors}); g.live=s.live|{HYP}; g.at=dict(s.at); g.at[name]=HYP; g.extra=(name,frozenset(sponsors))
        return g
class Cell:
    """One decision: a single-name change at name n of commons X, read in a graph. Each function is a test of section 4."""
    def __init__(s,g,X,n):
        s.g=g; s.X=X; s.n=n; st=g.state; r=st.get('rule/'+X); s.rule=None if r is None else r[1]
        s.subj=frozenset([g.at[n[5:]]]) if X=='charter' and n.startswith('seat/') and n[5:] in g.at else frozenset()
        s.obs=sorted((oid(v[1]),v[1]) for k,v in st.items() if k.startswith('oblige/') and D(v[1])['commons']==X and inr(n,D(v[1])['lo'],D(v[1])['hi']))
        s.leaves=[]; s.flags=set()
        if s.rule is not None: s.walk(s.rule)
        for _,d in s.obs: s.flags|=set(D(d)['apart'])
        s.cert=any(t[0]=='certified' for t in s.leaves)
        s.proposers=sorted((v for v in g.live if g.has(v,'propose')),key=repr)
        s.orderers=frozenset(v for v in g.live if g.has(v,'order'))
    def walk(s,r):
        """The rule as it reads for this name: its leaves in order, a `changes` that misses the name left out, `met` read as
        each obligation that binds the name; and which `apart` flags it uses."""
        op=r[0]
        if op in('all','any'): [s.walk(x) for x in r[1:]]
        elif op=='changes':
            if inr(s.n,r[1],r[2]): s.walk(r[3])
        elif op=='met': s.leaves.extend(('obligation',i,d) for i,d in s.obs)
        elif op=='certified': s.leaves.append(r); s.flags|=set(r[3]); s.walk(r[4])
        else:
            s.leaves.append(r)
            if op in('count','share','none'): s.flags|=set(r[-1])
    # ---- who is set apart, and who is inside a term's seats
    def gone(s,fl,a):
        g=s.g; out=set()
        if a is not None and ('author' in fl or 'sponsors' in fl): out.add(a)
        if a is not None and 'sponsors' in fl: out|=set(g.spons(a))
        if 'subjects' in fl: out|=s.subj
        return frozenset(out)
    def inside(s,v,sc): return v in s.subj if sc=='subjects' else inr(s.g.name(v),*sc)
    def eligible(s,sc,act,among=None):
        return {v for v in (s.g.live if among is None else among) if s.inside(v,sc) and s.g.has(v,act)}
    def evid(s,d,among=None):
        x=D(d); return {v for v in (s.g.live if among is None else among) if inr(s.g.name(v),*x['scope']) and any(s.g.has(v,'evidence/'+k) for k in x['kinds'])}
    def forbid(s,act,a):
        """The voices a `none` term binding the name would count for a ruling of act, the proposal being a's: they don't
        make it, and so it counts nowhere for them."""
        out=set()
        for t in s.leaves:
            if t[0]=='none' and t[1]==act: out|={v for v in s.g.live if s.inside(v,t[2])}-s.gone(t[3],a)
        return frozenset(out-{s.veto})
    veto=None                                                                   # a voice that makes every ruling a none counts
    def vetoes(s):
        """The voices whose ruling of each none action closes the decision, where every live voice does all it may and
        it opens, for some proposer: so a veto that another way through survives isn't one."""
        g=s.g; L=g.live; ms=sorted(s.orderers,key=repr); out=set()
        if s.rule is None or not ms or not any(t[0]=='none' for t in s.leaves): return out
        for v in sorted(L,key=repr):
            if not g.has(v,'rule'): continue
            for a in s.proposers:
                if not any(s.holds(s.rule,L,a,mk) for mk in ms): continue
                s.veto=v
                try: closed=not any(s.holds(s.rule,L,a,mk) for mk in ms)
                finally: s.veto=None
                if closed: out.add(v); break
        return out
    # ---- the rule, with only K acting (section 4)
    def holds(s,r,K,a,mk,syb=None):
        """Whether the rule holds when the voices K alone act, a proposing it and mk making the block. syb: the seat ranges
        where K can grow, read as unlimited roots, each holding every capability (section 7)."""
        g=s.g; op=r[0]; f=lambda x: s.holds(x,K,a,mk,syb)
        if op=='all': return all(f(x) for x in r[1:])
        if op=='any': return any(f(x) for x in r[1:])
        if op=='changes': return not inr(s.n,r[1],r[2]) or f(r[3])
        if op=='none':                                                          # nobody rules it but a veto being tried
            v=s.veto; return not(v is not None and s.inside(v,r[2]) and v not in s.gone(r[3],a) and g.has(v,'rule/'+r[1]))
        if op=='by': v=g.at.get(r[1]); return v is not None and v in K and g.has(v,'rule/'+r[2]) and v not in s.forbid(r[2],a)
        if op=='met': return syb is not None or all(s.duty(d,K,a) for _,d in s.obs)
        def many(sc,act=None):
            """Unlimited roots in a term's seats: a cell K can grow in, inside them, where no none forbids the ruling."""
            if syb is None or sc=='subjects': return False
            return any(meets(sc,lo,hi) and (act is None or not any(t[0]=='none' and t[1]==act and t[2]!='subjects' and inr(lo,*t[2]) for t in s.leaves)) for lo,hi in syb)
        if op=='count':
            if many(r[2],r[1]): return True
            return g.count(s.eligible(r[2],'rule/'+r[1],K)-s.forbid(r[1],a),s.gone(r[4],a))>=r[3]
        if op=='share':
            El=s.eligible(r[2],'rule/'+r[1]); gn=s.gone(r[5],a); y=g.count((El&set(K))-s.forbid(r[1],a),gn); e=g.count(El,gn)
            if many(r[2],r[1]): return r[4]>r[3] or y>=e
            return y>=1 and y*r[4]>=r[3]*e
        if op=='certified':
            if not f(r[4]): return False
            if many(r[1]): return True
            return g.count(s.eligible(r[1],'verdict',K),s.gone(r[3],a)|({mk} if mk is not None else set()))>=r[2]
        raise ValueError(op)
    def duty(s,d,K,a):
        """An obligation K can clear: one of K holds `rule/waive` on its region, or K's passes count for its at-least."""
        g=s.g; x=D(d)
        if any(g.has(v,'waive') for v in K): return True
        return g.count(s.evid(d,K),s.gone(x['apart'],a))>=x['t']
    def carry(s,K,makers=None,syb=None):
        """Whether K alone can carry out the change: some one of K proposes it, the rule holds, and some live orderer of
        the commons (in makers, every one by default) makes its block, apart from every certified term."""
        if s.rule is None: return False
        K=frozenset(K); makers=s.orderers if makers is None else frozenset(makers)
        if syb is not None:                                                     # one of K proposes, or a root it admitted; such a root orders
            return any(s.holds(s.rule,K,a,None,syb) for a in sorted((v for v in K if s.g.has(v,'propose')),key=repr)+[None])
        if not makers: return False
        au=sorted((v for v in K if s.g.has(v,'propose')),key=repr)
        if not au: return False
        if not s.flags&{'author','sponsors'}: au=au[:1]                          # the author matters only where it is set apart
        ms=sorted(makers,key=repr) if s.cert else [min(makers,key=repr)]         # the maker only where it is apart: certified
        return any(s.holds(s.rule,K,a,mk) for a in au for mk in ms)
    # ---- each term alone, and the floor they give (section 5)
    def term(s,t):
        """The fewest voices that make one term hold, alone: over every proposer and orderer. None: it can't."""
        g=s.g; op=t[0]; au=s.proposers or [None]; ms=sorted(s.orderers,key=repr) or [None]
        if op=='none': return 0
        if op=='by': v=g.at.get(t[1]); return 1 if v is not None and g.has(v,'rule/'+t[2]) and any(v not in s.forbid(t[2],a) for a in au) else None
        if op=='count':
            return t[3] if any(g.count(s.eligible(t[2],'rule/'+t[1])-s.forbid(t[1],a),s.gone(t[4],a))>=t[3] for a in au) else None
        if op=='share':
            out=[]
            for a in au:
                El=s.eligible(t[2],'rule/'+t[1]); gn=s.gone(t[5],a); e=g.count(El,gn); y=g.count(El-s.forbid(t[1],a),gn)
                if y>=1 and y*t[4]>=t[3]*e: out.append(max(1,-(-t[3]*e//t[4])))
            return min(out) if out else None
        if op=='obligation':
            x=D(t[2])
            if any(g.has(v,'waive') for v in g.live): return 1
            return x['t'] if any(g.count(s.evid(t[2]),s.gone(x['apart'],a))>=x['t'] for a in au) else None
        if op=='certified':
            return t[2] if any(g.count(s.eligible(t[1],'verdict'),s.gone(t[3],a)|({mk} if mk is not None else set()))>=t[2] for a in au for mk in ms) else None
        raise ValueError(op)
    def floor(s,r,vals):
        """The rule's floor: its terms' values, all by the largest, any by the smallest, met by its obligations' largest.
        None: no set of voices can make it hold."""
        op=r[0]; f=lambda x: s.floor(x,vals)
        mx=lambda xs: None if any(x is None for x in xs) else max(xs,default=0)
        if op=='all': return mx([f(x) for x in r[1:]])
        if op=='any': xs=[y for y in (f(x) for x in r[1:]) if y is not None]; return min(xs) if xs else None
        if op=='changes': return f(r[3]) if inr(s.n,r[1],r[2]) else 0
        if op=='met': return mx([vals[('obligation',i,d)] for i,d in s.obs])
        if op=='certified': return mx([vals[r],f(r[4])])
        return vals[r]
    def candidates(s):
        """The voices that can do anything the decision counts: propose, a counted ruling, a verdict, a waiver or a pass of an
        obligation that binds it."""
        g=s.g; acts={'propose'}|{'rule/'+t[1] for t in s.leaves if t[0] in('count','share')}|{'rule/'+t[2] for t in s.leaves if t[0]=='by'}
        if s.cert: acts.add('verdict')
        if s.obs: acts.add('waive')
        out={v for v in g.live if any(g.has(v,a) for a in acts)}
        for _,d in s.obs: out|=s.evid(d)
        return out
def fewest(pred,cands,lb,key,limit=LIMIT):
    """Section 6: the fewest of cands for which pred holds, pred monotone. None: not even all of them. Otherwise [lo, hi]:
    hi from removing each voice in rising order of id where pred still holds without it, lo the floor raised by trying every
    set of each size from it in turn, while the sets tried stay within the limit. Exact where lo == hi."""
    C=sorted(cands,key=key)
    if not pred(frozenset(C)): return None
    S=list(C)
    for v in C:
        T=[x for x in S if x!=v]
        if pred(frozenset(T)): S=T
    hi=len(S); k=max(lb,1); used=0
    assert k<=hi,(k,hi)
    while k<hi:
        c=math.comb(len(C),k)
        if used+c>limit: return (k,hi)
        used+=c
        if any(pred(frozenset(T)) for T in itertools.combinations(C,k)): return (k,k)
        k+=1
    return (hi,hi)
# ---- the report
class Report:
    def __init__(s,m,R,limit=LIMIT):
        s.m=m; s.R=R; s.limit=limit; s.g=Graph(m,R); s.I=P.ids_of(m); s.key=lambda v: s.I(v)
        g=s.g; s.signed=frozenset(m.vo(m.seat_of(j)) for j in bits(R) if m.E[j] is not None)&g.live
    def ids(s,vs): return tuple(sorted(s.I(v) for v in vs))
    def commons(s): return sorted({k[8:] for k in s.g.state if k.startswith('commons/')}|{'charter'})
    def breaks(s,X):
        """Section 3: where a commons' names are cut into cells."""
        st=s.g.state; out={''}; r=st.get('rule/'+X)
        if r is not None: ends(r[1],out)
        for k,v in st.items():
            if k.startswith('oblige/') and D(v[1])['commons']==X: out.update(x for x in (D(v[1])['lo'],D(v[1])['hi']) if x is not None)
        if X=='charter':
            for p in FAMILIES: out|={p,after(p)}
            for nm in EXACT: out|={nm,nm+'\0'}
            for nm in s.g.at: out|={'seat/'+nm,'seat/'+nm+'\0','root/'+nm,'root/'+nm+'\0'}
            for Y in s.commons(): out|={'commons/'+Y,'commons/'+Y+'\0','rule/'+Y,'rule/'+Y+'\0'}
        return sorted(out)
    def refused(s,X,n):
        """Section 3: a cell where adoption refuses every change, by its name alone."""
        if X!='charter': return False
        st=s.g.state
        if 'sealed' in st and not n.startswith('ended/'): return True
        if n.startswith('commons/') and n[8:] in s.commons(): return True          # a commons is never removed, and its entry is {}
        if n.startswith('root/') and n[5:] not in s.g.at: return True              # a root/ entry names a live seat
        return False
    def decision(s,X,n,g=None):
        g=g or s.g; c=Cell(g,X,n); key=s.key
        vals={t:c.term(t) for t in c.leaves}
        lb=None if c.rule is None else c.floor(c.rule,vals)
        few=None if lb is None and c.rule is None else fewest(c.carry,c.candidates(),1 if lb is None else max(1,lb),key,s.limit)
        assert not(lb is None and few is not None),(X,n)
        whole=few is not None
        needs=[v for v in g.live if whole and not c.carry(g.live-{v},c.orderers-{v})]
        alone=[v for v in g.live if c.carry({v})]
        signed=bool(c.carry(s.signed,c.orderers&s.signed))
        terms=tuple((TERMS.index(t[0]),vals[t]) for t in c.leaves)
        au=c.proposers
        vetoes=c.vetoes()
        aside={v for v in g.live if g.has(v,'set-aside')}
        stall={v for v in g.live if g.has(v,'oblige')} if X!='charter' else set()
        duties=[]
        for i,d in c.obs:
            x=D(d)
            duties.append((i,s.ids(v for v in g.live if g.has(v,'waive')),
                           s.ids(v for v in c.evid(d) if any(g.count({v},c.gone(x['apart'],a))>=1 for a in au)),
                           s.ids(v for v in g.live if g.has(v,'set-aside'))))
        benches=tuple((t[2],s.ids(c.eligible(t[1],'verdict'))) for t in c.leaves if t[0]=='certified')
        return (few,terms,s.ids(needs),s.ids(alone),signed,s.ids(vetoes),s.ids(aside),s.ids(stall),tuple(duties),benches)
    def cells(s,X):
        b=s.breaks(X); out=[]
        for lo,hi in zip(b,b[1:]+[None]):
            d=None if s.refused(X,lo) else s.decision(X,lo)
            if out and out[-1][2]==d: out[-1]=(out[-1][0],hi,d)               # equal neighbors merge
            else: out.append((lo,hi,d))
        return tuple(out)
    # ---- growth (section 7)
    def growth_cells(s):
        """The seat names cut where the charter's seat/ and root/ cells are, and where a counting term of rule/charter reads."""
        st=s.g.state; b={''}
        for x in s.breaks('charter'):
            for p in ('seat/','root/'):
                if x.startswith(p): b.add(x[5:])
        r=st.get('rule/charter')
        if r is not None: scopes(r[1],b)
        b=sorted(b); return [(lo,hi) for lo,hi in zip(b,b[1:]+[None]) if lo not in s.g.at]
    def grows(s,K,lo):
        """Whether K alone can admit a seat at name lo and then, with that seat, confirm it as a root."""
        g=s.g; st=g.state
        if 'sealed' in st or 'rule/charter' not in st: return False
        c=Cell(g,'charter','seat/'+lo); acts=J.counted(c.rule)
        if not c.orderers: return False
        for a in sorted((v for v in K if g.has(v,'propose')),key=repr):            # its sponsors are those of K whose rulings it counts
            for mk in (sorted(c.orderers,key=repr) if c.cert else [min(c.orderers,key=repr)]):
                if not c.holds(c.rule,frozenset(K),a,mk): continue
                sp={v for v in K if g.has(v,'rule') and any(v not in c.forbid(x,a) for x in acts)}
                h=g.admit(lo,sp); d=Cell(h,'charter','root/'+lo)
                if d.carry(set(K)|{HYP},d.orderers): return True
        return False
    def growth(s):
        g=s.g; cs=s.growth_cells()
        grow=lambda K: [c for c in cs if s.grows(K,c[0])]
        rc=Cell(g,'charter','rule/charter')
        control=lambda K: bool(grow(K)) and rc.carry(K,syb=grow(K))
        cands=set().union(set(),*[Cell(g,'charter','seat/'+lo).candidates()|Cell(g,'charter','root/'+lo).candidates() for lo,_ in cs])
        lbs=[]
        for lo,_ in cs:
            c=Cell(g,'charter','seat/'+lo); vals={t:c.term(t) for t in c.leaves}; f=None if c.rule is None else c.floor(c.rule,vals)
            if f is not None: lbs.append(max(1,f))
        lb=min(lbs,default=1)
        a=fewest(lambda K: bool(grow(K)),cands,lb,s.key,s.limit) if cs else None
        b=fewest(control,cands,lb,s.key,s.limit) if a is not None else None
        return (a,s.ids(v for v in g.live if grow({v})),b,s.ids(v for v in g.live if control({v})))
    def powers(s):
        g=s.g; return tuple((name,s.ids(v for v in g.live if g.has(v,a))) for name,a in POWERS)
    def report(s):
        g=s.g
        cs=tuple((X,s.ids(v for v in g.live if g.has(v,'order')),s.cells(X)) for X in s.commons())
        return (cs,s.ids(g.live-s.signed),s.powers(),s.growth())
def report(m,R,limit=LIMIT): return Report(m,R,limit).report()
# ---- question 7, in the proofs model's copy only
_answer,_qshape,_qids,_question=P.answer,P.qshape,P.question_ids,P.Checker.question
P.QUESTIONS=P.QUESTIONS+('strength',)
def qshape(q): return q==('strength',) or (isinstance(q,tuple) and bool(q) and q[0]!='strength' and _qshape(q))
def answer(m,R,q,I):
    """Question 7: the report in R, in the envelope every answer has. It needs no kernel version and has no subject."""
    if q[0]!='strength': return _answer(m,R,q,I)
    ch=m.line(R)
    return (I(ch.at),m.kv(ch),report(m,R),P.kvb(m,ch),tuple(sorted(I(x) for x in m.line_marks(ch))))
def question_ids(m,q): return q if q[0]=='strength' else _qids(m,q)
def question(q,idx,stab): return q if q[0]=='strength' else _question(q,idx,stab)
P.qshape,P.answer,P.question_ids,P.Checker.question=qshape,answer,question_ids,staticmethod(question)
Model,Checker,prove,reach,ids_of,sid=P.Model,P.Checker,P.prove,P.reach,P.ids_of,P.sid
# ---- the four sentences of the constitution, read off a report (section 8)
def sentences(rep):
    """The constitution's four sentences, where the report says them, each with the voices it names."""
    cs,unsigned,powers,gr=rep; out=[]
    if gr[2]==(1,1): out.append(('Any one seat can admit unlimited voices and then decide anything.',gr[3]))
    elif gr[0]==(1,1): out.append(('Any one seat can admit unlimited voices.',gr[1]))
    ch=dict((X,c) for X,_,c in cs)['charter']
    rc=next(d for lo,hi,d in ch if lo<='rule/charter' and (hi is None or 'rule/charter'<hi))
    if rc is not None and rc[0] is not None and rc[0][0]==rc[0][1]:
        k=rc[0][0]; out.append(('One seat alone can amend every clause.' if k==1 else '%d seats acting together can amend every clause.'%k,()))
    live=[d for X,_,c in cs for lo,hi,d in c if d is not None and d[0] is not None]
    if live:
        common=set(live[0][2]).intersection(*[set(d[2]) for d in live])
        for v in sorted(common): out.append(("If this voice's key is lost, nothing can change.",(v,)))
        if unsigned and not any(d[4] for d in live): out.append(('If the keys that never signed are lost, nothing can change.',unsigned))
    aside=dict(powers)['rule/set-aside']
    if aside: out.append(('One seat can set aside any evidence.' if len(aside)==1 else '%d seats can each set aside any evidence.'%len(aside),aside))
    return out
