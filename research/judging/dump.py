"""Worlds as JSON, and what the judging model says of them. Usage: dump.py <worlds> <seed> <worlds file> [answers file]
[--no-stale], which leaves the stale worlds out, as the committed vectors were made.
The worlds are the hand-built scenarios of sim.py, then <worlds> random ones grown by sim.World with lies and things that
aren't events, then <worlds> of sim.charter_world, which land charter changes through waivers and set-asides, so the bare
line differs and some bare values are unknown, then <worlds>/4 stale worlds, sim.py's, where orderers fall behind a charter
change (P250) and a throwaway share's report keeps a block below unmatched until it is revoked (P265, P266). Definitions
are given once, by the model's id, so another implementation can make real ids; and each block, proposal base and slice
carries the entries its root is of, so it can make real roots. A bare value the record can't say is "unknown"."""
import itertools, json, os, random, sys
if os.environ.get('PYTHONHASHSEED')!='0' and __name__=='__main__': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order
RULES=2   # the kernel version whose rules the model judges every version under: a world says so ("judging"), P275
import model, sim
from model import B, D, G, Ev, bits, inr
KEYS={'commons','lo','hi','kinds','scope','t','apart','reads','floor','standing','q'}
DEFS={}; ROOTS={}
_oid,_root=model.oid,B.root_of
def oid(d):
    i=_oid(d); DEFS.setdefault(i,d); return i
def root_of(m):
    r=_root(m); ROOTS.setdefault(r,sorted(m.items(),key=repr)); return r
model.oid=sim.oid=oid
for mod in (B,model,sim,sim.BS): mod.root_of=root_of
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
class Rec:
    """Keeps every event offered to a model, admitted or not."""
    def __init__(s,m): s.m=m; s.ev=[]; real=m.admit; m.admit=lambda e: (s.ev.append(e),real(e))[1]
BOOKS=[]
class Book(sim.Book):
    def __init__(s,g,M=model.Model):
        super().__init__(g,M); s.rec=Rec(s.m); BOOKS.append(s)
def lie(W,c):
    """A judging event that isn't one, or something a careful member wouldn't write."""
    r,m=W.r,W.m; A=m.on(c); gs,_=W.live(c); ids=list(bits(A))
    if not ids or not gs: return
    u=r.choice(gs); get=lambda kind: r.choice([j for j in ids if m.E[j].kind==kind] or [None])
    k=r.randrange(8); ev,p,e=get('evidence'),get('proposal'),get('ruling')
    if k==0 and ev is not None:                                   # a slice whose root is wrong
        b=dict(m.E[ev].body)
        if b['slices']: b['slices']=((b['slices'][0][:4]+('nope',)),)+b['slices'][1:]
        else: b['slices']=((None,'a','b','full','nope'),)
        W.put(u,'evidence',b,K=A)
    elif k==1 and ev is not None:                                 # a base that isn't a block, or heads naming its own commons
        b=dict(m.E[ev].body)
        if r.random()<.5: b['base']=r.choice(ids)
        else: b['heads']=((m.E[b['p']].body['commons'] if b['p'] is not None else b['commons'],b['base']),)
        W.put(u,'evidence',b,K=A)
    elif k==2 and ev is not None: W.put(u,'ruling',dict(target=ev,say=r.choice(['waive','approve']),ob=m.E[ev].body['ob']),K=A)
    elif k==3 and e is not None and m.E[e].body['say'] in ('set-aside','waive'): W.put(u,'ruling',dict(target=e,say='set-aside'),K=A)
    elif k==4 and p is not None:
        d=sim.rand_ob(r,r.choice(['charter','main'])); W.put(u,'obligation',{'target':r.choice([p,None]),'def':d},K=A)
    elif k==5:
        sh=[g for g in m.grants if not isinstance(g,tuple)]
        if sh: W.put(u,'vouch',dict(seat=r.choice(sh)),K=A)
    elif k==6 and p is not None and ev is not None: W.put(u,'evidence',dict(m.E[ev].body,p=p,ob=r.choice(list(m.obligations(p,A,c)) or [m.E[ev].body['ob']])),K=A)
    elif k==7 and p is not None: W.put(u,'ruling',dict(target=p,say='waive',ob=oid(sim.rand_ob(r))),K=A)
