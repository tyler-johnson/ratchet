"""Worlds, proofs and what the checker of the proofs model says of them, as JSON. Usage:
dump.py <worlds> <seed> <worlds file> [answers file]

The worlds are every model sim.py's scenarios make, and then the random worlds `sim.py <worlds> <seed>` checks, each with
its world for rulings below and its world for rulings on the charter. Every proof sim.py hands a checker is kept: each
honest proof, each admitted again in another order, each given to a checker lacking a version or holding a line, each
delta, each proof from another line, each mutated proof, and every proof a scenario puts together by hand. Each is
written as what another implementation, with its own keys, encodings, signatures and ids, can build again from its own
copy of the world: anchors, question and base by event; the events carried, as the anchors' reach less the base's or as
a list, each with its own signature or another; a few changes to bytes, by name; and the answer carried, either as the
answer the prover gives or as a value. Then each is checked again by the model from that description alone, on checkers
that see the same proofs in the same order, and that outcome is written: accepted with its answer, refused with its
code (and, for not-an-event, the events of which the lowest id is named), or held with the version. A proof whose change
can't be said without the model's own bytes (an altered kind or body leaf) is left out and counted.

Ids. Events are their index in the world: those offered, in order, and then the forged ones, each from a recipe. Inside
questions and answers, an event is {"e": index}; the ledger id "ledger" (or "case-ledger", the ledger id of the proof's
own genesis); a seat {"seat": [block index or "ledger", name]}; an obligation {"ob": model id}; a block of another commons
{"block": model block id, as research/verdicts/dump.py gives it}; anything else {"junk": text, "digest": bool} (a
digest-shaped id that names nothing, or not a digest at all) or {"text": text}. A set of ids that the bytes list rising is
{"set": [...]}; reports and obligations, rising by their first id, {"rows": [...]}; a standing's capabilities, as the
grant lists them, {"caps": [{"text": action}, ...]}; a side's tag {"side": "landed" | "judged"}, 1 and 0 on the wire.
Where a proposal landed by one of several first reports, the lowest id's, an outcome is given for every choice
({"sets", "by"}, as research/verdicts/dump.py does). The model's id order is not the bytes', so nothing here depends on
it. The proofs model is loaded as it is but for two lines that also keep the events a refusal named the lowest of, and
sim.py as it is but for a line that keeps each scenario's name for the proofs checked before it."""
import itertools, json, os, random, sys, types
if os.environ.get('PYTHONHASHSEED')!='0' and __name__=='__main__': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order
RULES=3   # the kernel version whose rules the model judges every version under: a world says so ("judging"), P275, P281
HERE=os.path.dirname(os.path.abspath(__file__))
NAMED=[]; LABELS=[]
def load(name,path,patches,extra):
    src=open(path).read()
    for a,b in patches:
        assert src.count(a)==1,(name,a)
        src=src.replace(a,b)
    mod=types.ModuleType(name); mod.__file__=path; mod.__dict__.update(extra); sys.modules[name]=mod
    exec(compile(src,path,'exec'),mod.__dict__); return mod
model=load('model',os.path.join(HERE,'model.py'),[
    ("        if unread: raise Refused('not-an-event',unread[0])","        if unread: NAMED.append(unread); raise Refused('not-an-event',unread[0])"),
    ("        if failed: raise Refused('not-an-event',failed[0])","        if failed: NAMED.append(failed); raise Refused('not-an-event',failed[0])")],dict(NAMED=NAMED))
sim=load('sim',os.path.join(HERE,'sim.py'),[
    ("    def ok(name,v): out.append((name,bool(v)))","    def ok(name,v): out.append((name,bool(v))); LABELS.append(name)")],dict(LABELS=LABELS))
V,J,B,G=model.V,model.J,model.B,model.G
VS=sim.VS
bits,eid,sign,is_digest=model.bits,model.eid,model.sign,model.is_digest
# ---- definitions and roots, as research/verdicts/dump.py records them
KEYS={'commons','lo','hi','kinds','scope','t','apart','reads','floor','standing','q'}
DEFS={}; ROOTS={}
_oid,_root=J.oid,B.root_of
def oid(d):
    i=_oid(d); DEFS.setdefault(i,d); return i
def root_of(m):
    r=_root(m); ROOTS.setdefault(r,sorted(m.items(),key=repr)); return r
for mod in (J,V,model,sim,VS,VS.JS0,VS.JS):
    if hasattr(mod,'oid'): mod.oid=oid
for mod in (B,J,V,model,sim,VS,VS.JS0,VS.JS,VS.JS0.BS,VS.JS.BS):
    if hasattr(mod,'root_of'): mod.root_of=root_of
# ---- every world made, with every event offered to it; never a model a checker rebuilds
WORLDS=[]; CHECKING=[0]
_init,_admit,_check,_raw,_prove=model.Model.__init__,model.Model.admit,model.Checker.check,sim.raw,model.prove
def init(s,genesis,evs,impl=None,kernels=(1,2,3)):
    if not CHECKING[0]: s.offered=[]; WORLDS.append(s)
    _init(s,genesis,evs,impl,kernels)
def admit(s,e):
    if not CHECKING[0] and hasattr(s,'offered'): s.offered.append(e)
    return _admit(s,e)
CAPTURED=[]
def check(s,P):
    CHECKING[0]+=1; del NAMED[:]
    try: out=_check(s,P)
    finally: CHECKING[0]-=1
    CAPTURED.append(dict(checker=s,P=P,out=out,named=s.named,among=list(NAMED[-1]) if NAMED and out==('refused','not-an-event') else None,label=len(LABELS)))
    return out
