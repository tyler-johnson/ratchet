"""Checks what docs/strength.md promises: named scenarios (A316 on), then random charters, each report against an oracle
that judges, in the verdicts model, every coalition of live voices doing all it may, and nobody else anything: the fewest
that carry out each decision, who it needs, who alone can, whether those who signed can, who can veto it, each term's
value by brute force over the graph, and growth, replayed block by block. Every known value must be what the oracle finds,
and every range must hold it. Usage: sim.py [worlds] [seed]"""
import importlib.util, itertools, os, random, sys, time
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
def cert(t,r,sc=ALL,ap=()): return ('certified',sc,t,ap,r)
# ---- worlds as recipes: a function that builds the same world on any model, so the oracle can build it again
class Book(VS.Book):
    def acts(s,u): return s.m.grants[u]['acts']
    def heads(s):
        """The last event of each chain: what an event cites to reach everything, within the 64 it may list."""
        h={}
        for i,e in enumerate(s.m.E):
            if e is not None: h[e.under]=i
        return sorted(h.values())
    def put(s,u,kind,body,seen=None): return super().put(u,kind,body,s.heads() if seen is None else seen)
    def verdict(s,u,p,seen=None,lie=None,at=None,**kw):
        return super().verdict(u,p,s.heads() if seen is None else seen,lie,at,**kw)
    def everyone(s,p,K=None):
        """Every live seat in K (every one by default) does all it may for p: each ruling the rule counts that no binding
        none would count from it, a waiver and a pass of each obligation on p, then a verdict where the rule is certified."""
        m=s.m; ch=s.ch(); R=s.R(); X=m.E[p].body['commons']; rule=ch.state['rule/'+X][1]; E=m.graph(R,ch)[0]
        names=[n for n,_,_ in m.E[p].body['change']]; nos=V.nones(rule,names[0]) if len(names)==1 else {}
        seats=[ch.live[n] for n in sorted(ch.live) if K is None or n in K]
        for u in seats:
            v=m.vo(u)
            if 'rule' in s.acts(u):
                for a in sorted(V.counted(rule)):
                    if forbidden(m,nos.get(a,()),p,ch,E,v): continue
                    s.say(u,p,a)
        for d in sorted(m.obligations(p,R,ch).values()):
            for u in seats:
                if 'waive' in s.acts(u): s.say(u,p,'waive',ob=oid(d))
                k=[k for k in D(d)['kinds'] if 'evidence/'+k in s.acts(u)]
                if k: s.evidence(u,d,'pass',p,kind=k[0])
        if V.has_cert(rule):
            for u in seats:
                if 'verdict' in s.acts(u): s.verdict(u,p)
    def opens_by(s,p):
        """The live orderers of p's commons with whom p's decision is open, each apart as the maker."""
        m=s.m; ch=s.ch(); R=s.R()
        return {n for n,u in ch.live.items() if 'order' in s.acts(u) and m.judge(p,R,None,None,m.vo(u))['open']}
    def charter(s,u,change,K=None):
        """A charter change by u, everyone in K doing all they may, landed by the first orderer with whom it is open."""
        q=s.propose(u,change,X='charter')
        if q is None: return None
        s.everyone(q,K); ok=sorted(s.opens_by(q))
        return s.land(s.ch().live[ok[0]],q,X='charter') if ok else None
def forbidden(m,nos,p,ch,E,v):
    """Whether a none binding the name would count v's ruling: the judging model's own apart, on the real proposal."""
    for sc,ap in nos:
        inside=v in m.apart(('subjects',),p,ch,E) if sc=='subjects' else inr(v[2],*sc)
        if inside and v not in m.apart(ap,p,ch,E): return True
    return False
def value(n,cur):
    """A change of name n from what it holds: any content, since a decision reads names; a root's entry removed."""
    if n.startswith('root/') and cur is not None: return None
    return ('v',1) if cur!=('v',1) else ('v',2)
def build(recipe,M):
    b=Book(recipe['g'],M); recipe['f'](b); return b
def names_of(rep_model,R):
    m=rep_model; ch=m.line(R); I=model.ids_of(m); return {I(m.vo(u)):n for n,u in ch.live.items()}
# ---- the oracle: every coalition, judged
def subsets(xs):
    xs=sorted(xs)
    for k in range(len(xs)+1):
        for T in itertools.combinations(xs,k): yield frozenset(T)
def oracle(recipe,cells):
    """For each (commons, name): for each coalition K of live seat names, the orderers with whom some proposal by one of K,
    K alone acting, opens."""
    b=build(recipe,V.Model); ch=b.ch(); live=sorted(ch.live); out={c:{} for c in cells}
    for K in subsets(live):
        b=build(recipe,V.Model); m=b.m; ch=b.ch(); ps=[]
        for X,n in cells:
            if X=='charter': cur=ch.state.get(n)
            else: cur=m.manifest(m.chain(b.R(),X,ch)[0][-1]).get(n)
            for a in sorted(K):
                if 'propose' in b.acts(ch.live[a]):
                    p=b.propose(ch.live[a],[(n,cur,value(n,cur))],X=X)
                    if p is not None: ps.append(((X,n),p))
        for c,p in ps:
            if ('rule/'+c[0]) in ch.state: b.everyone(p,K)
        for c,p in ps:
            if ('rule/'+c[0]) in ch.state: out[c][K]=out[c].get(K,set())|b.opens_by(p)
        for c in cells: out[c].setdefault(K,set())
    return out,live