def world(seed):
    r=random.Random(seed); W=sim.World(r,model.Model); rec=Rec(W.m); dirty=r.random()<.6
    for _ in range(r.randint(10,40)): W.step(dirty)
    if W.m.fit and r.random()<.6:
        for _ in range(6): lie(W,W.main())
    if r.random()<.4:                                             # things that aren't events
        for _ in range(4):
            if not rec.ev: break
            e=r.choice(rec.ev); x=r.choice(['gap','cross','start','cite'])
            f=Ev(e.kind,e.under,e.seq,e.prev,e.seen,e.body)
            if x=='gap': f.seq+=r.choice([1,-1,3])
            elif x=='cross': f.prev=r.randrange(len(rec.ev)); f.seq=rec.ev[f.prev].seq+1
            elif x=='start': f.prev=None
            else: f.seen=tuple(set(f.seen)|{r.randrange(len(rec.ev)) for _ in range(3)})
            W.m.admit(f)
    return W.m,rec.ev,W.gen,r
class Logged(model.Model):
    """Keeps every event offered to it, admitted or not, as Rec does for a model made elsewhere."""
    def admit(s,e): s.__dict__.setdefault('offered',[]).append(e); return super().admit(e)
def charter(seed):
    """A world for rulings on the charter, sim.charter_world's."""
    r=random.Random(seed); b=sim.charter_world(Logged,r); return b.m,getattr(b.m,'offered',[]),b.m.gen,r
def stale(seed):
    """A stale world, as sim.py's check grows one: orderers behind a charter change (P250), blocks sim's World.stale."""
    r=random.Random(seed); W=sim.World(r,Logged); dirty=r.random()<.6
    for _ in range(r.randint(10,30)): W.step(dirty)
    for _ in range(r.randint(1,3)): W.stale()
    return W.m,getattr(W.m,'offered',[]),W.m.gen,r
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
def extra(m,e):
    """What another implementation needs to make real roots for an event."""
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
            if M is None or view not in('full','names') or not model.rng_ok(lo,hi): sl.append(None); continue
            sl.append(dict(ok=m.rr(M,lo,hi,view)==root,entries=items({n:v for n,v in M.items() if inr(n,lo,hi)})))
        out['slices']=sl
    return out
def export(m,ev,gen):
    return dict(judging=RULES,genesis=plain(sorted(gen.items(),key=repr)),events=[dict(kind=e.kind,under=plain(e.under),seq=e.seq,prev=e.prev,seen=sorted(e.seen),body={k:plain(v) for k,v in e.body.items()},**extra(m,e)) for e in ev])
def unknown(o):
    if o is model.UNK: return 'unknown'                                           # bare, what the record can't say
    raise TypeError(repr(o))
def judged(J):
    return dict(states={i:[v[0],v[1],sorted(v[2])] for i,v in J['states'].items()},open=J['open'],bare=J['bare'],mark=sorted(J['mark']))
def choices(m,p,R,run):
    """Where a proposal landed, with rulings or bare, by one of several first reports naming it: the text takes the lowest
    real id, which the model can't know (it takes the lowest index). So the answer is given for every choice: sets, each
    set of reports the computation chose among, in order, and by, the whole answer for each choice, keyed by the report
    chosen from each set, comma-separated. Another implementation takes from each set its lowest id. None if no choice
    was made."""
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
def judged_here(m,p,R,c):
    out=judged(m.judge(p,R,c)); k=choices(m,p,R,lambda: judged(m.judge(p,R,c)))
    if k: out['landed']=k
    return out
