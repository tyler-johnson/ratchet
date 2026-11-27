"""The rules of docs/proofs.md, draft 1: complete proofs, their bytes, and their checker. Built on
research/verdicts/model.py, loaded as it is into a private copy (which loads the judging and blocks models the same way),
so nothing there changes.

A proof is genesis, the reach of its anchors, whole, as bytes, a question and its answer. Here bytes are Python values:
an event is (ledger id, kind, under, seq, prev, seen, body), every event it names given by id, and a signature. An id is
the digest of that value, and a signature the digest of the id with the signer's key, which only its holder uses: a
seat's key is its entry's, a share's is fixed by the share's id. The checker rebuilds a verdicts model from the proof
alone and answers the question there. Model events name each other by index, and model contents hold indices (an `ended/`
entry's, so a charter root depends on them), so the checker admits each event at the index its claimed time gives, which is
where it was first made: the rebuilt model is the original's, restricted to the proof. The kernel's admission depends on no
order. This model gives every event its id as it is admitted, and takes "the lowest id" by id, as the kernel does."""
import heapq, os, types
_p=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','verdicts','model.py')
V=types.ModuleType('verdicts'); V.__file__=_p; exec(compile(open(_p).read(),_p,'exec'),V.__dict__)
J,B=V.J,V.J.B
G,Ev,bits,digest,ALL,ob,oid,root_of=V.G,V.Ev,V.bits,V.digest,V.ALL,V.ob,V.oid,V.root_of
VERSION=1
STATUS=('matched','unmatched','uncertified')
STATE=('unmet','met','refuted','disputed','waived')
QUESTIONS=('status','decision','truth','permits','level','standing','in')
class Refused(Exception):
    def __init__(s,why): super().__init__(why); s.why=why
class Held(Exception):
    def __init__(s,v): super().__init__(v); s.v=v
# ---- bytes
def frozen(x):
    """The one value that stands for a value's bytes: maps as sorted pairs."""
    if isinstance(x,dict): return ('{}',)+tuple(sorted(((frozen(k),frozen(v)) for k,v in x.items()),key=repr))
    if isinstance(x,list): return ('[]',)+tuple(frozen(v) for v in x)
    if isinstance(x,tuple): return ('()',)+tuple(frozen(v) for v in x)
    if isinstance(x,(set,frozenset)): return ('set',)+tuple(sorted((frozen(v) for v in x),key=repr))
    return x
def eid(x): return digest('event',frozen(x))
def ledger_id(entries,kernels): return digest('genesis',frozen(entries),frozen(tuple(kernels)))
def sign(key,i): return digest('sig',key,i)
def is_seat(x): return isinstance(x,tuple) and len(x)==3 and x[0]=='seat'
def ended_ok(v): return isinstance(v,tuple) and len(v)==3 and v[0]=='ended' and isinstance(v[2],tuple) and all(isinstance(p,tuple) and len(p)==2 for p in v[2])
def walk(kind,under,prev,seen,body,f,cv):
    """An event with every id it names mapped by f(x, ref), ref saying whether x is a reference, as the models' refs say.
    A seat names the charter block that made it, which isn't a reference but in a vouch. cv: a verdict on a charter
    proposal, whose at is a reference."""
    seat=lambda x,ref=False: ('seat',x[1] if x[1]==G else f(x[1],ref),x[2]) if is_seat(x) else x
    grant=lambda g,ref: seat(g) if isinstance(g,tuple) else f(g,ref)
    def ended(v,ref): return ('ended',seat(v[1]),tuple((grant(g,ref),h if isinstance(h,tuple) else f(h,ref)) for g,h in v[2])) if ended_ok(v) else v
    def change(c,ref):                                                # ended/ contents name events: references in a proposal's to
        return type(c)((n,ended(a,False),ended(z,ref)) if isinstance(n,str) and n.startswith('ended/') else (n,a,z) for n,a,z in c)
    u=seat(under) if isinstance(under,tuple) else f(under,True)
    pv=None if prev is None else f(prev,True)
    sn=tuple(f(x,True) for x in seen); b=dict(body)
    if kind=='unshare': b['of']=f(b['of'],True); b['honor']={grant(g,True):f(h,True) for g,h in b['honor'].items()}
    elif kind=='ruling': b['target']=f(b['target'],True)
    elif kind=='proposal': b['change']=change(b['change'],True)
    elif kind=='block':
        if b.get('proposal') is not None: b['proposal']=f(b['proposal'],True)
        if b['commons']=='charter' and b['prev']!=G: b['prev']=f(b['prev'],True)
        b['change']=change(b['change'],False)
    elif kind=='evidence':
        if b['p'] is not None: b['p']=f(b['p'],True)
        if b['base']!=G: b['base']=f(b['base'],True)
        b['heads']=tuple((Y,j if j==G else f(j,True)) for Y,j in b['heads'])
    elif kind=='obligation':
        if b['target'] is not None: b['target']=f(b['target'],True)
    elif kind=='vouch': b['seat']=seat(b['seat'],True)
    elif kind=='verdict':
        b['p']=f(b['p'],True)
        if cv and b['at']!=G: b['at']=f(b['at'],True)
    return u,pv,sn,b