def truth(res,live,makers=None):
    """From one cell's coalitions: the fewest, who it needs, who alone can."""
    ok=lambda K,M=None: bool(res[K]&(set(live) if M is None else M))
    sizes=[len(K) for K in res if ok(K)]; few=min(sizes) if sizes else None
    needs={v for v in live if few is not None and not ok(frozenset(live)-{v},set(live)-{v})}
    alone={v for v in live if ok(frozenset([v]))}
    return few,needs,alone,ok
def grows(recipe,K,nu):
    """Replayed: K admits a seat at nu, holding every capability, and then, with it, confirms it as a root."""
    b=build(recipe,V.Model); ch=b.ch()
    us=[ch.live[a] for a in sorted(K) if 'propose' in b.acts(ch.live[a])]
    allacts=tuple(sorted(set(EVERY)|{a for u in ch.live.values() for a in b.acts(u)}))
    for u in us:
        b2=build(recipe,V.Model); ch2=b2.ch(); u2=ch2.live[u[2]]
        if b2.charter(u2,[('seat/'+nu,None,('seat','k'+nu,allacts))],K) is None: continue
        ch3=b2.ch()
        for w in [ch3.live[a] for a in sorted(set(K)|{nu}) if a in ch3.live and 'propose' in b2.acts(ch3.live[a])]:
            q=b2.propose(w,[('root/'+nu,None,('root',))],X='charter')
            if q is None: continue
            b2.everyone(q,set(K)|{nu})
            if b2.opens_by(q): return True
    return False
def leaves_of(m,p,r,n,out):
    """The oracle's own reading of a rule for one name: its leaves in order, met as the obligations the judging model
    finds on the proposal, in rising order of id."""
    op=r[0]
    if op in('all','any'): [leaves_of(m,p,x,n,out) for x in r[1:]]
    elif op=='changes':
        if inr(n,r[1],r[2]): leaves_of(m,p,r[3],n,out)
    elif op=='met':
        ch=m.line(m.reach[p]); out.extend(('obligation',d) for _,d in sorted((oid(d),d) for d in m.obligations(p,m.reach[p],ch).values()))
    elif op=='certified': out.append(r); leaves_of(m,p,r[4],n,out)
    else: out.append(r)
    return out
def term_truth(recipe,X,n):
    """Each term's fewest by brute force over the graph: for every proposer's real proposal and every orderer, the smallest
    set of live voices that makes the term alone hold, counted by the judging model's count, set apart by its apart."""
    b=build(recipe,V.Model); m=b.m; ch=b.ch(); R=b.R()
    cur=ch.state.get(n) if X=='charter' else m.manifest(m.chain(R,X,ch)[0][-1]).get(n)
    rule=ch.state.get('rule/'+X)
    if rule is None: return ()
    voices={m.vo(u):u for u in ch.live.values()}; has=lambda v,a: a in m.grants[voices[v]]['acts']
    ps=[b.propose(u,[(n,cur,value(n,cur))],X=X) for u in ch.live.values() if 'propose' in m.grants[u]['acts']]
    ps=[p for p in ps if p is not None]; R=b.R(); E,roots=m.graph(R,ch)
    if not ps: return None
    orderers=[v for v in voices if has(v,'order')] or [None]
    cnt=lambda S,gone: J.count(E,roots,S,gone)
    def least(pool,test):
        for k in range(len(pool)+1):
            if any(test(set(T)) for T in itertools.combinations(sorted(pool,key=repr),k)): return k
        return None
    vals=None; kinds=None
    for p in ps:
        L=leaves_of(m,p,rule[1],n,[]); nos=V.nones(rule[1],n); sub=m.apart(('subjects',),p,ch,E)
        inside=lambda v,sc: v in sub if sc=='subjects' else inr(v[2],*sc)
        out=[]
        for t in L:
            if t[0]=='none': out.append(0); continue
            if t[0]=='by':
                v=m.vo(ch.live[t[1]]) if t[1] in ch.live else None
                out.append(1 if v is not None and has(v,'rule') and not forbidden(m,nos.get(t[2],()),p,ch,E,v) else None); continue
            if t[0]=='obligation':
                d=t[1]; x=D(d)
                if any(has(v,'waive') for v in voices): out.append(1); continue
                pool={v for v in voices if inr(v[2],*x['scope']) and any(has(v,'evidence/'+k) for k in x['kinds'])}; gone=m.apart(x['apart'],p,ch,E)
                out.append(least(pool,lambda S: cnt(S,gone)>=x['t']) if cnt(pool,gone)>=x['t'] else None); continue
            if t[0]=='certified':
                pool={v for v in voices if inside(v,t[1]) and has(v,'verdict')}
                ks=[k for k in (least(pool,lambda S,mk=mk: cnt(S,m.apart(t[3],p,ch,E)|({mk} if mk else set()))>=t[2]) for mk in orderers) if k is not None]
                out.append(min(ks) if ks else None); continue
            gone=m.apart(t[-1],p,ch,E)
            pool={v for v in voices if inside(v,t[2]) and has(v,'rule') and not forbidden(m,nos.get(t[1],()),p,ch,E,v)}
            if t[0]=='count': out.append(least(pool,lambda S: cnt(S,gone)>=t[3])); continue
            El={v for v in voices if inside(v,t[2]) and has(v,'rule')}; e=cnt(El,gone)
            out.append(least(pool,lambda S: (lambda y: y>=1 and y*t[4]>=t[3]*e)(cnt(S,gone))))
        kinds=tuple(model.TERMS.index(t[0]) for t in L)
        vals=out if vals is None else [x if y is None else y if x is None else min(x,y) for x,y in zip(vals,out)]
    return tuple(zip(kinds,vals))
