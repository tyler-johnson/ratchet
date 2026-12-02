"""Worlds as JSON, and what the verdicts model says of them. Usage: dump.py <worlds> <seed> <worlds file> [answers file]
The worlds are every model the hand-built scenarios of sim.py make, and the judging sim's scenarios run on this model,
then <worlds> random worlds grown by sim.World with lies, attacks and things that aren't events, then <worlds> race
worlds for what a pin sees, then <worlds> worlds for marks at a pin and in a block's marks (sim.marked), then <worlds> of
the judging sim's worlds for rulings on the charter (charter_world), on this model, race, mark and charter worlds alike
sometimes also offered to a kernel that lacks a version. Each world gives genesis's list of
kernel versions and the versions its kernel implements. As in research/judging/dump.py, definitions are given once by
the model's id, and blocks, bases and slices carry the entries their roots are of; a verdict naming a rule carries the
entry its digest is of, so another implementation can make real digests. A bare value the record can't say is
"unknown"; where a proposal landed by one of several first reports, the answer is given for each choice (judging's dump)."""
import itertools, json, os, random, sys
if os.environ.get('PYTHONHASHSEED')!='0' and __name__=='__main__': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order
RULES=3   # the kernel version whose rules the model judges every version under: a world says so ("judging"), P275, P281
import model, sim
from model import B, D, G, Ev, bits, inr
J=model.J
KEYS={'commons','lo','hi','kinds','scope','t','apart','reads','floor','standing','q'}
DEFS={}; ROOTS={}
_oid,_root=J.oid,B.root_of
def oid(d):
    i=_oid(d); DEFS.setdefault(i,d); return i
def root_of(m):
    r=_root(m); ROOTS.setdefault(r,sorted(m.items(),key=repr)); return r
for mod in (J,model,sim,sim.JS0,sim.JS): mod.oid=oid
for mod in (B,J,model,sim,sim.JS0,sim.JS,sim.JS0.BS,sim.JS.BS): mod.root_of=root_of
# ---- every model made, with every event offered to it, admitted or not; not the worlds research/judging/oracle.py
# rebuilds with rulings inert to check a scenario, which aren't ledgers a kernel holds
MODELS=[]
_init,_admit=model.Model.__init__,model.Model.admit
def init(s,genesis,evs,impl=None,kernels=(1,2,3)):
    s.offered=[]
    if not hasattr(s,'m0'): MODELS.append(s)                                     # a world oracle.py rebuilds is no ledger
    _init(s,genesis,evs,impl,kernels)
def admit(s,e):
    s.offered.append(e); return _admit(s,e)
model.Model.__init__,model.Model.admit=init,admit
def is_def(v):
    try: return isinstance(v,tuple) and set(dict(v))==KEYS
    except (TypeError,ValueError): return False
def plain(v):
    """A model value as JSON: a definition by its id, a dict as its items, tuples as lists."""
    if is_def(v): return {'ob':oid(v)}
    if isinstance(v,dict): return [[plain(k),plain(x)] for k,x in sorted(v.items(),key=repr)]
    if isinstance(v,(tuple,list,set,frozenset)): return [plain(x) for x in v]
    return v
def items(m): return plain(sorted(m.items(),key=repr))
def rules(m):
    """Every rule entry of every charter, by the model's digest of it."""
    out={}
    for c in [m.root]+list(m.blocks.values()):
        for n,v in c.state.items():
            if n.startswith('rule/'): out[model.digest('rule',v)]=v
    return out
def extra(m,e,R):
    """What another implementation needs to make real roots and digests for an event."""
    b=e.body; out={}
    if e.kind=='block':
        if b['commons']=='charter': before=m.gen if b['prev']==G else (m.blocks[b['prev']].state if b['prev'] in m.blocks else None)
        else: before=m.manifest(b['prev']) if b['prev']==G or b['prev'] in m.body else None
        new=None if before is None else model.apply(before,b['change'])
        out['root']=None if new is None else dict(ok=_root(new)==b['root'],new=items(new))
        if b['commons']!='charter': out['bid']=B.block_id(b)
    if e.kind=='proposal' and b['commons']!='charter': out['base']=plain(ROOTS[b['base']]) if b.get('base') in ROOTS else None
    if e.kind=='evidence':
        V=version_of(m,b); sl=[]
        for of,lo,hi,view,root in b['slices']:
            M=None if V is None else m.get(V,of)
            if M is None or view not in('full','names') or not J.rng_ok(lo,hi): sl.append(None); continue
            sl.append(dict(ok=m.rr(M,lo,hi,view)==root,entries=items({n:v for n,v in M.items() if inr(n,lo,hi)})))
        out['slices']=sl
    if e.kind=='verdict': out['rule']=plain(R[b['rule']]) if isinstance(b.get('rule'),str) and b['rule'] in R else None
    return out