def encode(m,n):
    """An admitted event's bytes: what it names, by id, and a claimed time, which the kernel never reads: its index where
    it was first made, as the kernel's tests do, so that two events with the same content are two events."""
    e=m.E[n]; cv=e.kind=='verdict' and m.E[e.body['p']].body['commons']=='charter'
    u,pv,sn,b=walk(e.kind,e.under,e.prev,e.seen,e.body,lambda x,ref: m.ids[x],cv)
    if e.kind=='verdict' and not cv and isinstance(b['at'],int) and not isinstance(b['at'],bool): b['at']='at:%d'%b['at']   # a value, never a block id
    return (m.lid,e.kind,u,e.seq,pv,tuple(sorted(sn)),b,getattr(e,'time',n))
def key_of(entries,pool,u):
    """The key a grant's events are signed with, or None: a seat's from its entry, in genesis or the charter block that
    set it; a share's fixed by its id."""
    if is_seat(u):
        if u[1]==G: v=entries.get('seat/'+u[2])
        else:
            x=pool.get(u[1]); v=None
            if x is not None and x[0][1]=='block' and x[0][6].get('commons')=='charter': v=dict((c[0],c[2]) for c in x[0][6]['change']).get('seat/'+u[2])
        return v[1] if is_seat(v) else None
    return 'k:'+u if isinstance(u,str) else None
def cv_enc(pool,x):
    b=x[6]; p=pool.get(b.get('p')) if x[1]=='verdict' and isinstance(b,dict) else None
    return p is not None and p[0][1]=='proposal' and p[0][6].get('commons')=='charter'
def refs_enc(pool,x):
    out=[]; walk(x[1],x[2],x[4],x[5],x[6],lambda y,ref: out.append(y) if ref else None,cv_enc(pool,x)); return out
def decode(pool,x,idx):
    f=lambda y,ref: idx.get(y,-1) if isinstance(y,str) else -1
    u,pv,sn,b=walk(x[1],x[2],x[4],x[5],x[6],f,cv_enc(pool,x))
    e=Ev(x[1],u,x[3],pv,sn,b); e.time=x[7]; return e
# ---- the model: ids as events are admitted, lowest id by id, and a block's certificate kept with each judgment
def cterms(r):
    if r[0] in('all','any'): return [t for x in r[1:] for t in cterms(x)]
    if r[0]=='changes': return cterms(r[3])
    return [r]+cterms(r[4]) if r[0]=='certified' else []