def vetoes_truth(recipe,cells):
    """For each cell, the voices whose ruling of a none action closes a proposal that every live voice made open: each
    voice vetoes every proposal of its own world, everyone else doing all they may. Only where something opens."""
    b=build(recipe,V.Model); live=sorted(b.ch().live); out={c:set() for c in cells}
    def world(v):
        b=build(recipe,V.Model); m=b.m; ch=b.ch(); ps=[]
        for X,n in cells:
            if 'rule/'+X not in ch.state: continue
            cur=ch.state.get(n) if X=='charter' else m.manifest(m.chain(b.R(),X,ch)[0][-1]).get(n)
            for a in live:
                if 'propose' in b.acts(ch.live[a]):
                    p=b.propose(ch.live[a],[(n,cur,value(n,cur))],X=X)
                    if p is not None: ps.append(((X,n),p))
        for c,p in ps: b.everyone(p)
        if v is not None and 'rule' in b.acts(ch.live[v]):
            for c,p in ps:
                for a in sorted({t[1] for t in leaves_of(m,p,ch.state['rule/'+c[0]][1],c[1],[]) if t[0]=='none'}): b.say(ch.live[v],p,a)
        return {(c,i):bool(b.opens_by(p)) for i,(c,p) in enumerate(ps)}
    base=world(None)
    for v in live:
        w=world(v)
        for (c,i),o in base.items():
            if o and not w[(c,i)]: out[c].add(v)
    return out,{c for (c,i),o in base.items() if o}
def controls(recipe,K,cells,N):
    """Replayed: K admits and confirms N roots in one of the cells it grows in, then K with them carries out a change of
    rule/charter: true if it can for some cell. None where it can't and N names don't fit in some cell."""
    out=False
    for c in cells:
        x=controls1(recipe,K,c,N)
        if x: return True
        if x is None: out=None
    return out
def controls1(recipe,K,cell,N):
    b=build(recipe,V.Model); C=set(K); lo,hi=cell
    allacts=tuple(sorted(set(EVERY)|{a for u in b.ch().live.values() for a in b.acts(u)}))
    for i in range(N):
        nu=lo+'\x01'*(i+1)
        if hi is not None and not nu<hi: return None
        ch=b.ch(); done=False
        for a in sorted(C):
            if a in ch.live and 'propose' in b.acts(ch.live[a]) and b.charter(ch.live[a],[('seat/'+nu,None,('seat','k'+nu,allacts))],C) is not None: done=True; break
        if not done: return False
        ch=b.ch(); done=False
        for a in sorted(C|{nu}):
            if 'propose' in b.acts(ch.live[a]) and b.charter(ch.live[a],[('root/'+nu,None,('root',))],C|{nu}) is not None: done=True; break
        if not done: return False
        C.add(nu)
    ch=b.ch(); ps=[]
    for a in sorted(C):
        if 'propose' in b.acts(ch.live[a]):
            p=b.propose(ch.live[a],[('rule/charter',ch.state['rule/charter'],('rule',('any',ch.state['rule/charter'][1])))],X='charter')
            if p is not None: ps.append(p)
    for p in ps: b.everyone(p,C)
    return any(b.opens_by(p) for p in ps)
def check_report(recipe,limit=model.LIMIT,St=None,bad=None,growth=True,rng=None):
    """The report of a recipe's world against the oracle. Returns the report."""
    St=St or (lambda k,n=1: None); bad=bad or (lambda k: None)
    rb=build(recipe,model.Model); rm=rb.m; R=rb.R(); rep=model.Report(rm,R,limit); out=rep.report(); nm=names_of(rm,R)
    N=lambda ids: {nm[i] for i in ids}
    cells=[]; claim={}
    for X,_,cs in out[0]:
        for lo,hi,d in cs:
            if d is None: continue
            names=[lo]+[x for x in rep.breaks(X) if lo<x and (hi is None or x<hi)][:3]
            if rng is not None:
                y=lo+rng.choice(['a','~','\x01'])
                if hi is None or y<hi: names.append(y)
            for x in names: cells.append((X,x)); claim[(X,x)]=d
    res,live=oracle(recipe,cells)
    signed=N(out[1])
    signed=set(live)-signed
    for c in cells:
        d=claim[c]; few,needs,alone,ok=truth(res[c],live); St('decisions checked')
        f=d[0]
        if f is None:
            if few is not None: bad('a decision called never that %d voices carry out'%few)
        elif few is None: bad('a decision some voices carry out by the report that none do')
        else:
            if not f[0]<=few<=f[1]: bad('the fewest outside its range')
            if f[0]==f[1]: St('fewest known')
            else: St('fewest a range')
        if N(d[2])!=needs: bad('needs differ'); St('needs differ at %s %r: %s against %s'%(c[0],c[1],sorted(N(d[2])),sorted(needs)))
        if N(d[3])!=alone: bad('alone differs')
        if few is not None and d[4]!=ok(frozenset(signed),signed): bad('whether the voices that signed can differs')
    # each term's value, by brute force over the graph
    for c in cells:
        tv=term_truth(recipe,*c)
        if tv is None: continue
        if tv!=claim[c][1]: bad('a term differs'); St('terms differ at %s %r: %s against %s'%(c[0],c[1],claim[c][1],tv))
        St('terms checked',len(tv))
    # vetoes, by judging: whose ruling closes what everyone opened
    vt,opened=vetoes_truth(recipe,cells)
    for c in cells:
        if c in opened:
            St('veto lists checked')
            if N(claim[c][5])!=vt[c]: bad('vetoes differ'); St('vetoes differ at %s %r: %s against %s'%(c[0],c[1],sorted(N(claim[c][5])),sorted(vt[c])))
    # growth, replayed: who alone can, the fewest, and who alone can then take the charter's rule
    if growth:
        gr=out[3]; cs=rep.growth_cells()
        if len(cs)<=4:
            G1={K:any(grows(recipe,K,lo) for lo,_ in cs) for K in subsets(live) if len(live)<=3 or len(K)<=1}
            g1={v for v in live if G1[frozenset([v])]}
            if N(gr[1])!=g1: bad('who alone can grow differs')
            if len(live)<=3:
                sz=[len(K) for K,v in G1.items() if v]; few=min(sz) if sz else None
                if (gr[0] is None)!=(few is None) or few is not None and not gr[0][0]<=few<=gr[0][1]: bad('the fewest who can grow differs')
                St('growth fewest checked')
            St('growth checked')
            if gr[0] is not None and gr[0][0]==gr[0][1]: St('growth fewest known')
            for v in sorted(g1):
                mine=[c for c in cs if grows(recipe,{v},c[0])]
                x=controls(recipe,{v},mine,3)
                if x is False and v in N(gr[3]): x=controls(recipe,{v},mine,6)
                if x is None: St('control unchecked'); continue
                St('control checked')
                if x!=(v in N(gr[3])): bad('who alone can take the charter after growing differs'); St('control differs for %s: %s'%(v,x))
    return out