def version_of(m,b):
    """The version an evidence body names, as the model would make it, whether or not it is valid."""
    p=b['p']
    if p is not None and (not isinstance(p,int) or p>=len(m.E) or m.E[p] is None or m.E[p].kind!='proposal'): return None
    X=m.E[p].body['commons'] if p is not None else b.get('commons')
    try: M=m.mani(b['base'],X)
    except (KeyError,TypeError): M=None
    if M is None: return None
    prop=model.apply(M,m.E[p].body['change']) if p is not None else M
    cur={X:M}
    for Y,j in b['heads']:
        try: x=m.mani(j,Y)
        except (KeyError,TypeError): x=None
        if x is not None and Y not in cur: cur[Y]=x
    return X,prop,cur
def export(m):
    R=rules(m)
    return dict(judging=RULES,genesis=plain(sorted(m.gen.items(),key=repr)),kernels=list(m.kernels),impl=None if m.impl is None else sorted(m.impl),
                events=[dict(kind=e.kind,under=plain(e.under),seq=e.seq,prev=e.prev,seen=sorted(e.seen),body={k:plain(v) for k,v in e.body.items()},**extra(m,e,R)) for e in m.offered])
# ---- what the model says
def judged(J_):
    return dict(states={i:[v[0],v[1],sorted(v[2])] for i,v in J_['states'].items()},open=J_['open'],bare=J_['bare'],mark=sorted(J_['mark']))
def maker(m,j): return m.vo(m.seat_of(j))
def unknown(o):
    if o is model.UNK: return 'unknown'                                           # bare, what the record can't say
    raise TypeError(repr(o))
def choices(m,p,R,run):
    """Where a proposal landed, with rulings or bare, by one of several first reports naming it: the answer for every
    choice, as research/judging/dump.py gives it. None if no choice was made."""
    if sum(j in m.valid and m.E[j].body['proposal']==p for j in bits(R))<2: return None
    real=m.lowest; seen=[]; keep=(m.memo,m.bmemo,m.hmemo)
    def rec(js):
        k=tuple(sorted(js))
        if len(k)>1 and k not in seen: seen.append(k)
        return real(js)
    m.memo,m.bmemo,m.hmemo={},{},{}; m.lowest=rec
    try: run()
    finally: m.lowest=real
    out={}
    for pick in itertools.product(*seen):
        mp=dict(zip(seen,pick)); m.memo,m.bmemo,m.hmemo={},{},{}; m.lowest=lambda js,mp=mp: mp.get(tuple(sorted(js)),real(js))
        try: out[','.join(map(str,pick))]=run()
        finally: m.lowest=real
    m.memo,m.bmemo,m.hmemo=keep
    return dict(sets=[list(x) for x in seen],by=out) if seen else None
def here(m,p,R,c,below=None,o=None,stripped=False):
    out=judged(m.judge(p,R,c,below,o,stripped))
    if below is None:
        k=choices(m,p,R,lambda: judged(m.judge(p,R,c,below,o,stripped)))
        if k: out['landed']=k
    return out
def certs(m,p,R,c,below,o):
    """The verdicts each certified term counts, in pairs: the i-th, in order, holds the verdicts the i-th certified term
    of the rules on the span with rulings counts with rulings, and those the i-th certified term of the rules on the bare
    span counts bare (P153, P251), [] where those rules have fewer terms. Bare, "unknown" where the bare line is, for each term of the
    rule with rulings, or where some verdict of the term has unknown currency bare, whatever its voice (P146)."""
    tw=m.twin(c)                                                             # the terms of every rule on the span, in order (P251)
    rt=[t for r_ in m.rules(p,c) or () for t in sim.terms(r_[1])]
    ruled=lambda i: sorted(m.judges(rt[i],p,R,c,below,o)[2]) if i<len(rt) else []
    if tw is model.UNKLINE: return [[ruled(i),'unknown'] for i in range(len(rt))]
    bt=[t for r_ in m.bare_call(m.rules,p,tw) or () for t in sim.terms(r_[1])]
    def bare(i):
        if i>=len(bt): return []
        x=m.bare_certified(bt[i],p,R,c,below,o); return 'unknown' if x is model.UNK else sorted(x)
    return [[ruled(i),bare(i)] for i in range(max(len(rt),len(bt)))]