class Model(V.Model):
    def __init__(s,genesis,evs,impl=None,kernels=(1,2,3)):
        s.lid=ledger_id(genesis,kernels); s.ids={G:s.lid}; s.idx={}; s.wire={}; s.entries=dict(genesis)
        super().__init__(genesis,evs,impl,kernels)
    def admit(s,e):
        t=getattr(e,'time',None)                                          # rebuilt: at the index it was first made at
        if t is not None:
            if not isinstance(t,int) or isinstance(t,bool) or t<len(s.E): return None
            while len(s.E)<t: s.E.append(None); s.reach.append(0)
        n=super().admit(e)
        if n is not None:
            x=encode(s,n); i=eid(x); s.ids[n]=i; s.idx[i]=n
            s.wire[i]=(x,sign(key_of(s.entries,s.wire,x[2]),i))
        return n
    def landed(s,p,R,ch):
        at=s.landed_at(p,R,ch)
        if at is None: return None
        if s.E[p].body['commons']=='charter': c=s.blocks[at]; return (p,c.reach&~(1<<c.at),c.up,None,s.vo(s.seat_of(c.at)))
        r=s.reach[at]&~(1<<at); return (p,r,s.line(r),s.E[at].body['height'],s.vo(s.seat_of(at)))
    def landed_at(s,p,R,ch):
        """The event that carried a proposal out by naming it: its charter block, or of the first matched block on the
        chain whose first reports name it, the one with the lowest id."""
        X=s.E[p].body['commons']
        if X=='charter': return next((c.at for c in s.path(ch)[1:] if s.E[c.at].body['proposal']==p),None)
        if X not in ch.pins: return None
        for h,bid in enumerate(s.chain(R,X,ch)[0][1:],1):
            if s.status(R,X,bid,ch)=='matched':
                js=[j for j in s.reports(bid,h,R,X,ch) if s.E[j].body['proposal']==p]
                if js: return min(js,key=s.ids.__getitem__)
        return None
    def judge(s,p,R,ch=None,below=None,orderer=None,stripped=False):
        ch=ch or s.line(R); out=super().judge(p,R,ch,below,orderer,stripped)
        if not stripped and out.get('certat')!=(R,ch.at,below,orderer):              # in the context it is judged in
            rule=ch.state.get('rule/'+s.E[p].body['commons']); a=set(); b=set()
            if rule is not None and not(s.impl is not None and s.kv(ch) not in s.impl):
                for t in cterms(rule[1]): a|=s.judges(t,p,R,ch,below,orderer,True)[2]; b|=s.judges(t,p,R,ch,below,orderer,False)[2]
            out['cert'],out['certb'],out['certat']=a,b,(R,ch.at,below,orderer)
        return out
# ---- answers: what the kernel computes in a reach, every event by id
def reach(m,xs):
    R=0
    for x in xs: R|=m.reach[x]
    return R
def ids_of(m):
    def I(x):
        if x==G: return m.lid
        if is_seat(x): return ('seat',x[1] if x[1]==G else m.ids[x[1]],x[2])
        return m.ids[x]
    return I
def lacks(m,ch):
    if m.impl is not None and m.kv(ch) not in m.impl: raise Held(m.kv(ch))
def enc(J,I):
    """A judgment: open, open bare, its mark, each obligation (id, state, bare state, mark), and its certificate, with
    rulings and bare."""
    ids=lambda xs: tuple(sorted(I(x) for x in xs))
    st=tuple(sorted((i,STATE.index(a),STATE.index(b),ids(mk)) for i,(a,b,mk,_) in J['states'].items()))
    return (bool(J['open']),bool(J['bare']),ids(J['mark']),st,ids(J.get('cert',())),ids(J.get('certb',())))
def pin_version(m,j,X,ch):
    path=m.path(ch); pin=m.first_pin(X,m.valid[j][0],ch); r=m.reach[j]&~(1<<j); cj=m.line(r)
    left=[c for c in path[path.index(cj)+1:path.index(pin)] if not (c.reach>>j)&1]; ch_=[c for c in left if m.E[c.at].body['change']]
    return m.kv(m.line(r|ch_[-1].reach))