RAWS={}                                                                           # what raw() made: its bytes but the claimed time
def raw(m,u,kind,body,seen,seq=None,prev=-1):
    out=_raw(m,u,kind,body,seen,seq,prev)
    last=max((j for j,e in enumerate(m.E) if e is not None and e.under==u),default=None) if prev==-1 else prev
    sq=(m.E[last].seq+1 if last is not None else 0) if seq is None else seq
    e=model.Ev(kind,u,sq,last,[j for j in seen if j!=last],body)
    RAWS.setdefault((id(m),model.frozen(out[0][:7])),(m,e,len(m.E)))
    return out
PROVED=[]
def prove(m,anchors,q,base=()):
    P=_prove(m,anchors,q,base); PROVED.append((m,tuple(anchors),q,tuple(base),P)); return keep(P,m)
_rebuild=model.Checker.rebuild
def rebuild(s,*a):
    CHECKING[0]+=1
    try: return _rebuild(s,*a)
    finally: CHECKING[0]-=1
model.Model.__init__,model.Model.admit,model.Checker.check,model.Checker.rebuild,sim.raw,model.prove=init,admit,check,rebuild,raw,prove
ORIGIN={}                                                                         # the world each proof dict was made from
def origin(P): o=ORIGIN.get(id(P)); return o[1] if o is not None and o[0] is P else None
def keep(P,m):
    if m is not None and isinstance(P,dict): ORIGIN[id(P)]=(P,m)
    return P
def derived(f):
    def g(P,*a,**k): return keep(f(P,*a,**k),origin(P))
    return g
for name in ('put','without','adding','restate','relabel'): setattr(sim,name,derived(getattr(sim,name)))
_bundle=sim.bundle
sim.bundle=lambda m,*a: keep(_bundle(m,*a),m)
MUTATED={}
_mutate=sim.mutate
def mutate(P,m,r):
    k,Q=_mutate(P,m,r)
    if Q is not None: MUTATED[id(Q)]=(k,Q)
    return k,Q
sim.mutate=mutate
# ---- a world's events as JSON, as research/verdicts/dump.py writes them
def is_def(v):
    try: return isinstance(v,tuple) and set(dict(v))==KEYS
    except (TypeError,ValueError): return False
def plain(v):
    if is_def(v): return {'ob':oid(v)}
    if isinstance(v,dict): return [[plain(k),plain(x)] for k,x in sorted(v.items(),key=repr)]
    if isinstance(v,(tuple,list,set,frozenset)): return [plain(x) for x in v]
    return v
def items(m): return plain(sorted(m.items(),key=repr))
def rules(m):
    out={}
    for c in [m.root]+list(m.blocks.values()):
        for n,v in c.state.items():
            if n.startswith('rule/'): out[model.digest('rule',v)]=v
    return out
def version_of(m,b):
    p=b['p']
    if p is not None and (not isinstance(p,int) or p>=len(m.E) or m.E[p] is None or m.E[p].kind!='proposal'): return None
    X=m.E[p].body['commons'] if p is not None else b.get('commons')
    try: M=m.mani(b['base'],X)
    except (KeyError,TypeError): M=None
    if M is None: return None
    prop=V.apply(M,m.E[p].body['change']) if p is not None else M
    cur={X:M}
    for Y,j in b['heads']:
        try: x=m.mani(j,Y)
        except (KeyError,TypeError): x=None
        if x is not None and Y not in cur: cur[Y]=x
    return X,prop,cur
def extra(m,e,R):
    b=e.body; out={}
    if e.kind=='block':
        if b['commons']=='charter': before=m.gen if b['prev']==G else (m.blocks[b['prev']].state if b['prev'] in m.blocks else None)
        else: before=m.manifest(b['prev']) if b['prev']==G or b['prev'] in m.body else None
        new=None if before is None else V.apply(before,b['change'])
        out['root']=None if new is None else dict(ok=_root(new)==b['root'],new=items(new))
        if b['commons']!='charter': out['bid']=B.block_id(b)
    if e.kind=='proposal' and b['commons']!='charter': out['base']=plain(ROOTS[b['base']]) if b.get('base') in ROOTS else None
    if e.kind=='evidence':
        Vn=version_of(m,b); sl=[]
        for of,lo,hi,view,root in b['slices']:
            M=None if Vn is None else m.get(Vn,of)
            if M is None or view not in('full','names') or not J.rng_ok(lo,hi): sl.append(None); continue
            sl.append(dict(ok=m.rr(M,lo,hi,view)==root,entries=items({n:v for n,v in M.items() if J.inr(n,lo,hi)})))
        out['slices']=sl
    if e.kind=='verdict': out['rule']=plain(R[b['rule']]) if isinstance(b.get('rule'),str) and b['rule'] in R else None
    return out