def actors(m,R,c):
    """Who might act: the live seats, and the shares in the set."""
    return [x for x in c.live.values()]+[j for j in bits(R) if m.E[j].kind=='share' and j in m.grants]
def query(m,R,c):
    props=[p for p in bits(R) if m.E[p].kind=='proposal']
    q=dict(charter=[y.at for y in m.path(c)],chains={X:m.chain(R,X,c)[0] for X in c.pins},halted={X:m.chain(R,X,c)[1] for X in c.pins},
        status={X:{b:m.status(R,X,b,c) for b in m.chain(R,X,c)[0][1:]} for X in c.pins},bare={X:{b:m.bstatus(R,X,b,c) for b in m.chain(R,X,c)[0][1:]} for X in c.pins},levels={str(i):m.level(i,R,c) for i in bits(R)},
        judged={str(p):here(m,p,R,c) for p in props},decided={str(p):here(m,p,R,c,stripped=True) for p in props},
        certified={str(p):certs(m,p,R,c,None,None) for p in props},pins={},marks={},permits={})
    q['others']={}                                                # blocks reported here that aren't on the chain
    for X in c.pins:
        on=set(m.chain(R,X,c)[0])
        off={m.valid[j][0] for j in bits(R) if j in m.valid and m.E[j].body['commons']==X}-on
        if off: q['others'][X]={b:m.status(R,X,b,c) for b in sorted(off)}
        for h,b in enumerate(m.chain(R,X,c)[0][1:],1):
            js=m.pin_judgments(m.reports(b,h,R,X,c),X,h,c)
            if js: q['pins'].setdefault(X,{})[b]=[[j,'held' if J_=='held' else judged(J_)] for j,J_ in js]
            mk=m.block_marks(R,X,b,c)
            if mk: q['marks'].setdefault(X,{})[b]=sorted(mk)
    ac=actors(m,R,c)
    for p in props:
        if m.E[p].body['commons']!='charter' and m.E[p].body['commons'] in c.pins:
            q['permits'][str(p)]=[[plain(u),m.permits(p,R,u),m.bare_permits(p,R,u)] for u in ac]   # and bare
    return q
class Opens(model.Model):
    """A kernel with every version, for which one charter block's decision opens, whatever it is."""
    def __init__(s,genesis,evs,at,kernels):
        s.opens_at=at; s.opening=False; super().__init__(genesis,evs,None,kernels)   # not at: that is evidence's version
    def charter_block(s,n):
        s.opening=n==s.opens_at
        try: return super().charter_block(n)
        finally: s.opening=False
    def open(s,p,R,ch=None,below=None): return True if s.opening else super().open(p,R,ch,below)
def held(m,twin):
    """What a kernel lacking a version holds: a charter block naming a proposal, under a version it lacks there, that
    names only events, and that nothing but its decision refuses."""
    out=[]
    for i,e in enumerate(m.offered):
        if m.E[i] is not None or e.kind!='block' or e.body.get('commons')!='charter' or e.body.get('proposal') is None: continue
        refs=[x for x in twin.refs(e) if isinstance(x,int)]
        if any(not(0<=x<i) or m.E[x] is None for x in refs): continue
        R=0
        for x in refs: R|=m.reach[x]
        c=m.line(R)
        if c is None or m.kv(c) in m.impl: continue
        if twin.E[i] is not None or Opens(m.gen,m.offered[:i+1],i,m.kernels).E[i] is not None: out.append(i)
    return out
def answers(m,r,twin=None):
    out=dict(fit=m.fit,refused=[i for i,e in enumerate(m.E) if e is None],held=[],leaves=sorted([c.at for c in m.leaves()],key=str) if m.fit else [],
             truth={},reports={},queries=[],landings=[],charters=[])
    if not m.fit: return out
    if twin is not None: out['held']=held(m,twin)
    for j,e in enumerate(m.E):
        if e is not None and e.kind=='verdict': out['truth'][str(j)]=m.true(j)
    for j in sorted(m.valid): out['reports'][str(j)]=[m.valid[j][1],j in m.unknown]
    live=[i for i,e in enumerate(m.E) if e is not None]
    qs=[('line',c) for c in m.leaves()[:3]]+[('heads',sorted(r.sample(live,min(2,len(live))))) for _ in range(2) if live]
    for kind,x in qs:
        if kind=='line': c=x; R=m.on(c); q=dict(line=c.at)
        else:
            R=0
            for i in x: R|=m.reach[i]
            c=m.line(R); q=dict(heads=x)
            if c is None: q['answer']=None; out['queries'].append(q); continue
        q['answer']=query(m,R,c); out['queries'].append(q)
    for j in sorted(m.valid):                                     # every landing, judged where its report was made, its maker apart;
        p=m.E[j].body['proposal']                                 # one naming another commons' proposal is judged nowhere
        if p is not None and m.E[p] is not None and m.E[p].kind=='proposal' and not m.cross(j):
            R=m.reach[j]&~(1<<j); c=m.line(R); h=m.E[j].body['height']; o=maker(m,j)
            out['landings'].append(dict(report=j,proposal=p,height=h,judged=judged(m.judge(p,R,c,h,o)),decided=judged(m.judge(p,R,c,h,None,True)),certified=certs(m,p,R,c,h,o)))
    for n,c in sorted(m.blocks.items()):
        p=m.E[n].body['proposal']
        if p is not None:
            R=c.reach&~(1<<n); o=maker(m,n)
            out['charters'].append(dict(block=n,proposal=p,judged=judged(m.judge(p,R,c.up,None,o)),certified=certs(m,p,R,c.up,None,o)))
    return out