def in_reach(m,R,g):
    if is_seat(g): return g in m.grants and (g[1]==G or (R>>g[1])&1)
    return isinstance(g,int) and g in m.grants and (R>>g)&1
def status_answer(m,R,ch,X,bid,I):
    if X=='charter' or X not in ch.pins or not any(j in m.valid and m.valid[j][0]==bid and m.E[j].body['commons']==X for j in bits(R)): raise Refused('no-subject')
    h=len(m.back(bid))-1; evs=m.reports(bid,h,R,X,ch)
    for j in evs:
        if m.valid[j][2]: lacks(m,m.line(m.reach[j]&~(1<<j)))
    pins=dict(m.pin_judgments(evs,X,h,ch))
    for j,Jp in pins.items():
        if Jp=='held': raise Held(pin_version(m,j,X,ch))
    st=m.status(R,X,bid,ch); reps=[]; bare=[]
    for j in evs:
        p=m.E[j].body['proposal']
        if not m.valid[j][2]: reps.append((I(j),None,None,None)); bare.append(False); continue
        r=m.reach[j]&~(1<<j); Jo=m.judge(p,r,m.line(r),h,m.vo(m.seat_of(j))); Jp=pins.get(j)
        reps.append((I(j),I(p),enc(Jo,I),None if Jp is None else enc(Jp,I)))
        same=m.E[p].body['commons']==X and m.E[p].body['change']==m.E[j].body['change']
        bare.append(same and Jo['bare'] and (Jp is None or Jp['bare']))
    bst='unmatched' if not evs else 'uncertified' if not any(m.valid[j][2] for j in evs) else 'matched' if all(bare) else 'unmatched'
    final=any(X in c.pins and len(m.back(c.pins[X]))>h for c in m.path(ch)[1:])     # its first reports are settled
    on=bid in m.chain(R,X,ch)[0]
    return (STATUS.index(st),STATUS.index(bst),final,on,tuple(sorted(reps)),tuple(sorted(I(x) for x in m.block_marks(R,X,bid,ch))))
def standing(m,R,ch,g):
    """Whether a grant's next event, reaching R, would be full there so far as its grant goes, and what it may do."""
    gr=m.grants[g]; path=gr['path']; mine=[j for j in bits(R) if m.E[j].under==g]
    nxt=max((m.E[j].seq for j in mine),default=-1)+1
    ok=gr['sound'] and (gr['max'] is None or nxt<gr['max']) and ch.live.get(path[0][2])==path[0] and not any(m.cuts(q,R,ch) for q in path) \
        and all(m.full(q,R,ch) for q in path[1:]) and m.branch(g,R,ch) is None
    return (bool(ok),tuple(sorted(gr['acts'])) if gr['sound'] else ())
def answer(m,R,q,I):
    """The answer to a question in R, with the line and the kernel version in force there. Raises Held where a judgment
    needs a version this model lacks, and Refused('no-subject') where the question names nothing in R."""
    ch=m.line(R); k=q[0]; sub=lambda x,kind=None: isinstance(x,int) and x>=0 and (R>>x)&1 and (kind is None or m.E[x].kind==kind)
    if k=='status': res=status_answer(m,R,ch,q[1],q[2],I)
    elif k=='decision':
        p=q[1]
        if not sub(p,'proposal'): raise Refused('no-subject')
        at=m.landed_at(p,R,ch)
        if at is not None: L=m.landed(p,R,ch); lacks(m,L[2]); res=('landed',I(at),enc(m.judge(*L),I))
        else: lacks(m,ch); res=('judged',None,enc(m.judge(p,R,ch,None,None),I))
    elif k=='truth':
        v=q[1]
        if not sub(v,'verdict'): raise Refused('no-subject')
        t=m.true(v)
        if t is None: raise Held(m.kv(m.line(m.reach[v]&~(1<<v))))
        res=bool(t)
    elif k=='permits':
        p,g=q[1],q[2]
        if not sub(p,'proposal') or not in_reach(m,R,g): raise Refused('no-subject')
        lacks(m,ch); X=m.E[p].body['commons']; Jd=None
        if X!='charter' and m.could_report(g,R,ch,X): Jd=enc(m.judge(p,R,ch,len(m.chain(R,X,ch)[0]),m.vo(m.grants[g]['path'][0])),I)
        res=(bool(m.permits(p,R,g)),Jd)
    elif k=='level':
        if not sub(q[1]): raise Refused('no-subject')
        res=m.level(q[1],R,ch)
    elif k=='standing':
        if not in_reach(m,R,q[1]): raise Refused('no-subject')
        res=standing(m,R,ch,q[1])
    elif k=='in': res=bool(sub(q[1]))
    else: raise Refused('malformed')
    return (I(ch.at),m.kv(ch),res)