def event_json(m,e,R): return dict(kind=e.kind,under=plain(e.under),seq=e.seq,prev=e.prev,seen=sorted(e.seen),body={k:plain(v) for k,v in e.body.items()},**extra(m,e,R))
# ---- translating a proof the model checked into what another implementation builds
class Untold(Exception): pass
class World:
    """One world's proofs, as JSON: its checkers, its forged events and its cases."""
    def __init__(s,m):
        s.m=m; s.checkers=[]; s.ck={}; s.forged=[]; s.fk={}; s.cases=[]; s.outs=[]; s.models=[]; s.untold={}; s.byid={}
        s.stab=model.seats_of(m.gen,m.lid,m.wire); s.seat={}
        for x,(b,name) in s.stab.items(): s.seat[x]=['ledger' if b==G else m.idx[b],name]
        s.time={}
        for i,w in m.wire.items(): s.time.setdefault(model.frozen(w[0][:7]),m.idx[i])
        s.bids={B.block_id(e.body) for e in m.E if e is not None and e.kind=='block' and e.body['commons']!='charter'}
        s.bids|={B.block_id(e.body) for e in m.offered if e.kind=='block' and isinstance(e.body,dict) and e.body.get('commons')!='charter'}
    def n(s): return len(s.m.E)
    def forge(s,key,recipe,x):
        key=model.frozen(key)
        if key not in s.fk: s.fk[key]=len(s.forged); s.forged.append((recipe,x)); s.byid[eid(x)]=s.n()+s.fk[key]
        return s.n()+s.fk[key]
    def own(s,x): return sign(model.key_of(s.m.gen,s.m.wire,x[2],s.stab),eid(x))
    def eref(s,x,genesis=None):
        """An event's bytes as an index: offered, or forged from a recipe."""
        m=s.m; i=eid(x)
        if i in m.idx and m.wire[i][0]==x: return m.idx[i]
        r=RAWS.get((id(m),model.frozen(x[:7])))
        if r is not None:
            e=r[1]; ok=not(e.kind in('proposal','block') and not model.rises(e.body['change']))
            return s.forge(('raw',x),dict(raw=event_json(m,e,rules(m)),time=x[7],**({} if ok else {'as-given':True})),x)
        n=s.time.get(model.frozen(x[:7]))
        if n is not None: return s.forge(('time',x),{'of':n,'time':x[7]},x)
        n=x[7] if isinstance(x[7],int) and not isinstance(x[7],bool) and 0<=x[7]<s.n() and m.E[x[7]] is not None else None
        if n is None: raise Untold('bytes of no event')
        y=m.wire[m.ids[n]][0]; D=[k for k in range(8) if x[k]!=y[k]]
        def f(op): return s.forge(('op',x),{'of':n,'surgery':op},x)
        if D==[5]:
            if x[5] is None: return f(['seen-null'])
            if isinstance(x[5],tuple) and sorted(x[5])==sorted(y[5]) and x[5]==tuple(reversed(y[5])): return f(['seen-reversed'])
            if isinstance(x[5],tuple) and x[5]==y[5][:-1] and y[5][-1] in m.idx: return f(['seen-without',m.idx[y[5][-1]]])
            if isinstance(x[5],tuple) and len(x[5])==len(y[5]) and sum(a!=b for a,b in zip(x[5],y[5]))==1 and not all(is_digest(a) for a in x[5]): return f(['seen-junk'])
        if D==[3] and isinstance(x[3],int) and not isinstance(x[3],bool): return f(['seq',x[3]])
        if D==[2] and isinstance(x[2],str) and not is_digest(x[2]): return f(['under-junk'])
        if D==[4] and x[4]==0 and y[4] is None: return f(['prev',0])
        if D==[4] and isinstance(x[4],str) and not is_digest(x[4]): return f(['prev-junk'])
        if D==[0] and isinstance(x[0],str) and not is_digest(x[0]): return f(['ledger-junk'])   # not a digest: not an event, at step 3
        if D==[0] and isinstance(x[0],str): return f(['ledger-other'])                 # a digest of another ledger: see below
        if D==[6] and isinstance(x[6],dict):
            gone=set(y[6])-set(x[6]); moved=[k for k in x[6] if x[6][k]!=y[6].get(k)]
            if len(gone)==1 and not moved and not set(x[6])-set(y[6]): return f(['body-without',gone.pop()])
            if moved==['at'] and x[1]=='verdict' and isinstance(x[6]['at'],int) and not isinstance(x[6]['at'],bool): return f(['verdict-at-int',x[6]['at']])
        raise Untold('an event changed in %s'%D)
    def entry(s,w):
        x,sg=w; n=s.eref(x)
        if sg==s.own(x): return n
        return {'e':n,'sig':'zero' if sg=='0'*16 else 'forger'}
    def ref(s,x,case_lid=None):
        """An id where the bytes put one: an event, the ledger, a seat, or junk."""
        m=s.m
        if isinstance(x,str):
            if x in m.idx: return m.idx[x]
            if x==m.lid: return 'ledger'
            if x==case_lid: return 'case-ledger'
            if x in s.byid: return s.byid[x]
            if x in s.seat: return {'seat':s.seat[x]}
            return {'junk':x,'digest':is_digest(x)}
        return {'notid':plain(x)}
    def tag(s,x,case_lid):
        """A value inside a question or an answer: ids tagged."""
        if isinstance(x,str):
            if x in s.m.idx or x in s.byid: return {'e':s.ref(x)}
            if x==s.m.lid: return 'ledger'
            if x==case_lid: return 'case-ledger'
            if x in s.seat: return {'seat':s.seat[x]}
            if x in DEFS: return {'ob':x}
            return {'text':x}
        if isinstance(x,tuple): return [s.tag(y,case_lid) for y in x]
        if isinstance(x,(bool,int)) or x is None: return x
        return {'notid':plain(x)}
    def question(s,q,case_lid):
        if not isinstance(q,tuple) or not q or q[0] not in model.QUESTIONS: return {'notid':plain(q)}
        k=model.QUESTIONS.index(q[0]); out=[k]
        for i,x in enumerate(q[1:]):
            if q[0]=='status' and i==0: out.append({'name':x} if isinstance(x,str) else s.tag(x,case_lid))
            elif q[0]=='status' and i==1 and isinstance(x,str) and x in s.bids: out.append({'block':x})
            elif isinstance(x,str) and not(x in s.m.idx or x in s.byid or x==s.m.lid or x in s.seat): out.append({'junk':x,'digest':is_digest(x)})
            elif isinstance(x,str): out.append(s.tag(x,case_lid))
            else: out.append({'notid':plain(x)})
        return out
    def answer(s,a,shape,L):
        """An answer by section 7's grammar where it fits, each part generic where it doesn't."""
        T=lambda v: s.tag(v,L)
        ids=lambda v: isinstance(v,tuple) and all(isinstance(x,str) for x in v)
        S=lambda v: {'set':[T(x) for x in v]} if ids(v) else T(v)
        def Jd(v):
            if v is None: return None
            if not(isinstance(v,tuple) and len(v)==6): return T(v)
            obs=v[3]
            o={'rows':[[T(x[0]),T(x[1]),T(x[2]),S(x[3])] for x in obs]} if isinstance(obs,tuple) and all(isinstance(x,tuple) and len(x)==4 for x in obs) else T(obs)
            return [T(v[0]),T(v[1]),S(v[2]),o,S(v[4]),None if v[5] is None else S(v[5])]
        def side(v):
            if not(isinstance(v,tuple) and len(v)==4): return T(v)
            return [{'side':v[0]} if v[0] in('landed','judged') else T(v[0]),T(v[1]),T(v[2]),Jd(v[3])]
        def res(r):
            if shape=='status' and isinstance(r,tuple) and len(r)==6:
                rp=r[4]; reps={'rows':[[T(x[0]),T(x[1]),Jd(x[2]),Jd(x[3]),Jd(x[4])] for x in rp]} if isinstance(rp,tuple) and all(isinstance(x,tuple) and len(x)==5 for x in rp) else T(rp)
                return [T(r[0]),T(r[1]),T(r[2]),T(r[3]),reps,S(r[5])]
            if shape=='decision' and isinstance(r,tuple) and len(r)==3: return [side(r[0]),None if r[1] is None else side(r[1]),S(r[2])]
            if shape=='truth' and isinstance(r,tuple) and len(r)==2: return [T(r[0]),Jd(r[1])]
            if shape=='permits' and isinstance(r,tuple) and len(r)==3: return [T(r[0]),Jd(r[1]),T(r[2])]
            if shape=='standing' and isinstance(r,tuple) and len(r)==3: return [T(r[0]),{'caps':[T(x) for x in r[1]]} if ids(r[1]) else T(r[1]),T(r[2])]
            return T(r)
        if not(isinstance(a,tuple) and len(a)==5): return {'shape':'raw','value':T(a)}
        return {'shape':shape,'value':[T(a[0]),T(a[1]),res(a[2]),T(a[3]),S(a[4])]}
    def checker(s,c):
        if id(c) in s.ck: return s.ck[id(c)]
        m=s.m
        if c.lid==m.lid: led='world'
        else:
            g=next((Q[1] for Q in [x['P'] for x in CAPTURED] if isinstance(Q,dict) and isinstance(Q.get(1),tuple) and len(Q[1])==2 and _lid(Q[1])==c.lid),None)
            led={'genesis':s.genesis(g)} if g is not None else {'junk':c.lid,'digest':is_digest(c.lid)}
        cfg=dict(ledger=led,impl=None if c.impl is None else sorted(c.impl),line=None if c.line is None else [s.ref(x) for x in c.line],limit=c.limit,shuffle=c.rng is not None)
        s.ck[id(c)]=len(s.checkers); s.checkers.append((cfg,c)); return s.ck[id(c)]
    def genesis(s,g):
        """A genesis as world genesis's entries added, changed or dropped, and its kernels."""
        m=s.m; e,k=g; out={}
        add=sorted((n for n in e if n not in m.gen or e[n]!=m.gen[n]),key=repr); drop=sorted((n for n in m.gen if n not in e),key=repr)
        if add: out['add']=[[n,plain(e[n])] for n in add]
        if drop: out['drop']=drop
        if tuple(k)!=tuple(m.kernels): out['kernels']=list(k)
        return out
    def reach_of(s,xs):
        R=0
        for x in xs: R|=s.m.reach[x]
        return R
    def honest_events(s,A,base):
        m=s.m; R=s.reach_of(A)&~s.reach_of(base)
        return tuple(sorted((m.wire[m.ids[j]] for j in bits(R)),key=lambda w: eid(w[0])))
    def case(s,c):
        """A captured check as a case, or Untold."""
        m=s.m; P=c['P']
        if not(isinstance(P,dict) and isinstance(P.get(1),tuple) and len(P[1])==2 and isinstance(P[1][0],dict)): raise Untold('a proof out of form')
        g=P[1]; L=_lid(g) if (g[0],tuple(g[1]))!=(m.gen,tuple(m.kernels)) else None
        out={'checker':s.checker(c['checker'])}
        if L is not None: out['genesis']=s.genesis(g)
        ws=P.get(3,())
        if not(isinstance(ws,tuple) and all(isinstance(w,tuple) and len(w)==2 and isinstance(w[0],tuple) and len(w[0])==8 for w in ws)): raise Untold('events out of form')
        rel=None
        if L is not None and ws and all(w[0][0]==L for w in ws): rel=s.relabeled(P)
        if rel is not None: out['relabel']=True; P=rel
        A=P.get(2,()); base=P.get(6) if 6 in P else None
        for w in P[3]: s.eref(w[0])                                                     # forged events first, so that ids name them
        out['anchors']=[s.ref(x) for x in A] if isinstance(A,tuple) else {'notid':plain(A)}
        if base is not None: out['base']=[s.ref(x) for x in base] if isinstance(base,tuple) else {'notid':plain(base)}
        for k in P:
            if k not in(0,1,2,3,4,5,6): raise Untold('a key out of form')
        if P.get(0)!=model.VERSION: raise Untold('another version')
        ws=P[3]
        Ai=[m.idx.get(x) for x in A] if isinstance(A,tuple) else [None]; Bi=[m.idx.get(x) for x in (base or ())]
        if None not in Ai and None not in Bi and ws==s.honest_events(Ai,Bi): pass         # the reach, less the base's
        else:
            uniq=sorted({eid(w[0]):w for w in ws}.values(),key=lambda w: eid(w[0])); order=None
            if list(ws)!=uniq:
                ids=[eid(w[0]) for w in ws]
                if len(ids)==len(uniq)+1 and len(set(ids))==len(uniq) and sorted(ids)==ids: order=['repeat',[eid(w[0]) for w in uniq].index(next(i for i in ids if ids.count(i)>1))]
                elif len(ids)==len(set(ids)): order=['swap',next(i for i in range(len(ids)-1) if ids[i]>ids[i+1])]
                else: raise Untold('events in another order')
            if order is not None: out['order']=order
            if None not in Ai and None not in Bi and tuple(uniq)==s.honest_events(Ai,Bi): pass
            else: out['events']=[s.entry(w) for w in uniq]
        out['question']=s.question(P[4],L)
        q=P[4]; a=P[5]
        src=next((x for x in reversed(PROVED) if x[0] is m and x[4][5]==a and x[4][2]==A and x[4][4]==q and x[4].get(6,())==(base or ())),None) \
            or next((x for x in reversed(PROVED) if x[0] is m and x[4][5]==a),None)
        if src is not None and rel is None:
            out['answer']={'proved':{'anchors':[m.idx[x] for x in src[4][2]],'question':s.question(src[4][4],None),**({'base':[m.idx[x] for x in src[4][6]]} if 6 in src[4] else {})}}
        else: out['answer']=s.answer(a,classify(a,q),L)
        return out
    def relabeled(s,P):
        """The proof P is the relabelling of, by sim.relabel, to its genesis."""
        for x in reversed(PROVED):
            if x[0] is s.m and len(x[4][3])==len(P[3]):
                try:
                    if sim.relabel(x[4],P[1][0],P[1][1])==P: return x[4]
                except Exception: pass
        return None