def answers(m,r):
    out=dict(fit=m.fit,refused=[i for i,e in enumerate(m.E) if e is None],leaves=sorted([c.at for c in m.leaves()],key=str) if m.fit else [],queries=[],landings=[],charters=[])
    if not m.fit: return out
    live=[i for i,e in enumerate(m.E) if e is not None]
    qs=[('line',c) for c in m.leaves()[:3]]+[('heads',sorted(r.sample(live,min(2,len(live))))) for _ in range(2) if live]
    for kind,x in qs:
        if kind=='line': c=x; R=m.on(c); q=dict(line=c.at)
        else:
            R=0
            for i in x: R|=m.reach[i]
            c=m.line(R); q=dict(heads=x)
            if c is None: q['answer']=None; out['queries'].append(q); continue
        q['answer']=dict(charter=[y.at for y in m.path(c)],chains={X:m.chain(R,X,c)[0] for X in c.pins},halted={X:m.chain(R,X,c)[1] for X in c.pins},
            status={X:{b:m.status(R,X,b,c) for b in m.chain(R,X,c)[0][1:]} for X in c.pins},bare={X:{b:m.bstatus(R,X,b,c) for b in m.chain(R,X,c)[0][1:]} for X in c.pins},levels={str(i):m.level(i,R,c) for i in bits(R)},
            judged={str(p):judged_here(m,p,R,c) for p in bits(R) if m.E[p].kind=='proposal'})
        out['queries'].append(q)
    for j in sorted(m.valid):                                     # every landing, judged where its report was made;
        p=m.E[j].body['proposal']                                 # one naming another commons' proposal is judged nowhere
        if p is not None and m.E[p] is not None and m.E[p].kind=='proposal' and not m.cross(j):
            R=m.reach[j]&~(1<<j); out['landings'].append(dict(report=j,proposal=p,height=m.E[j].body['height'],judged=judged(m.judge(p,R,m.line(R),m.E[j].body['height']))))
    for n,c in sorted(m.blocks.items()):
        p=m.E[n].body['proposal']
        if p is not None: out['charters'].append(dict(block=n,proposal=p,judged=judged(m.judge(p,c.reach&~(1<<n),c.up))))
    return out
def scenarios():
    sim.Book=Book; held=sim.scenarios(); sim.Book=Book.__mro__[1]
    return held,[(b.m,b.rec.ev,b.m.gen) for b in BOOKS]
if __name__=='__main__':
    STALE='--no-stale' not in sys.argv; sys.argv=[a for a in sys.argv if a!='--no-stale']
    held,books=scenarios()
    worlds=[(m,ev,g,random.Random(i)) for i,(m,ev,g) in enumerate(books)]+[world(int(sys.argv[2])*1000003+i) for i in range(int(sys.argv[1]))]+[charter(int(sys.argv[2])*7481+i) for i in range(int(sys.argv[1]))]+[stale(int(sys.argv[2])*100019+i) for i in range(int(sys.argv[1])//4 if STALE else 0)]
    W=[dict(export(m,ev,g),scenario=i<len(books)) for i,(m,ev,g,_) in enumerate(worlds)]
    A=[answers(m,r) for m,_,_,r in worlds]
    obs={i:dict(D(d)) for i,d in DEFS.items()}
    with open(sys.argv[3],'w',newline='\n') as f: f.write('{"obligations":'+json.dumps(obs,separators=(',',':'))+',\n"worlds":[\n'+',\n'.join(json.dumps(w,separators=(',',':')) for w in W)+'\n]}\n')
    if len(sys.argv)>4:
        with open(sys.argv[4],'w',newline='\n') as f: f.write('[\n'+',\n'.join(json.dumps(a,separators=(',',':'),default=unknown) for a in A)+'\n]\n')
    J=sum(len(q['answer']['judged']) for a in A for q in a['queries'] if q.get('answer'))+sum(len(a['landings'])+len(a['charters']) for a in A)
    print(len(books),'scenario worlds,',sum(v for _,v in held),'of',len(held),'scenarios holding;',len(W),'worlds,',sum(len(w['events']) for w in W),'events,',sum(len(a['refused']) for a in A),'refused,',J,'judgments')