# ---- making a proof
def question_ids(m,q):
    I=ids_of(m); k=q[0]
    if k=='status': return q
    if k=='permits': return (k,I(q[1]),I(q[2]))
    return (k,I(q[1]))
def prove(m,anchors,q,base=()):
    """The proof of a question in the reach of some events of a ledger: genesis, that reach whole (less what the base's
    reach holds, for a checker that holds it), the question and its answer."""
    R=reach(m,anchors); Bs=reach(m,base); I=ids_of(m)
    evs=sorted((m.wire[m.ids[j]] for j in bits(R&~Bs)),key=lambda w: eid(w[0]))
    P={0:VERSION,1:(dict(m.gen),tuple(m.kernels)),2:tuple(sorted(m.ids[a] for a in anchors)),3:tuple(evs),4:question_ids(m,q),5:answer(m,R,q,I)}
    if base: P[6]=tuple(sorted(m.ids[x] for x in base))
    return P
# ---- checking one
def closure(pool,xs):
    out=set(); todo=list(xs)
    while todo:
        x=todo.pop()
        if x in out: continue
        out.add(x); todo+=[r for r in refs_enc(pool,pool[x][0]) if r not in out]
    return out
def order(pool,S):
    """References first, then the lowest id."""
    deps={i:{r for r in refs_enc(pool,pool[i][0]) if r in S} for i in S}; up={}
    for i,d in deps.items():
        for r in d: up.setdefault(r,[]).append(i)
    ready=[i for i,d in deps.items() if not d]; heapq.heapify(ready); out=[]
    while ready:
        i=heapq.heappop(ready); out.append(i)
        for k in up.get(i,()):
            deps[k].discard(i)
            if not deps[k]: heapq.heappush(ready,k)
    return out
def held_version(m,e):
    """A charter block naming a proposal under a version this model lacks is held, not refused (verdicts section 2)."""
    if m.impl is None or e.kind!='block' or not isinstance(e.body,dict) or e.body.get('commons')!='charter' or e.body.get('proposal') is None: return None
    r=0
    for x in m.refs(e):
        if isinstance(x,int) and 0<=x<len(m.E) and m.E[x] is not None: r|=m.reach[x]
    ch=m.line(r)
    return m.kv(ch) if ch is not None and m.kv(ch) not in m.impl else None