# ---- scenarios
def recipe(g,f=lambda b: None): return dict(g=g,f=f)
def rep_of(r,limit=model.LIMIT):
    b=build(r,model.Model); return b,model.Report(b.m,b.R(),limit).report()
def cell(rep,X,n):
    for Y,_,cs in rep[0]:
        if Y==X:
            for lo,hi,d in cs:
                if lo<=n and (hi is None or n<hi): return d
def scenarios():
    out=[]
    def ok(name,v): out.append((name,bool(v)))
    def checked(name,r,**kw):
        fails=[]; check_report(r,bad=fails.append,**kw); ok(name+': the oracle agrees',not fails)
        if fails: print('   ',name,fails[:3])
    I=lambda b,n: model.ids_of(b.m)(b.m.vo(b.ch().live[n]))
    # A316 solo: one seat decides everything, alone, and is needed everywhere
    r=recipe(genesis({'me':EVERY},{'charter':('by','me','approve'),'main':('by','me','approve')}))
    b,rep=rep_of(r); me=I(b,'me'); sen=[x for x,_ in model.sentences(rep)]
    ok('A316 solo: fewest 1 everywhere, needed everywhere',all(d[0]==(1,1) and d[2]==(me,) and d[3]==(me,) for _,_,cs in rep[0] for _,_,d in cs if d is not None))
    ok('A316 solo: the four sentences',"If this voice's key is lost, nothing can change." in sen and 'Any one seat can admit unlimited voices and then decide anything.' in sen
       and 'One seat alone can amend every clause.' in sen and 'One seat can set aside any evidence.' in sen)
    ch=dict((X,c) for X,_,c in rep[0])['charter']
    ok('A316 solo: equal neighbors merge, nine charter cells, four null by name',[(lo,d is None) for lo,_,d in ch]==[('',False),('commons/charter',True),('commons/charter\0',False),('commons/main',True),('commons/main\0',False),('root/',True),('root/me',False),('root/me\0',True),('root0',False)])
    checked('A316',r)
    # A317 council: three of four, and each may veto its own seat's change
    four={'s%d'%i:EVERY for i in range(4)}
    rule=('all',('count','approve',('s','t'),3,()),('changes','seat/','seat0',('none','veto','subjects',())))
    r=recipe(genesis(four,{'charter':rule,'main':('count','approve',('s','t'),3,())}))
    b,rep=rep_of(r); d=cell(rep,'charter','seat/s1'); d2=cell(rep,'charter','note')
    ok('A317 council: three of four, nobody needed',d2[0]==(3,3) and d2[2]==() and d2[5]==())
    ok('A317 council: a seat vetoes a change of its own entry, only',d[0]==(3,3) and d[5]==(I(b,'s1'),) and d[1]==((0,3),(3,0)))
    checked('A317',r)
    # A318 open door: every seat a root, any one admits and confirms anyone
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':C2}))
    b,rep=rep_of(r); gr=rep[3]
    ok('A318 open door: one seat can admit unlimited voices and then decide anything',gr[0]==(1,1) and gr[2]==(1,1) and len(gr[3])==3)
    ok('A318 open door: two seats decide main',cell(rep,'main','a')[0]==(2,2))
    checked('A318',r)
    # A319 roots matter: only s0 is a root, so others count through it; one can admit but confirming needs two
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':('all',('changes','seat/','seat0',C1),('changes','','seat/',C2),('changes','seat0',None,C2)),'main':C2},roots=['s0','s1']))
    b,rep=rep_of(r); gr=rep[3]
    ok('A319 one seat admits, two confirm: growth takes two',cell(rep,'charter','seat/x')[0]==(1,1) and cell(rep,'charter','root/s2')[0]==(2,2) and gr[0]==(2,2))
    checked('A319',r)
    # A320 forbidden rulings: s1 may approve but its approval is also a veto, so it never counts
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':('all',C2,('none','approve',('s1','s2'),()))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A320 a none of the counted action: s1 never counts, s0 and s2 both needed',d[0]==(2,2) and set(d[2])=={I(b,'s0'),I(b,'s2')} and d[5]==(I(b,'s1'),))
    checked('A320',r)
    # A321 share-of with a silent founder: the electorate holds it, so the voices that signed can't
    def f321(b):
        for n in ('s0','s1'): b.put(b.ch().live[n],'vouch',dict(seat=b.ch().live['s2']))
    r=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':('share','approve',ALL,3,3,())}),f321)
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok("A321 unanimous share-of: three, the silent founder named, the signed can't",d[0]==(3,3) and rep[1]==(I(b,'s2'),) and d[4] is False and I(b,'s2') in d[2])
    checked('A321',r)
    # A322 apart: an author and its sponsors set apart cut what counts through them
    def f322(b):
        b.charter(b.ch().live['s0'],[('seat/n0',None,('seat','kn0',EVERY))],{'s0'})
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('all',('met',),('count','approve',ALL,1,('author','sponsors')))},roots=['s0']),f322)
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A322 sponsors apart: s1 counts for nothing and must propose; s0 lends n0 its path without acting',d[0]==(2,2) and d[2]==(I(b,'s1'),) and d[1]==((0,1),))
    checked('A322',r)
    # A323 certified: two judges besides the maker; the only orderer is apart at its own block, so two others judge
    r=recipe(genesis({'s0':EVERY,'s1':[a for a in EVERY if a!='order'],'s2':[a for a in EVERY if a!='order'],'s3':[a for a in EVERY if a not in('order','verdict')]},{'charter':C1,'main':cert(2,('met',))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A323 certified: two judges besides the maker, the maker any orderer',d[0]==(2,2) and d[9]==((2,tuple(sorted(I(b,n) for n in ('s0','s1','s2')))),) and I(b,'s0') in d[2])
    checked('A323',r)
    # A324 an obligation only a waiver can clear: its term is 1, the waivers and refuters named
    Tm=ob('main','',None,('test',),t=3)
    r=recipe(genesis({'s0':EVERY,'s1':[a for a in EVERY if a!='waive'],'s2':[a for a in EVERY if a!='waive']},{'charter':C1,'main':('met',)},[Tm],roots=['s0']))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A324 at-least 3 with one root: only s0 waiving clears it',d[0]==(1,1) and d[1]==((4,1),) and d[8][0][1]==(I(b,'s0'),) and d[2]==(I(b,'s0'),))
    ok('A324 a fail refutes only from a voice that could count: s0 alone',d[8][0][2]==(I(b,'s0'),))
    checked('A324',r)
    # A325 oblige: every holder of oblige on main can stall it; nobody can stall the charter
    r=recipe(genesis({'s0':EVERY,'s1':[a for a in EVERY if a!='oblige']},{'charter':C1,'main':C1}))
    b,rep=rep_of(r)
    ok('A325 stall: s0 can stall main, nobody the charter',cell(rep,'main','a')[7]==(I(b,'s0'),) and cell(rep,'charter','note')[7]==())
    # A326 a range, not a guess: two disjoint pairs, whose floor is 2 and whose fewest is 4; the limit decides how much is said
    r=recipe(genesis(four,{'charter':C1,'main':('all',('count','approve',('s0','s2'),2,()),('count','approve',('s2','s4'),2,()))}))
    got={lim:cell(rep_of(r,limit=lim)[1],'main','a')[0] for lim in (1,6,10,model.LIMIT)}
    ok('A326 the search within its limit: [2, 4] with 1 set, [3, 4] with 6, exact with 10 or more',got=={1:(2,4),6:(3,4),10:(4,4),model.LIMIT:(4,4)})
    checked('A326',r,limit=1); checked('A326 at 6',r,limit=6)
    # A343 the floor is the text's: all by its largest term, certified by its t; with no room to search, the range starts there
    r=recipe(genesis(four,{'charter':C1,'main':('all',('count','approve',ALL,3,()),('by','s0','approve'))}))
    r2=recipe(genesis(four,{'charter':C1,'main':cert(3,C1)}))
    ok('A343 with a limit of 1 set: floors 3 and 3, so exact',cell(rep_of(r,limit=1)[1],'main','a')[0]==(3,3) and cell(rep_of(r2,limit=1)[1],'main','a')[0]==(3,3))
    checked('A343',r,limit=1); checked('A343 certified',r2,limit=1)
    # A344 a voice that can only waive is a candidate: the obligation needs it
    T3=ob('main','',None,('test',),t=3)
    r=recipe(genesis({'s0':[a for a in EVERY if a!='waive'],'w':['waive']},{'charter':C1,'main':('met',)},[T3]))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A344 fewest 2: s0 proposes, w waives, and both are needed',d[0]==(2,2) and d[2]==tuple(sorted((I(b,'s0'),I(b,'w')))) and d[8][0][1]==(I(b,'w'),))
    checked('A344',r)
    # A345 a voice that can only give a pass is a candidate too
    r=recipe(genesis({'s0':[a for a in EVERY if a!='waive'],'e':['evidence/test']},{'charter':C1,'main':('met',)},[ob('main','',None,('test',),t=2)]))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A345 fewest 2: s0 proposes and passes, e passes, both needed',d[0]==(2,2) and d[2]==tuple(sorted((I(b,'s0'),I(b,'e')))))
    checked('A345',r)
    # A346 an obligation's region cuts cells: names from m need three passes nobody can give
    r=recipe(genesis({'s0':[a for a in EVERY if a!='waive'],'s1':[a for a in EVERY if a!='waive']},{'charter':C1,'main':('met',)},[ob('main','m',None,('test',),t=3)]))
    b,rep=rep_of(r)
    ok('A346 below m, one; from m, never',cell(rep,'main','a')[0]==(1,1) and cell(rep,'main','x')[0] is None)
    checked('A346',r)
    # A347 an admitted seat counts through those who admitted it: only n/ seats confirm roots, and s0 admits one
    N1=('count','approve',('n','o'),1,())
    r=recipe(genesis({'s0':EVERY},{'charter':('all',('changes','root/','root0',N1),('changes','','root/',C1),('changes','root0',None,C1)),'main':C1}))
    b,rep=rep_of(r); gr=rep[3]
    ok('A347 s0 alone grows, the seat it admits confirming itself through s0',gr[0]==(1,1) and gr[1]==(I(b,'s0'),) and cell(rep,'charter','root/s0')[0] is None)
    checked('A347',r)
    # A336 the upper end is the text's: voices removed in rising order of id, so the range is the same at every checker
    r=recipe(genesis({'a':EVERY,'b':EVERY,'c':EVERY},{'charter':C1,'main':('any',('all',('by','a','approve'),('by','b','approve')),('by','c','approve'))}))
    b,rep=rep_of(r,limit=1); ids={n:I(b,n) for n in 'abc'}; left={'a','b','c'}
    works=lambda T: 'c' in T or {'a','b'}<=T
    for v in sorted(left,key=ids.get):
        if works(left-{v}): left=left-{v}
    ok('A336 with no room to search, [1, the size the removal in rising order of id leaves]',cell(rep,'main','x')[0]==(1,len(left)))
    checked('A336',r,limit=1)
    # A327 never: a rule that needs a seat that isn't there
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('by','gone','approve')}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A327 by a vacant name: never, its term null',d[0] is None and d[1]==((2,None),) and d[2]==())
    checked('A327',r)
    # A338 a certified term needs its own rule: judges enough, and three approvals of two seats
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':cert(1,('count','approve',ALL,3,()))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A338 certified over a rule that cannot hold: never, its judges still named',d[0] is None and d[1]==((5,1),(0,None)))
    checked('A338',r)
    # A339 an obligation of at-least 2 that nobody can waive: two passes
    T2=ob('main','',None,('test',),t=2)
    r=recipe(genesis({'s0':[a for a in EVERY if a!='waive'],'s1':[a for a in EVERY if a!='waive'],'s2':[a for a in EVERY if a!='waive']},{'charter':C1,'main':('met',)},[T2]))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A339 two passes, no waiver: fewest 2, its term 2, nobody to waive',d[0]==(2,2) and d[1]==((4,2),) and d[8][0][1]==())
    checked('A339',r)
    # A340 a none with the author apart: the author's own approval closes nothing, everyone else's would
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('all',C1,('none','approve',ALL,('author',)))}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A340 the author approves its own: fewest 1, each alone',d[0]==(1,1) and len(d[3])==2 and d[5]==tuple(sorted((I(b,'s0'),I(b,'s1')))))
    checked('A340',r)
    # A341 the maker matters: judges counted only through s0, and s3 orders too, though it can't judge
    def f341(b): b.charter(b.ch().live['s0'],[('seat/n0',None,('seat','kn0',EVERY))],{'s0'})
    r=recipe(genesis({'s0':EVERY,'s3':[a for a in EVERY if a!='verdict']},{'charter':C1,'main':cert(1,('met',),('n','o'))}),f341)
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A341 with s3 the maker, n0 judges alone through s0: fewest 1; s3 needed, s0 not acting',d[0]==(1,1) and d[3]==(I(b,'n0'),) and I(b,'s3') in d[2])
    checked('A341',r)
    # A342 a veto from the only proposer, set apart as its author, stops nothing; its partner's does; and nothing that never opens has a veto
    r=recipe(genesis({'s0':EVERY,'s1':[a for a in EVERY if a!='propose']},{'charter':C1,'main':('all',('none','veto',ALL,('author',)),C1)}))
    b,rep=rep_of(r); d=cell(rep,'main','a')
    ok('A342 vetoes: s1, not s0, whose own proposals are the only ones',d[5]==(I(b,'s1'),))
    r2=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('all',('by','gone','approve'),('none','veto',ALL,()))}))
    b2,rep2=rep_of(r2)
    ok('A342 a decision nobody can carry out has no vetoes',cell(rep2,'main','a')[5]==())
    checked('A342',r)
    # A328 sealed: only ended/ can change
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C1},more={'sealed':('v',1)}))
    b,rep=rep_of(r); ch=dict((X,c) for X,_,c in rep[0])['charter']
    ok('A328 sealed: every charter cell null but ended/',all((d is None)!=lo.startswith('ended/') for lo,hi,d in ch) and rep[3][0] is None)
    checked('A328',r)
    # A329 changes cut cells: the rules are entrenched, and seats are admitted by one
    r=recipe(genesis(four,{'charter':('all',('changes','rule/','rule0',('count','approve',ALL,4,())),('changes','','rule/',C1),('changes','rule0',None,C1)),'main':C1}))
    b,rep=rep_of(r)
    ok('A329 entrenchment: rule/ cells need all four, notes one',cell(rep,'charter','rule/main')[0]==(4,4) and cell(rep,'charter','note')[0]==(1,1) and cell(rep,'charter','seat/x')[0]==(1,1))
    ok("A329: four seats acting together can amend every clause",'4 seats acting together can amend every clause.' in [x for x,_ in model.sentences(rep)])
    checked('A329',r)
    # A330 vouches count: with s0 the only root, s1 and s2 count once vouched by... nobody: then a vouch from s0 doesn't help; two roots do
    def f330(b): b.put(b.ch().live['s1'],'vouch',dict(seat=b.ch().live['s2']))
    r0=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':C2},roots=['s0','s1']))
    r1=recipe(r0['g'],f330)
    _,a=rep_of(r0); _,c=rep_of(r1)
    ok('A330 the graph at the reach: a vouch is another path, and a root lends it',cell(a,'main','a')[0]==(2,2) and cell(c,'main','a')[0]==(2,2))
    r2=recipe(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':('count','approve',('s2','s3'),1,())},roots=['s0']))
    _,a=rep_of(r2); ok('A330 a voice nobody sponsored and no root counts for nothing: never',cell(a,'main','a')[0] is None)
    r3=recipe(r2['g'],lambda b: b.put(b.ch().live['s0'],'vouch',dict(seat=b.ch().live['s2'])))
    _,c=rep_of(r3); ok('A330 a root vouches for it: one',cell(c,'main','a')[0]==(1,1))
    checked('A330 unvouched',r2); checked('A330 vouched',r3)
    # A331 a point of failure that the rule doesn't name: the only orderer
    r=recipe(genesis({'s0':EVERY,'s1':[a for a in EVERY if a!='order'],'s2':[a for a in EVERY if a!='order']},{'charter':C1,'main':C1}))
    b,rep=rep_of(r)
    ok('A331 the only orderer is needed everywhere, though one of any three decides',all(d[2]==(I(b,'s0'),) and d[0]==(1,1) for _,_,cs in rep[0] for _,_,d in cs if d is not None)
       and "If this voice's key is lost, nothing can change." in [x for x,_ in model.sentences(rep)])
    checked('A331',r)
    # A332 growth without control: one seat admits and confirms, but the charter's rule names two seats
    O=('all',('by','owner','approve'),('by','s1','approve'))
    r=recipe(genesis({'owner':EVERY,'s1':EVERY},{'charter':('all',('changes','root/','root0',C1),('changes','seat/','seat0',C1),('changes','','root/',O),('changes','root0','seat/',O),('changes','seat0',None,O)),'main':C1}))
    b,rep=rep_of(r); gr=rep[3]
    ok('A332 unlimited voices, and still not the charter alone: the rule names two seats',gr[0]==(1,1) and len(gr[1])==2 and gr[2]==(2,2) and gr[3]==() and cell(rep,'charter','rule/charter')[2]==tuple(sorted((I(b,'owner'),I(b,'s1')))))
    sen=[x for x,_ in model.sentences(rep)]
    ok('A332: the first sentence without its end','Any one seat can admit unlimited voices.' in sen)
    checked('A332',r)
    # A337 growth needs the admission too: only the owner admits, anyone confirms
    O=('by','owner','approve')
    r=recipe(genesis({'owner':EVERY,'s1':EVERY},{'charter':('all',('changes','seat/','seat0',O),('changes','root/','root0',C1),('changes','','root/',O),('changes','root0','seat/',O),('changes','seat0',None,O)),'main':C1}))
    b,rep=rep_of(r); gr=rep[3]
    ok('A337 only the owner admits: it alone grows, though anyone confirms',gr[0]==(1,1) and gr[1]==(I(b,'owner'),) and cell(rep,'charter','root/s1')[3]==tuple(sorted((I(b,'owner'),I(b,'s1')))))
    checked('A337',r)
    # A333 a rotation: s1 rotated keeps its voice, sponsors and votes, and the report names the voice by its first seat
    def f333(b): b.charter(b.ch().live['s0'],[('seat/s1',b.ch().state['seat/s1'],('seat','k1b',EVERY))])
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C2}),f333)
    b,rep=rep_of(r)
    ok('A333 a rotated seat is one voice, named by the seat that began it',I(b,'s1')==model.ids_of(b.m)(S('s1')) and cell(rep,'main','a')[0]==(2,2))
    checked('A333',r)
    # A348 a sponsor is one whose ruling counted: s1, the root, is forbidden to approve admissions, so a seat s0 admits counts for nothing
    N1=('count','approve',('n','o'),1,())
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('changes','seat/','seat0',('all',('by','s0','approve'),('none','approve',('s1','s2'),()))),('changes','root/','root0',N1),('changes','','root/',('by','s0','approve')),('changes','root0','seat/',('by','s0','approve')),('changes','seat0',None,('by','s0','approve'))),'main':C1},roots=['s1']))
    b,rep=rep_of(r)
    ok('A348 nobody can grow: s1 sponsors nothing it was forbidden to approve',rep[3][0] is None)
    checked('A348',r)
    # A349 unlimited roots a none forbids to approve are no help: rule/ names need an n/ approval, and n/ may not approve
    r=recipe(genesis({'s0':EVERY},{'charter':('all',('changes','rule/','rule0',('all',('count','approve',('n','o'),1,()),('none','approve',('n','o'),()))),('changes','','rule/',C1),('changes','rule0',None,C1)),'main':C1}))
    b,rep=rep_of(r); gr=rep[3]
    ok('A349 s0 grows alone and still can never take the charter',gr[0]==(1,1) and gr[2] is None)
    checked('A349',r)
    # A350 unanimity can't be outgrown: rule/ names need every voice that may approve
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('changes','rule/','rule0',('share','approve',ALL,1,1,())),('changes','','rule/',C1),('changes','rule0',None,C1)),'main':C1}))
    b,rep=rep_of(r); gr=rep[3]
    ok('A350 one seat grows; taking the charter takes both',gr[0]==(1,1) and gr[2]==(2,2))
    checked('A350',r)
    # A351 after growth a root it admitted waives: an obligation on rule/ names only s1 and s2 may waive, and s0 none
    Tr=ob('charter','rule/','rule0',('test',),t=3)
    nw=[a for a in EVERY if a not in('waive','evidence/test')]
    r=recipe(genesis({'s0':nw,'s1':EVERY,'s2':EVERY},{'charter':('all',('met',),C1),'main':C1},[Tr]))
    b,rep=rep_of(r); gr=rep[3]
    ok('A351 s0 needs a waiver for rule/charter, but takes the charter alone by growth',I(b,'s0') not in cell(rep,'charter','rule/charter')[3] and I(b,'s0') in gr[3])
    checked('A351',r)
    # A353 after growth one of the coalition may still propose: a none spares only its author, so the roots it admitted may not approve, but it may
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('none','approve',ALL,('author',)),C1),'main':C1}))
    b,rep=rep_of(r); gr=rep[3]
    ok('A353 each seat alone takes the charter by growth, approving its own proposal',gr[2]==(1,1) and len(gr[3])==2)
    checked('A353',r)
    # A334 question 7: a proof of the report, accepted, and its answer checked
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C2}),lambda b: b.put(b.ch().live['s0'],'vouch',dict(seat=b.ch().live['s1'])))
    b=build(r,model.Model); m=b.m; anchors=[max(b.all())]
    pr=model.prove(m,anchors,('strength',)); ck=lambda P: model.Checker(m.lid).check(P)
    ok('A334 question 7 accepted, with the report computed again',ck(pr)==('accepted',pr[5]) and pr[5][2]==model.report(m,model.reach(m,anchors)))
    bad_=dict(pr); res=list(pr[5][2]); res[1]=(); bad_[5]=pr[5][:2]+(tuple(res),)+pr[5][3:]
    ok('A334 a report that leaves out a silent voice differs',ck(bad_)==('refused','differs'))
    q7=dict(pr); q7[4]=('strength','x')
    ok('A334 question 7 with anything after it is malformed',ck(q7)==('refused','malformed'))
    ok('A334 at genesis alone, too',ck(model.prove(m,[min(b.all())],('strength',)))[0]=='accepted')
    # A335 needs a version? never held: a kernel lacking every version still answers question 7
    pr2=model.prove(m,anchors,('strength',))
    ok('A335 question 7 needs no kernel version',model.Checker(m.lid,impl={9}).check(pr2)==('accepted',pr2[5]))
    # A352 the envelope is every answer's: a charter change in force only through a waiver shows in question 7's line's marks
    Tc=ob('charter','',None,('test',),t=3)
    r=recipe(genesis({'s0':EVERY,'s1':EVERY},{'charter':('all',('met',),C1),'main':C1},[Tc]),
             lambda b: b.charter(b.ch().live['s0'],[('note',None,('v',1))]))
    b2=build(r,model.Model); m2=b2.m; an2=[max(b2.all())]
    pr3=model.prove(m2,an2,('strength',)); pin=model.prove(m2,an2,('in',min(b2.all())))
    ok('A352 question 7 names the line and its marks as every answer does, and they are there',pr3[5][:2]+pr3[5][3:]==pin[5][:2]+pin[5][3:] and pr3[5][4]!=() and model.Checker(m2.lid).check(pr3)[0]=='accepted')
    return out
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
        rc=dict(g=g,f=f)
        try: build(rc,V.Model)
        except Exception: continue
        if len(build(rc,V.Model).ch().live)<=4: return rc
    return None