def _lid(g):
    try: return model.ledger_id(*g)
    except Exception: return None
def classify(a,q):
    """Which question's result an answer holds, by its form; the question's where the form says nothing."""
    r=a[2] if isinstance(a,tuple) and len(a)==5 else None
    J6=lambda v: isinstance(v,tuple) and len(v)==6
    if isinstance(r,bool): return 'in'
    if isinstance(r,tuple):
        if len(r)==6: return 'status'
        if len(r)==3 and (r[0] is None or isinstance(r[0],tuple)): return 'decision'
        if len(r)==2 and isinstance(r[0],bool) and (r[1] is None or J6(r[1])): return 'truth'
        if len(r)==2 and not isinstance(r[0],bool) and isinstance(r[0],int): return 'level'
        if len(r)==3 and isinstance(r[1],tuple) and all(isinstance(x,str) for x in r[1]): return 'standing'
        if len(r)==3 and (r[1] is None or J6(r[1])): return 'permits'
    return q[0] if isinstance(q,tuple) and q and q[0] in model.QUESTIONS else 'raw'
# ---- building a case's proof again, in the model, from its description alone
def untag(W,v,L):
    m=W.m
    if isinstance(v,list): return tuple(untag(W,x,L) for x in v)
    if isinstance(v,dict):
        if 'e' in v and len(v)==1: return W.eid_of(v['e'])
        if 'seat' in v: b,n=v['seat']; return model.sid(m.lid if b=='ledger' else W.eid_of(b),n)
        if 'ob' in v: return v['ob']
        if 'text' in v: return v['text']
        if 'side' in v: return v['side']
        if 'junk' in v: return v['junk']
        if 'name' in v: return v['name']
        if 'block' in v: return v['block']
        if 'notid' in v: return unplain(v['notid'])
        if 'set' in v: return tuple(untag(W,x,L) for x in v['set'])
        if 'rows' in v: return tuple(untag(W,x,L) for x in v['rows'])
        if 'caps' in v: return tuple(untag(W,x,L) for x in v['caps'])
        raise ValueError(v)
    if v=='ledger': return m.lid
    if v=='case-ledger': return L
    return v