# ---- random worlds
def lie(W,c):
    """A judging event that isn't one, or something a careful member wouldn't write."""
    r,m=W.r,W.m; A=m.on(c); gs,_=W.live(c); ids=list(bits(A))
    if not ids or not gs: return
    u=r.choice(gs); get=lambda kind: r.choice([j for j in ids if m.E[j].kind==kind] or [None])
    k=r.randrange(10); ev,p,e,v=get('evidence'),get('proposal'),get('ruling'),get('verdict')
    if k==0 and ev is not None:                                   # a slice whose root is wrong
        b=dict(m.E[ev].body)
        if b['slices']: b['slices']=((b['slices'][0][:4]+('nope',)),)+b['slices'][1:]
        else: b['slices']=((None,'a','b','full','nope'),)
        W.put(u,'evidence',b,K=A)
    elif k==1 and ev is not None: W.put(u,'ruling',dict(target=ev,say=r.choice(['waive','approve']),ob=m.E[ev].body['ob']),K=A)
    elif k==2 and e is not None and m.E[e].body['say'] in ('set-aside','waive'): W.put(u,'ruling',dict(target=e,say='set-aside'),K=A)
    elif k==3 and p is not None:
        d=sim.JS.rand_ob(r,r.choice(['charter','main'])); W.put(u,'obligation',{'target':r.choice([p,None]),'def':d},K=A)
    elif k==4:
        sh=[g for g in m.grants if not isinstance(g,tuple)]
        if sh: W.put(u,'vouch',dict(seat=r.choice(sh)),K=A)
    elif k==5 and p is not None: W.put(u,'ruling',dict(target=p,say='waive',ob=oid(sim.JS.rand_ob(r))),K=A)
    elif k==6 and v is not None:                                  # a verdict whose fields don't read, or that names no proposal
        b=dict(m.E[v].body); x=r.randrange(6)
        if x==0: b['result']='maybe'
        elif x==1: b['kernel']=-1
        elif x==2: b['rule']=5
        elif x==3: b['marks']=()
        elif x==4: b['p']=r.choice([j for j in ids if m.E[j].kind!='proposal'])
        else: b['at']=r.choice(ids)                                # an event: for the charter a reference, elsewhere no block
        W.put(u,'verdict',b,K=A)
    elif k==7 and p is not None:                                  # a verdict on an old block, or naming another commons' block
        X=m.E[p].body['commons']; ch=m.line(A)
        bs=[b for Y in ch.pins for b in m.chain(A,Y,ch)[0]]
        b=dict(sim.verdict_body(m,p,A),at=r.choice(bs) if X!='charter' else r.choice([x.at for x in m.path(ch)]))
        W.put(u,'verdict',b,K=A)
    elif k==8 and p is not None: W.put(u,'verdict',dict(sim.verdict_body(m,p,A),kernel=r.choice([0,1,2,3,4])),K=A)
    elif k==9 and p is not None: W.put(u,'verdict',dict(sim.verdict_body(m,p,A),rule=r.choice([None]+list(rules(m)))),K=A)