def check(worlds,seed,stats=None,growth=True):
    fails={}; stats=stats if stats is not None else {}
    St=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n)
    for w in range(worlds):
        t0=time.time(); r=random.Random(seed*100003+w); rc=rworld(r)
        if rc is None: St('no world'); continue
        St('worlds')
        def bad(k,w=w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
        lim=r.choice([model.LIMIT,model.LIMIT,2,1])
        if lim<model.LIMIT: St('worlds with a small limit')
        out=check_report(rc,lim,St,bad,growth=growth,rng=r)
        b_=build(rc,V.Model); m=b_.m; ch=b_.ch(); st=ch.state; R=b_.R()
        if any(nm.startswith('n') for nm in ch.live): St('worlds with an admitted seat')
        if any(m.vo(u)!=u for u in ch.live.values()): St('worlds with a rotated seat')
        if any(m.E[j].kind=='vouch' for j in model.bits(R)): St('worlds with a vouch')
        if any(k.startswith('oblige/') for k in st): St('worlds with an obligation in the charter')
        if any(V.has_cert(st[k][1]) for k in st if k.startswith('rule/')): St('worlds with a certified rule')
        if out[3][0]==(1,1): St('worlds where one seat can grow')
        if out[3][2]==(1,1): St('worlds where one seat can grow and take the charter')
        if out[1]: St('worlds with a voice that never signed')
        if os.environ.get('SLOW') and time.time()-t0>float(os.environ['SLOW']): print('world %d took %.1fs, %d live'%(w,time.time()-t0,len(ch.live)),flush=True)
    return fails
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': sys.exit('set PYTHONHASHSEED=0: worlds depend on hash order')
    n=int(sys.argv[1]) if len(sys.argv)>1 else 40; seed=int(sys.argv[2]) if len(sys.argv)>2 else 1
    sc=scenarios(); print('scenarios: %d of %d hold'%(sum(v for _,v in sc),len(sc)),[k for k,v in sc if not v])
    st={}; f=check(n,seed,st); f['worlds']=f.get('worlds',[])[:8]; print(f)
    for k in sorted(st): print('  %-60s %s'%(k,st[k]))