class Checker:
    """Holds a ledger id, the versions it implements, perhaps its line (charter block ids from genesis to one it trusts),
    and every event of every proof it accepted."""
    def __init__(s,ledger,impl=None,line=None,limit=None):
        s.lid=ledger; s.impl=impl; s.line=list(line) if line else None; s.limit=limit; s.store={}; s.cache={}
    def check(s,P):
        try: return s._check(P)
        except Refused as x: return ('refused',x.why)
        except Held as x: return ('held',x.v)
        except (TypeError,ValueError,KeyError,IndexError,AttributeError): return ('refused','malformed')
    def _check(s,P):
        if not isinstance(P,dict) or not {0,1,2,3,4,5}<=set(P)<={0,1,2,3,4,5,6} or P[0]!=VERSION: raise Refused('malformed')   # 1 read
        entries,kernels=P[1]; A,evs,q,ans=P[2],P[3],P[4],P[5]; base=P.get(6,())
        if not A or len(A)>64 or list(A)!=sorted(set(A)) or 6 in P and (not base or list(base)!=sorted(set(base))): raise Refused('malformed')
        lid=ledger_id(entries,kernels)                                                  # 2 genesis is the ledger's, and a ledger
        if lid!=s.lid: raise Refused('other-ledger')
        if not Model(entries,[],s.impl,kernels).fit: raise Refused('not-a-ledger')
        ids=[eid(w[0]) for w in evs]                                                    # 3 events in rising id order, none twice
        if ids!=sorted(set(ids)): raise Refused('not-canonical')
        if s.limit is not None and len(ids)>s.limit: raise Refused('too-large')
        new=dict(zip(ids,evs))
        if any(w[0][0]!=lid for w in evs): raise Refused('other-ledger')                # 4 every event in this ledger
        if any(b not in s.store for b in base): raise Refused('no-base')                # 5 a base it holds
        pool=dict(s.store); pool.update(new)
        if any(r not in pool for i in ids for r in refs_enc(pool,new[i][0])): raise Refused('missing')   # 6 every reference resolves
        if any(a not in pool for a in A): raise Refused('no-anchor')
        S=closure(pool,A)-closure(pool,base)                                            # 7 exactly the reach, less the base's
        if set(ids)-S: raise Refused('extra')
        if S-set(ids): raise Refused('missing')
        m,idx=s.rebuild(entries,kernels,pool,closure(pool,A))                           # 8 every one an event, in its own reach
        R=reach(m,[idx[a] for a in A]); ch=m.line(R)
        if ch is None: raise Refused('two-lines')                                       # 9 one line
        if s.line is not None and m.ids[ch.at] not in s.line:                          # 10 on the checker's line, if it holds one
            T=s.line[-1]; t=G if T==lid else idx.get(T)
            if t is None or t not in {c.at for c in m.path(ch)}: raise Refused('off-line')
        got=answer(m,R,s.question(q,idx),ids_of(m))                                     # 11 the answer, recomputed
        if got!=ans: raise Refused('differs')                                           # 12 the same answer
        s.store.update(new); return ('accepted',got)
    def rebuild(s,entries,kernels,pool,S):
        key=frozenset(S)
        if key in s.cache: return s.cache[key]
        m=Model(entries,[],s.impl,kernels); idx={}
        for i in sorted(S,key=lambda i: (pool[i][0][7],i)):
            x,sg=pool[i]; k=key_of(entries,pool,x[2])
            if k is None or sg!=sign(k,i): raise Refused('not-an-event')
            n=m.admit(decode(pool,x,idx))
            if n is None:
                v=held_version(m,decode(pool,x,idx))
                if v is not None: raise Held(v)
                raise Refused('not-an-event')
            if m.ids[n]!=i: raise Refused('not-an-event')                               # not the one encoding of what it decodes to
            idx[i]=n
        s.cache[key]=(m,idx); return m,idx
    @staticmethod
    def question(q,idx):
        k=q[0]
        def ev(x):
            if not isinstance(x,str) or x not in idx: raise Refused('no-subject')
            return idx[x]
        def gr(x):
            if is_seat(x): return ('seat',x[1] if x[1]==G else ev(x[1]),x[2])
            return ev(x)
        if k=='status': return q if len(q)==3 else ('?',)
        if k=='in': return (k,idx.get(q[1],-1) if isinstance(q[1],str) else -1) if len(q)==2 else ('?',)
        if k=='permits': return (k,ev(q[1]),gr(q[2]))
        if k=='standing': return (k,gr(q[1]))
        if k in('decision','truth','level') and len(q)==2: return (k,ev(q[1]))
        raise Refused('malformed')