def unplain(v): return tuple(unplain(x) for x in v) if isinstance(v,list) else v
def eid_of(W,n):
    m=W.m
    if n<W.n(): return m.ids[n]
    return eid(W.forged[n-W.n()][1])
World.eid_of=eid_of
def uref(W,v,L=None):
    if isinstance(v,int) and not isinstance(v,bool): return W.eid_of(v)
    if v=='ledger': return W.m.lid
    if v=='case-ledger': return L
    return untag(W,v,L)
def ugenesis(W,d):
    e=dict(W.m.gen)
    for n,c in d.get('add',()): e[n]=unplain_value(c)
    for n in d.get('drop',()): e.pop(n,None)
    return (e,tuple(d.get('kernels',W.m.kernels)))
def unplain_value(c):
    if isinstance(c,list): return tuple(unplain_value(x) for x in c)
    if isinstance(c,dict) and set(c)=={'ob'}: return DEFS[c['ob']]
    return c
def bytes_of(W,n,sig):
    """A forged event's bytes from its recipe, and a signature: its own key's, another key's, or zeros."""
    m=W.m
    if n<W.n(): x=m.wire[m.ids[n]][0]
    else:
        rec,x0=W.forged[n-W.n()]
        if 'raw' in rec: x=x0[:7]+(rec['time'],)
        elif 'time' in rec and 'surgery' not in rec: x=m.wire[m.ids[rec['of']]][0][:7]+(rec['time'],)
        else:
            y=m.wire[m.ids[rec['of']]][0]; op=rec['surgery']; x=list(y)
            if op[0]=='seen-null': x[5]=None
            elif op[0]=='seen-reversed': x[5]=tuple(reversed(y[5]))
            elif op[0]=='seen-without': x[5]=tuple(i for i in y[5] if i!=m.ids[op[1]])
            elif op[0]=='seen-junk': x[5]=x0[5]
            elif op[0]=='seq': x[3]=op[1]
            elif op[0]=='under-junk': x[2]=y[2]+'x'
            elif op[0]=='prev': x[4]=op[1]
            elif op[0]=='prev-junk': x[4]=y[4]+'x'
            elif op[0]=='ledger-other': x[0]=model.digest('another ledger')     # a digest of no ledger
            elif op[0]=='ledger-junk': x[0]=x0[0]                                 # a byte string that isn't a digest
            elif op[0]=='body-without': x[6]={k:v for k,v in y[6].items() if k!=op[1]}
            elif op[0]=='verdict-at-int': x[6]=dict(y[6],at=op[1])
            x=tuple(x)
    i=eid(x)
    if sig=='own': s=W.own(x)
    elif sig=='zero': s='0'*16
    else: s=sign('kforger',i)
    return (x,s)