def world(seed):
    r=random.Random(seed); W=sim.World(r,model.Model); m=W.m; dirty=r.random()<.6
    for _ in range(r.randint(10,40)): W.step(dirty)
    if m.fit:
        c=W.main(); stats={}
        for _ in range(r.randint(0,3)): sim.attack(W,c,stats,lambda k,w: None,0)
        if r.random()<.6:
            for _ in range(6): lie(W,W.main())
        c=W.main(); R=m.on(c); gone=sim.BS.ended(m,c,R)         # ended and revoked keys sign verdicts, true or not
        under=[g for g in m.grants if any(q in gone for q in m.grants[g]['path']) and 'verdict' in m.grants[g]['acts']]
        props=[p for p in bits(R) if m.E[p].kind=='proposal']
        if under and props:
            for _ in range(r.randint(0,5)):
                u=r.choice(under); K=W.need(u)
                for x in r.sample(list(bits(R)),min(4,bin(R).count('1'))):
                    if m.line(K|m.reach[x]) is not None: K|=m.reach[x]
                W.sign(u,r.choice(props),K,r.random()<.5)
    if r.random()<.4:                                             # things that aren't events
        for _ in range(4):
            if not m.offered: break
            e=r.choice(m.offered); x=r.choice(['gap','cross','start','cite'])
            f=Ev(e.kind,e.under,e.seq,e.prev,e.seen,e.body)
            if x=='gap': f.seq+=r.choice([1,-1,3])
            elif x=='cross': f.prev=r.randrange(len(m.offered)); f.seq=m.offered[f.prev].seq+1
            elif x=='start': f.prev=None
            else: f.seen=tuple(set(f.seen)|{r.randrange(len(m.offered)) for _ in range(3)})
            m.admit(f)
    return m
def lacking(m,r):
    """The same events offered to a kernel that implements only some of the versions."""
    used=sorted({model.kver(c,m.kernels[0]) for c in [m.root]+list(m.blocks.values())})
    if len(used)<2 and r.random()<.7: return None
    impl=set(r.sample(m.kernels,r.randint(1,len(m.kernels)-1))) if len(m.kernels)>1 else None
    if not impl: return None
    k=model.Model(m.gen,[],impl,m.kernels)
    for e in m.offered: k.admit(e)
    return k
if __name__=='__main__':
    n,seed=int(sys.argv[1]),int(sys.argv[2])
    sc=sim.scenarios(); js=sim.JS0.scenarios(model.Model); scen=len(MODELS)
    for i in range(n): world(seed*1000003+i)
    for i in range(n):
        r=random.Random(seed*7919+i); b=sim.race(model.Model,r)
        if b.m.fit: lacking(b.m,r)
    for i in range(n):
        r=random.Random(seed*104729+i); b=sim.marked(model.Model,r)
        if b.m.fit: lacking(b.m,r)
    for i in range(n):
        r=random.Random(seed*7481+i); b=sim.JS0.charter_world(model.Model,r)
        if b.m.fit: lacking(b.m,r)
    MODELS[scen:]=[m for m in MODELS[scen:] if m.offered]          # the fit checks of random worlds add nothing
    twins={}
    for i,m in enumerate(MODELS):                                 # a model with fewer versions is compared with one with all
        if m.impl is not None:
            t=model.Model.__new__(model.Model); t.offered=[]; _init(t,m.gen,[],None,m.kernels)
            for e in m.offered: _admit(t,e)
            twins[i]=t
    ms=list(MODELS)
    W=[dict(export(m),scenario=i<scen) for i,m in enumerate(ms)]
    A=[answers(m,random.Random(i),twins.get(i)) for i,m in enumerate(ms)]
    obs={i:dict(D(d)) for i,d in DEFS.items()}
    with open(sys.argv[3],'w',newline='\n') as f: f.write('{"obligations":'+json.dumps(obs,separators=(',',':'))+',\n"worlds":[\n'+',\n'.join(json.dumps(w,separators=(',',':')) for w in W)+'\n]}\n')
    if len(sys.argv)>4:
        with open(sys.argv[4],'w',newline='\n') as f: f.write('[\n'+',\n'.join(json.dumps(a,separators=(',',':'),default=unknown) for a in A)+'\n]\n')
    Jn=sum(len(q['answer']['judged']) for a in A for q in a['queries'] if q.get('answer'))+sum(len(a['landings'])+len(a['charters']) for a in A)
    pins=sum(len(v) for a in A for q in a['queries'] if q.get('answer') for X in q['answer']['pins'].values() for v in X.values())
    print(scen,'scenario worlds,',sum(v for _,v in sc),'of',len(sc),'scenarios and',sum(v for _,v in js),'of',len(js),'judging scenarios holding;',len(W),'worlds,',
          sum(len(w['events']) for w in W),'events,',sum(len(a['refused']) for a in A),'refused,',sum(len(a['held']) for a in A),'held,',
          sum(len(a['truth']) for a in A),'verdicts,',Jn,'judgments,',pins,'pin re-judgments,',sum(1 for w in W if w['impl'] is not None),'worlds lacking a version')