def materialize(W,c):
    m=W.m; L=None; g=(dict(m.gen),tuple(m.kernels))
    if 'genesis' in c: g=ugenesis(W,c['genesis']); L=model.ledger_id(*g)
    A=tuple(uref(W,x,L) for x in c['anchors']) if isinstance(c['anchors'],list) else unplain(c['anchors']['notid'])
    base=None if 'base' not in c else tuple(uref(W,x,L) for x in c['base']) if isinstance(c['base'],list) else unplain(c['base']['notid'])
    if 'events' in c:
        ws=[bytes_of(W,e,'own') if not isinstance(e,dict) else bytes_of(W,e['e'],e['sig']) for e in c['events']]
    else:
        Ai=[m.idx[x] for x in A]; Bi=[m.idx[x] for x in base or ()]; ws=list(W.honest_events(Ai,Bi))
    ws.sort(key=lambda w: eid(w[0]))
    if 'order' in c:
        k,i=c['order']
        if k=='swap': ws[i],ws[i+1]=ws[i+1],ws[i]
        else: ws=ws[:i+1]+ws[i:]
    q=untag(W,c['question'],L) if not isinstance(c['question'],dict) else unplain(c['question']['notid'])
    if isinstance(c['question'],list): q=(model.QUESTIONS[c['question'][0]],)+q[1:]
    a=c['answer']
    if 'proved' in a:
        pr=a['proved']; qq=untag(W,pr['question'],None); qq=(model.QUESTIONS[pr['question'][0]],)+qq[1:]
        ans=_prove(m,[m.idx[W.eid_of(x)] for x in pr['anchors']],question_model(W,qq),[m.idx[W.eid_of(x)] for x in pr.get('base',())])[5]
    else: ans=untag(W,a['value'],L)
    P={0:model.VERSION,1:g,2:A,3:tuple(ws),4:q,5:ans}
    if base is not None: P[6]=base
    if c.get('relabel'): P[1]=(dict(m.gen),tuple(m.kernels)); P=sim.relabel(P,g[0],g[1])
    return P
def question_model(W,q):
    """A question by ids, as the prover takes it: by the world's indices, a seat as the model's grant."""
    m=W.m; k=q[0]
    def ev(x): return m.idx[x]
    def gr(x):
        if x in m.idx: return m.idx[x]
        b,name=W.stab[x]; return ('seat',G if b==G else m.idx[b],name)
    if k=='status': return q
    if k=='permits': return (k,ev(q[1]),gr(q[2]))
    if k=='standing': return (k,gr(q[1]))
    return (k,ev(q[1]))
# ---- outcomes
def outcome(W,o,P,among):
    if o[0]=='accepted': return None                                              # filled in by finish()
    if o[0]=='held': return {'held':o[1]}
    if o[0]=='refused':
        out={'refused':o[1]}
        if o[1]=='not-an-event':
            def named(x):
                r=W.ref(x)
                if not isinstance(r,dict): return r
                t=next((w[0][7] for w in P[3] if eid(w[0])==x),None)                   # an event relabeled to another genesis
                assert t is not None and t<W.n(),x
                return {'relabeled':t}
            out['named']=sorted((named(x) for x in among),key=json.dumps)
        return out
    raise AssertionError(o)
def clear(m): m.memo,m.bmemo,m.hmemo,m.clmemo={},{},{},{}
def choices(m,fs):
    """Every value of fs where a proposal landed by one of several first reports: each choice of the lowest, as
    research/verdicts/dump.py makes them, sets found under each choice added until none is new."""
    real=type(m).lowest.__get__(m); seen=[]
    def run(mp):
        def low(js):
            k=tuple(sorted(js))
            if len(k)>1 and k not in seen: seen.append(k)
            return mp.get(k,real(js)) if mp is not None else real(js)
        clear(m); m.lowest=low
        try: return [f() for f in fs]
        finally: del m.lowest; clear(m)
    first=run(None)
    if not seen: return None,first
    out={}
    while True:
        n=len(seen); picks=list(itertools.product(*[list(x) for x in seen]))
        for pick in picks:
            key=tuple(pick)
            if key not in out: out[key]=run(dict(zip(seen,pick)))
        if len(seen)==n: break
    full={k:v for k,v in out.items() if len(k)==len(seen)}
    return seen,full
def multi(m,R):
    """Whether two first reports in R name one proposal, so that a landing there may be a choice."""
    c={}
    for j in bits(R):
        if j in m.valid and m.E[j].kind=='block' and m.E[j].body.get('proposal') is not None: c[m.E[j].body['proposal']]=c.get(m.E[j].body['proposal'],0)+1
    return any(v>1 for v in c.values())
def finish(W,i,P,o):
    """The outcome of case i, by every choice of the lowest where one is made."""
    m=W.m; c=W.cases[i]; c=W.cases[c['as']] if 'as' in c else c
    base=outcome(W,o,P,W.among[i])
    if o[0]=='accepted' or o==('refused','differs'):
        A=P[2]; q=P[4]; Ai=[m.idx.get(x) for x in A]
        shape=q[0]
        if None in Ai or 'genesis' in c or c.get('relabel'):
            if o[0]=='accepted': raise AssertionError('accepted off the world')
            return base
        R=W.reach_of(Ai)
        try: qm=question_model(W,q)
        except (KeyError,TypeError): qm=None
        given=lambda: P[5]
        if 'proved' in c['answer']:
            pr=c['answer']['proved']; qq=untag(W,pr['question'],None); qq=(model.QUESTIONS[pr['question'][0]],)+qq[1:]
            R0=W.reach_of([m.idx[W.eid_of(x)] for x in pr['anchors']]); q0=question_model(W,qq)
            given=lambda: model.answer(m,R0,q0,model.ids_of(m))
        def got():
            try: return model.answer(m,R,qm,model.ids_of(m))
            except (model.Refused,model.Held,KeyError,TypeError): return None
        if qm is None or not (multi(m,R) or ('proved' in c['answer'] and multi(m,R0))):
            if o[0]=='accepted': return {'accepted':W.answer(o[1],shape,None)}
            return base
        sets,vals=choices(m,[given,got])
        if sets is None:
            if o[0]=='accepted':
                assert vals[1]==o[1],'an answer that moves when computed again'; return {'accepted':W.answer(o[1],shape,None)}
            return base
        by={}
        for pick,(gv,cv) in sorted(vals.items()):
            k=','.join(str(x) for x in pick)
            by[k]={'accepted':W.answer(cv,shape,None)} if gv==cv and cv is not None else {'refused':'differs'}
        if len({json.dumps(v,sort_keys=True) for v in by.values()})==1: return next(iter(by.values()))
        W.choice+=1
        return {'sets':[list(x) for x in sets],'by':by}
    return base
# ---- one world's checks, made into cases and checked again
def told(W,caps,kind_of):
    """Each captured check of W as a case; then each case built again and checked again by the model."""
    W.among=[]; W.choice=0; W.labels=[]; first={}
    for c in caps:
        try: d=W.case(c)
        except Untold as x:
            W.untold[str(x)]=W.untold.get(str(x),0)+1
            if os.environ.get('DUMP_DEBUG'): print('left out:',x,kind_of(c),file=sys.stderr)
            continue
        k=kind_of(c)
        key=json.dumps({a:b for a,b in d.items() if a!='checker'},sort_keys=True)
        if key in first: d={'checker':d['checker'],'as':first[key]}
        else: first[key]=len(W.cases)
        d['kind']=k
        W.cases.append(d); W.labels.append(c); W.among.append(c['among'] or [])
    shadows={}; W.outs=[]; W.mismatch=[]
    for i,d in enumerate(W.cases):
        cfg,_=W.checkers[d['checker']]
        if d['checker'] not in shadows:
            led=W.m.lid if cfg['ledger']=='world' else model.ledger_id(*ugenesis(W,cfg['ledger']['genesis'])) if 'genesis' in cfg['ledger'] else cfg['ledger']['junk']
            shadows[d['checker']]=model.Checker(led,impl=None if cfg['impl'] is None else set(cfg['impl']),line=None if cfg['line'] is None else [uref(W,x) for x in cfg['line']],
                                                limit=cfg['limit'],rng=random.Random(1000+i) if cfg['shuffle'] else None)
        ck=shadows[d['checker']]
        src=W.cases[d['as']] if 'as' in d else d
        P=materialize(W,src); CHECKING[0]+=1; del NAMED[:]
        try: o=_check(ck,P)
        finally: CHECKING[0]-=1
        among=list(NAMED[-1]) if NAMED and o==('refused','not-an-event') else []
        W.among[i]=among
        rec=W.labels[i]
        if (o,ck.named)!=(rec['out'],rec['named']) and not(o==('refused','not-an-event') and rec['out']==o):
            W.mismatch.append((i,rec['out'],o))
        W.outs.append(finish(W,i,P,o))
def kind_of_world(c):
    P=c['P']; k=MUTATED.get(id(P))
    if k is not None: return 'mutated: '+k[0]
    ck=c['checker']
    if ck.rng is not None: return 'another order'
    if ck.impl is not None: return 'lacking a version'
    if ck.line is not None: return 'on a line'
    if 6 in P: return 'delta'
    return 'honest'
def export(W):
    m=W.m; R=rules(m)
    assert len(m.E)==len(m.offered)
    forged=[]
    for rec,x in W.forged: forged.append(rec)
    return dict(judging=RULES,genesis=plain(sorted(m.gen.items(),key=repr)),kernels=list(m.kernels),impl=None,
                events=[event_json(m,e,R) for e in m.offered],forged=forged,checkers=[cfg for cfg,_ in W.checkers],proofs=W.cases)
def stats(St,W):
    St('worlds'); St('cases',len(W.cases)); St('events',len(W.m.offered)); St('forged events',len(W.forged)); St('pick-dependent outcomes',W.choice)
    for k,v in W.untold.items(): St('left out: %s'%k,v)
    for d,o in zip(W.cases,W.outs):
        what='accepted' if o is not None and 'accepted' in o else 'by choice' if o is not None and 'sets' in o else 'held' if o is not None and 'held' in o else o['refused'] if o is not None else '?'
        St('%s: %s'%(d['kind'] if not d['kind'].startswith('A') else 'scenarios',what))
    St('mismatches',len(W.mismatch))
def owner(*Ps):
    """The world whose events some proofs carry, all of them if one does."""
    best=None; score=-1
    ids=set()
    for P in Ps:
      if isinstance(P,dict):
        for w in P.get(3,()) if isinstance(P.get(3),tuple) else ():
            if isinstance(w,tuple) and w and isinstance(w[0],tuple) and len(w[0])==8: ids.add(eid(w[0])); ids.add(('raw',model.frozen(w[0][:7]))); ids.add(('base',w[0][7],repr(w[0][1:3])))
        ids|=set(x for x in P.get(2,()) if isinstance(x,str)) if isinstance(P.get(2),tuple) else set()
    for m in WORLDS:
        if not hasattr(m,'idx'): continue
        def based(t,k):
            return isinstance(t,int) and not isinstance(t,bool) and 0<=t<len(m.E) and m.E[t] is not None and repr(m.wire[m.ids[t]][0][1:3])==k
        n=sum(1 for x in ids if (isinstance(x,str) and x in m.idx) or (isinstance(x,tuple) and x[0]=='raw' and (id(m),x[1]) in RAWS) or (isinstance(x,tuple) and x[0]=='base' and based(x[1],x[2])))
        if n>=score and n>0: best,score=m,n
    return best
if __name__=='__main__':
    n,seed=int(sys.argv[1]),int(sys.argv[2])
    out_worlds=[]; out_answers=[]; stat={}; St=lambda k,v=1: stat.__setitem__(k,stat.get(k,0)+v)
    # the scenarios
    sc=sim.scenarios(model); held=sum(v for _,v in sc)
    assert held==len(sc),[k for k,v in sc if not v]
    names=[k for k,_ in sc]
    by={}; ck={}
    for c in CAPTURED: ck.setdefault(id(c['checker']),[]).append(c['P'])     # every proof one checker saw, in one world
    home={k:next((o for o in map(origin,Ps) if o is not None),None) or owner(*Ps) for k,Ps in ck.items()}
    for c in CAPTURED:
        m=home[id(c['checker'])]
        if m is None:
            St('left out: a proof of no world')
            if os.environ.get('DUMP_DEBUG'): print('no world:',names[c['label']] if c['label']<len(names) else '?',str(c['P'])[:300],file=sys.stderr)
            continue
        by.setdefault(id(m),(m,[]))[1].append(c)
    order=[by[id(m)] for m in WORLDS if id(m) in by]
    for m,caps in order:
        W=World(m)
        told(W,caps,lambda c: names[c['label']] if c['label']<len(names) else 'scenario')
        stats(St,W); out_worlds.append(dict(export(W),scenario=True)); out_answers.append(dict(fit=m.fit,outcomes=W.outs,mismatch=[list(map(str,x)) for x in W.mismatch]))
    scen=len(out_worlds); del CAPTURED[:]; del WORLDS[:]; RAWS.clear()
    # the random worlds sim.py checks, in its order
    bad=[]; Sx=lambda k,n=1: None
    def one(m,c,r,w):
        del CAPTURED[:]; MUTATED.clear(); del PROVED[:]
        sim.world_checks(model,m,c,r,w,Sx,lambda k,w_: bad.append((k,w_)))
        caps=list(CAPTURED)
        W=World(m); told(W,caps,kind_of_world); stats(St,W)
        out_worlds.append(dict(export(W),scenario=False)); out_answers.append(dict(fit=m.fit,outcomes=W.outs,mismatch=[list(map(str,x)) for x in W.mismatch]))
        del WORLDS[:]; RAWS.clear(); ORIGIN.clear()
    leaf=lambda m: max(m.leaves(),key=lambda x:(x.height,-(x.at if x.at!=G else -1)))
    for w in range(n):
        r=random.Random(seed*100003+w); m,c=sim.worlds(model,r,w)
        if c is not None: one(m,c,r,w)
        b_=VS.JS0.below_world(model.Model,random.Random(seed*7477+w)); m=b_.m
        if m.fit: one(m,leaf(m),random.Random(seed*7919+w),w)
        b_=VS.JS0.charter_world(model.Model,random.Random(seed*7481+w)); m=b_.m
        if m.fit: one(m,leaf(m),random.Random(seed*7927+w),w)
    assert not bad,bad[:5]
    mism=[(k,x) for k,a in enumerate(out_answers) for x in a['mismatch']]
    for k,x in mism[:40]: print('mismatch: world %d case %s: model %s, again %s'%(k,x[0],x[1][:200],x[2][:200]),file=sys.stderr)
    if mism: sys.exit('%d proofs checked otherwise when built again from their description'%len(mism))
    for a in out_answers: del a['mismatch']
    obs={i:dict(V.D(d)) for i,d in DEFS.items()}
    with open(sys.argv[3],'w',newline='\n') as f:
        f.write('{"obligations":'+json.dumps(obs,separators=(',',':'),sort_keys=True)+',\n"worlds":[\n'+',\n'.join(json.dumps(w,separators=(',',':')) for w in out_worlds)+'\n]}\n')
    if len(sys.argv)>4:
        with open(sys.argv[4],'w',newline='\n') as f: f.write('[\n'+',\n'.join(json.dumps(a,separators=(',',':')) for a in out_answers)+'\n]\n')
    print('%d of %d scenarios holding; %d worlds (%d from scenarios), %d events, %d forged, %d proofs checked'%(held,len(sc),len(out_worlds),scen,stat.get('events',0),stat.get('forged events',0),stat.get('cases',0)))
    for k in sorted(stat): print('  %-60s %s'%(k,stat[k]))
