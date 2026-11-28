"""The rules of docs/proofs.md, draft 12: complete proofs, their bytes, and their checker. Built on
research/verdicts/model.py, loaded as it is into a private copy (which loads the judging and blocks models the same way),
so nothing there changes. Some of its rules are taught here, in this copy only, as the bytes have them: a report naming
another commons' proposal is judged nowhere (proofs section 13 proposes it for verdicts section 6); a vouch's seat is no
reference, and a seat whose block isn't here is a value; a manifest's root, on the wire, names events by id, as a trie
of real digests does; content under an ended/ name on another commons than the charter names nothing; and a change's
names rise, as an encoder writes them.

A proof is genesis, the reach of its anchors, whole, as bytes, a question and its answer. Here bytes are Python values:
an event is (ledger id, kind, under, seq, prev, seen, body, claimed time), every event it names given by id, and a
signature. An id is the digest of that value, and a signature the digest of the id with the signer's key, which only its
holder uses: a seat's key is its entry's, a share's is fixed by the share's id. A seat on the wire is one digest of the
charter block that set it (or the ledger id) and its name (formats section 9), which a checker resolves only from genesis
and the charter blocks it has. The claimed time is hashed and never
read: two events alike but for it are two events, as in the bytes. The checker rebuilds a verdicts model from the proof
alone, admitting its events in any order that puts each after what it refers to, and answers the question there. Model
events name each other by index, so the rebuilt model's indices are its own; every id the answer holds is the event's id,
and every root on the wire is taken over ids, so the answer is the same in every order (the sim checks several)."""
import copy, heapq, os, types
_p=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','verdicts','model.py')
V=types.ModuleType('verdicts'); V.__file__=_p; exec(compile(open(_p).read(),_p,'exec'),V.__dict__)
J,B=V.J,V.J.B
G,Ev,bits,digest,ALL,ob,oid,root_of=V.G,V.Ev,V.bits,V.digest,V.ALL,V.ob,V.oid,V.root_of
UNK,UNKLINE=V.UNK,V.UNKLINE
def kb(x): return None if x is UNK else x                                         # a bare value; null: the record can't say
VERSION=1
STATUS=('matched','unmatched','uncertified')
STATE=('unmet','met','refuted','disputed','waived','unknown')
QUESTIONS=('status','decision','truth','permits','level','standing','in')
class Refused(Exception):
    def __init__(s,why,at=None): super().__init__(why); s.why=why; s.at=at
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
def sid(b,name): return digest('seat',b,name)
def walk(kind,under,prev,seen,body,f,cv,g):
    """An event with every id it names mapped by f(x, ref), ref saying whether x is a reference, and every grant or seat
    by g(x, ref). On the wire a grant is one digest, a share's event or a seat. A seat is never a reference: the block
    that set it must be in the event's reach some other way. cv: a verdict on a charter proposal, whose at is a
    reference."""
    def ended(v,ref): return ('ended',g(v[1],False),tuple((g(x,ref),h if isinstance(h,tuple) else f(h,ref)) for x,h in v[2])) if ended_ok(v) else v
    def change(c,ref):                                                # ended/ contents name events: references in a proposal's to
        return type(c)((n,ended(a,False),ended(z,ref)) if isinstance(n,str) and n.startswith('ended/') else (n,a,z) for n,a,z in c)
    u=g(under,True)
    pv=None if prev is None else f(prev,True)
    sn=tuple(f(x,True) for x in seen); b=dict(body)
    if kind=='unshare': b['of']=f(b['of'],True); b['honor']={g(x,True):f(h,True) for x,h in b['honor'].items()}
    elif kind=='ruling': b['target']=f(b['target'],True)
    elif kind=='proposal' and b.get('commons')=='charter': b['change']=change(b['change'],True)   # elsewhere content, a digest on the wire
    elif kind=='block':
        if b['proposal'] is not None: b['proposal']=f(b['proposal'],True)
        if b['commons']=='charter' and b['prev']!=G: b['prev']=f(b['prev'],True)
        b['change']=change(b['change'],False)
    elif kind=='evidence':
        if b['p'] is not None: b['p']=f(b['p'],True)
        if b['base']!=G: b['base']=f(b['base'],True)
        b['heads']=tuple((Y,j if j==G else f(j,True)) for Y,j in b['heads'])
    elif kind=='obligation':
        if b['target'] is not None: b['target']=f(b['target'],True)
    elif kind=='vouch': b['seat']=g(b['seat'],False)
    elif kind=='verdict':
        b['p']=f(b['p'],True)
        if cv and b['at']!=G: b['at']=f(b['at'],True)
    return u,pv,sn,b
def idval(m,name,v):
    """A manifest entry's content with every event it names given by id: an ended/ entry's seat and honor map."""
    if not(isinstance(name,str) and name.startswith('ended/') and ended_ok(v)): return v
    def I(x):
        if is_seat(x): return sid(m.lid if x[1]==G else m.ids.get(x[1],('?',x[1])),x[2])
        return m.ids.get(x,('?',x)) if isinstance(x,int) and not isinstance(x,bool) else x
    return ('ended',I(v[1]),tuple((I(g),I(h)) for g,h in v[2]))
def idroot(m,M): return root_of({n:idval(m,n,v) for n,v in M.items()})
def wire_root(m,n):
    """A charter block's root on the wire: over its charter with events by id, as the bytes' trie is."""
    e=m.E[n]; c=m.blocks.get(n)
    if c is not None: return idroot(m,c.state)
    pv=e.body.get('prev'); st=m.gen if pv==G else m.blocks[pv].state if pv in m.blocks else None
    new=None if st is None else B.Model.apply(st,e.body['change'])
    return idroot(m,new) if new is not None and root_of(new)==e.body['root'] else e.body['root']
def encode(m,n):
    """An event's bytes: what it names, by id, and a claimed time, never read: its index where it was first made, as the
    kernel's tests do, so that two events with the same content are two events."""
    e=m.E[n]; cv=e.kind=='verdict' and m.E[e.body['p']].body['commons']=='charter'
    g=lambda x,ref: sid(m.lid if x[1]==G else m.ids[x[1]],x[2]) if is_seat(x) else m.ids[x] if isinstance(x,int) and not isinstance(x,bool) else x
    u,pv,sn,b=walk(e.kind,e.under,e.prev,e.seen,e.body,lambda x,ref: m.ids[x] if ref or isinstance(x,int) else x,cv,g)   # a seat whose block it lacks keeps its id
    if e.kind=='verdict' and not cv and isinstance(b['at'],int) and not isinstance(b['at'],bool): b['at']='at:%d'%b['at']   # a value, never a block id
    if e.kind=='block' and b['commons']=='charter': b['root']=wire_root(m,n)
    return (m.lid,e.kind,u,e.seq,pv,tuple(sorted(set(sn))),b,n)                       # seen: rising, none twice
def seats_of(entries,lid,pool):
    """The seats a checker can name, by digest: genesis's, and those the charter blocks it has set."""
    out={sid(lid,n[5:]):(G,n[5:]) for n in entries if isinstance(n,str) and n.startswith('seat/')}
    for i,(x,_) in pool.items():
        if isinstance(x,tuple) and len(x)==8 and x[1]=='block' and isinstance(x[6],dict) and x[6].get('commons')=='charter' and isinstance(x[6].get('change'),tuple):
            for c in x[6]['change']:
                if isinstance(c,tuple) and len(c)==3 and isinstance(c[0],str) and c[0].startswith('seat/') and c[2] is not None: out[sid(i,c[0][5:])]=(i,c[0][5:])
    return out
def key_of(entries,pool,u,stab):
    """The key a grant's events are signed with, or None: a seat's from its entry, in genesis or the charter block that
    set it; a share's fixed by its id."""
    if u in stab:
        b,name=stab[u]
        if b==G: v=entries.get('seat/'+name)
        else: v=dict((c[0],c[2]) for c in pool[b][0][6]['change']).get('seat/'+name)
        return v[1] if is_seat(v) else None
    return 'k:'+u if isinstance(u,str) else None
def skey(m,u):
    """The key a model grant signs with: a seat's from its entry, a share's fixed by its id."""
    if is_seat(u):
        v=m.gen.get('seat/'+u[2]) if u[1]==G else dict((c[0],c[2]) for c in m.E[u[1]].body['change']).get('seat/'+u[2])
        return v[1] if is_seat(v) else None
    return 'k:'+m.ids[u]
def cv_enc(pool,x):
    b=x[6]; p=pool.get(b.get('p')) if x[1]=='verdict' and isinstance(b,dict) else None
    return p is not None and p[0][1]=='proposal' and p[0][6].get('commons')=='charter'
def refs_enc(pool,x,stab):
    """What an event's bytes refer to: every id it names as a reference, a grant included unless it is a seat the checker
    can name. A grant that is neither is missing."""
    out=[]; walk(x[1],x[2],x[4],x[5],x[6],lambda y,ref: out.append(y) if ref else None,cv_enc(pool,x),lambda y,ref: out.append(y) if ref and y not in stab else None); return out
# what each kind's body holds, and may
NEEDS={'share':{'acts','may','max','at'},'unshare':{'of','honor'},'proposal':{'commons','change'},'ruling':{'target','say'},
       'evidence':{'ob','result','kind','p','base','heads','slices','unpinned','commons'},'obligation':{'def','target'},
       'vouch':{'seat'},'verdict':{'p','at','rule','kernel','result'},'block':{'commons','change','root','prev','proposal'}}
MAY={'proposal':{'base','obliges'},'ruling':{'ob','reason'}}
def reads_wire(pool,x):
    """Whether bytes decode as an event of a kind the kernel knows: the fields of its kind, every id an id. What they mean
    is admission's (step 8)."""
    if not(isinstance(x,tuple) and len(x)==8): return False
    led,kind,u,seq,prev,seen,b,_=x                                    # the claimed time, x[7], is never read
    if not isinstance(led,str) or kind not in NEEDS or not isinstance(b,dict): return False
    if not isinstance(u,str): return False
    if not isinstance(seq,int) or isinstance(seq,bool) or seq<0 or prev is not None and not isinstance(prev,str): return False
    if not isinstance(seen,tuple) or not all(isinstance(y,str) for y in seen) or list(seen)!=sorted(set(seen)) or len(seen)>64: return False   # rising, none twice, at most 64 (formats section 3)
    need=NEEDS[kind]|(({'pins'} if b.get('commons')=='charter' else {'height','outside'}) if kind=='block' else set())
    if not need<=set(b)<=need|MAY.get(kind,set()): return False
    if kind in('proposal','block') and not rises(b['change']): return False         # formats section 5: names rising
    bad=[]
    def f(y,ref):
        if not is_digest(y): bad.append(y)
        return y
    try: walk(kind,u,prev,seen,b,f,cv_enc(pool,x),f)
    except Exception: return False
    return not bad
def rises(c):
    """A change: entries of three, their names rising as bytes, none twice."""
    try: ns=[n for n,_,_ in c]
    except (TypeError,ValueError): return False
    return isinstance(c,tuple) and all(isinstance(n,str) for n in ns) and all(a<b for a,b in zip(ns,ns[1:]))
def decode(pool,x,idx,stab,m=None):
    """An event from its bytes, in the rebuilt model. A seat resolves from genesis and the charter blocks in the event's own
    reach: what the checker holds beside it never changes what an event is (section 9)."""
    f=lambda y,ref: idx.get(y,-1 if ref else y) if isinstance(y,str) else -1
    own=0
    if m is not None:
        for r in refs_enc(pool,x,stab):
            if r in idx: own|=m.reach[idx[r]]
    def g(y,ref):                                                       # a seat whose block isn't in its reach: its id, a value
        if y in idx: return idx[y]
        if y in stab:
            b,name=stab[y]
            if b==G: return ('seat',G,name)
            if b in idx and (m is None or (own>>idx[b])&1): return ('seat',idx[b],name)
        return y
    u,pv,sn,b=walk(x[1],x[2],x[4],x[5],x[6],f,cv_enc(pool,x),g)
    e=Ev(x[1],u,x[3],pv,sn,b); e.wire=pool[eid(x)]; return e
# ---- the model: ids as events are admitted, lowest id by id, and a block's certificate kept with each judgment
def cterms(r):
    if r[0] in('all','any'): return [t for x in r[1:] for t in cterms(x)]
    if r[0]=='changes': return cterms(r[3])
    return [r]+cterms(r[4]) if r[0]=='certified' else []
class Model(V.Model):
    def __init__(s,genesis,evs,impl=None,kernels=(1,2,3)):
        s.lid=ledger_id(genesis,kernels); s.ids={G:s.lid}; s.idx={}; s.wire={}; s.entries=dict(genesis)
        super().__init__(genesis,evs,impl,kernels)
    def admit_(s,e):
        n=super().admit(e)
        if n is not None:
            w=getattr(e,'wire',None)                                      # rebuilt from bytes: the id is the bytes'
            if w is None: x=encode(s,n); i=eid(x); w=(x,sign(skey(s,e.under),i))
            else: i=eid(w[0])
            s.ids[n]=i; s.idx[i]=n; s.wire[i]=w
        return n
    def admit(s,e):
        """A change's names rise, none twice (formats section 5). An event made here is encoded so, as an encoder must;
        one from bytes that doesn't isn't an event."""
        if e.kind in('proposal','block') and isinstance(e.body,dict) and isinstance(e.body.get('change'),tuple) and getattr(e,'wire',None) is None:
            e.body=dict(e.body,change=tuple(sorted(e.body['change'],key=lambda c: str(c[0]) if isinstance(c,tuple) and c else '')))
        if e.kind in('proposal','block') and isinstance(e.body,dict) and not rises(e.body.get('change')): s.E.append(None); s.reach.append(0); return None
        return s.admit_(e)
    # what a vouch refers to: its seat is no reference, and the block that made it must be in its reach anyway; on another
    # commons than the charter, an ended/ entry is content, which names nothing
    def refs(s,e):
        k=e.body
        if e.kind=='proposal' and isinstance(k,dict) and k.get('commons')!='charter' and isinstance(k.get('change'),tuple):
            e.body=dict(k,change=tuple(c for c in k['change'] if not(isinstance(c,tuple) and c and str(c[0]).startswith('ended/'))))
        try: out=super().refs(e)
        finally: e.body=k
        x=e.body.get('seat') if e.kind=='vouch' and isinstance(e.body,dict) else None
        if is_seat(x) and x[1]!=G and x[1] not in set(e.seen)|{e.prev}|({e.under} if not isinstance(e.under,tuple) else set()): out.discard(x[1])
        return out
    def reads(s,n):
        e=s.E[n]; x=e.body.get('seat') if e.kind=='vouch' else None
        if is_seat(x) and x[1]!=G and not(isinstance(x[1],int) and x[1]>=0 and (s.reach[n]>>x[1])&1): return False
        return super().reads(n)
    # a charter block from bytes: its root names events by id
    def charter_block(s,n):
        e=s.E[n]
        if getattr(e,'wire',None) is not None:                                      # read from the root as on the wire, never from the body
            b=e.body; ch=s.line(s.reach[n]&~(1<<n)); new=None if ch is None else s.apply(ch.state,b['change'])
            b['root']=root_of(new) if new is not None and idroot(s,new)==e.wire[0][6]['root'] else None
        return super().charter_block(n)
    OFF='off the bare chain'
    def mode_call(s,kind,f,p,R,ch,*a):
        """Judging's, and for a truth's judged decision whose verdict's at is a block the bare chain doesn't hold in the
        verdict's own reach, marked OFF in what it adds: its bare half is unknown, since verdicts section 4 reads that
        decision bare only where the block is on the bare chain there."""
        if kind=='full' and a and isinstance(a[-1],tuple) and len(a[-1])>2 and a[-1][2]==s.OFF: return UNK
        return super().mode_call(kind,f,p,R,ch,*a)
    deem=False
    def open(s,p,R,ch=None,below=None):
        if s.deem and s.E[p].body['commons']=='charter': return True           # held_version: only the decision deemed open
        return super().open(p,R,ch,below)
    def rr(s,M,lo,hi,view): return root_of({n:(idval(s,n,d) if view=='full' else True) for n,d in M.items() if J.inr(n,lo,hi)})
    # a report naming another commons' proposal: unmatched, judged nowhere, never held
    def cross(s,j):
        p=s.E[j].body['proposal']
        return p is not None and s.E[p].kind=='proposal' and s.E[p].body['commons']!=s.E[j].body['commons']
    def world_block(s,n):
        v=super().world_block(n)
        if v and n in s.unknown and s.cross(n): s.unknown.discard(n)
        return v
    def pin_judgments(s,evs,X,h,ch,kind='full'): return super().pin_judgments([j for j in evs if not s.cross(j)],X,h,ch,kind)
    def block_marks(s,R,X,b,ch=None,kind='full',every=False):
        ch=ch or s.line(R); h=len(s.back(b))-1; evs=[j for j in s.reports(b,h,R,X,ch) if not s.cross(j)]; out=set()
        marks=lambda J: s.every_mark(J) if every else set(J['mark'])
        for j in evs:
            p=s.E[j].body['proposal']
            if p is None or s.E[p].kind!='proposal': continue
            r=s.reach[j]&~(1<<j); out|=marks(s.rjudge(p,r,s.line(r),h,j,kind))
        for _,Jp in s.pin_judgments(evs,X,h,ch,kind):
            if Jp not in (None,'held'): out|=marks(Jp)
        return out
    def lowest(s,js): return min(js,key=s.ids.__getitem__)                         # the lowest id, as bytes
    def judge(s,p,R,ch=None,below=None,orderer=None,stripped=False,here=False):
        ch=ch or s.line(R); out=super().judge(p,R,ch,below,orderer,stripped,here)
        if s.BARE or stripped: return out
        key=('pcert',p,R,ch.at,below,orderer,here)                                    # in the context it is judged in
        if key not in s.memo:
            rule=ch.state.get('rule/'+s.E[p].body['commons']); a=set(); b=set(); t_=s.twin(ch)
            if rule is not None and s.can_judge(ch):
                for t in cterms(rule[1]): a|=s.judges(t,p,R,ch,below,orderer)[2]
            rb=None if t_ is UNKLINE else t_.state.get('rule/'+s.E[p].body['commons'])   # bare, the rule of the bare line
            if rb is not None and s.can_judge(t_):
                for t in cterms(rb[1]):
                    x=s.bare_certified(t,p,R,ch,below,orderer)
                    if x is UNK: b=None; break                                          # any verdict whose currency bare is UNK (P146)
                    b|=x
            if t_ is UNKLINE: b=None
            s.memo[key]=dict(out,cert=a,certb=b)
        return s.memo[key]
# ---- answers: what the kernel computes in a reach, every event by id
def reach(m,xs):
    R=0
    for x in xs: R|=m.reach[x]
    return R
def ids_of(m):
    def I(x):
        if x==G: return m.lid
        if is_seat(x): return sid(m.lid if x[1]==G else m.ids[x[1]],x[2])
        return m.ids[x]
    return I
def lacks(m,ch):
    """Hold if a judgment in force here needs a version this model lacks, with rulings or on the bare line."""
    lack=sorted(v for v in {m.kv(ch),kvb(m,ch)} if v is not None and m.impl is not None and v not in m.impl)
    if lack: raise Held(lack[0])
def kvb(m,ch):
    """The version in force bare, or None where the bare line is unknown."""
    t=m.twin(ch); return None if t is UNKLINE else m.kv(t)
def enc(J,I):
    """A judgment: open, open bare, its mark, each obligation (id, state, bare state, mark), and its certificate, with
    rulings and bare."""
    ids=lambda xs: tuple(sorted(I(x) for x in xs))
    code=lambda x: None if x is None else 5 if x is UNK else STATE.index(x)    # null: it doesn't bind that way; 5: unknown
    st=tuple(sorted((i,code(a),code(b),ids(mk)) for i,(a,b,mk,_) in J['states'].items()))
    cb=J.get('certb',())
    return (bool(J['open']),kb(J['bare']) if J['bare'] is UNK else bool(J['bare']),ids(J['mark']),st,ids(J.get('cert',())),None if cb is None else ids(cb))
def pin_line(m,j,X,ch):
    """The charter in force in a first report's synced set at its pin: with the last left-out block that changed an entry
    (bare, an entry of the bare charter)."""
    path=m.path(ch); pin=m.first_pin(X,m.valid[j][0],ch); r=m.reach[j]&~(1<<j); cj=m.line(r)
    left=[c for c in path[path.index(cj)+1:path.index(pin)] if not (c.reach>>j)&1]; ch_=[c for c in left if m.cchange(c)]
    return m.line(r|ch_[-1].reach)
def on_commons(m,j,X): return m.valid[j][2] and m.E[m.E[j].body['proposal']].body['commons']==X
def side_versions(m,X,bid,h,R,ch):
    """In the mode m is in, the versions a block's status needs: each first report's, naming a proposal of that commons,
    and each re-judgment's at its pin, under the charter in force there; with rulings, also each one's bare half."""
    evs=m.reports(bid,h,R,X,ch); out=set()
    both=lambda c: {m.kv(c)} if m.BARE else {m.kv(c),kvb(m,c)}-{None}
    for j in evs:
        if on_commons(m,j,X): out|=both(m.line(m.reach[j]&~(1<<j)))
    for j,Jp in m.pin_judgments([j for j in evs if on_commons(m,j,X)],X,h,ch): out|=both(pin_line(m,j,X,ch))
    return out
def hold(m,vs):
    """Hold, naming the lowest version wanted that this model lacks."""
    lack=sorted(v for v in vs if m.impl is not None and v not in m.impl)
    if lack: raise Held(lack[0])
def status_versions(m,X,bid,h,R,ch):
    """The versions a block's status needs, either way: with rulings, each first report's own judgment and each
    re-judgment at its pin, both halves; bare, the bare line's first reports and re-judgments."""
    if m.impl is None: return set()
    if m.twin(ch) is not UNKLINE: return side_versions(m,X,bid,h,R,ch)|m.bare_call(side_versions,m,X,bid,h,R,m.twin(ch))
    P=m.pinned(X,h,m.known(ch)[1])                                                 # bare, only where it was fixed before the line is unknown
    return side_versions(m,X,bid,h,R,ch)|(set() if P is None else m.bare_call(side_versions,m,X,bid,h,P.reach,P))
def need_status(m,X,bid,h,R,ch): hold(m,status_versions(m,X,bid,h,R,ch))
def final_at(m,X,h,ch): return any(X in c.pins and len(m.back(c.pins[X]))>h for c in m.path(ch)[1:])   # its first reports are settled
def status_answer(m,R,ch,X,bid,I):
    if X=='charter' or X not in ch.pins or not any(j in m.valid and m.valid[j][0]==bid and m.E[j].body['commons']==X for j in bits(R)): raise Refused('no-subject')
    h=len(m.back(bid))-1; evs=m.reports(bid,h,R,X,ch); need_status(m,X,bid,h,R,ch)
    pins=dict(m.pin_judgments(evs,X,h,ch))
    st=m.status(R,X,bid,ch); reps=[]
    for j in evs:
        p=m.E[j].body['proposal']
        if not m.valid[j][2]: reps.append((I(j),None,None,None)); continue      # names no proposal
        if not on_commons(m,j,X): reps.append((I(j),I(p),None,None)); continue   # another commons': no judgment
        r=m.reach[j]&~(1<<j); Jo=m.judge(p,r,m.line(r),h,m.vo(m.seat_of(j))); Jp=pins.get(j)
        reps.append((I(j),I(p),enc(Jo,I),None if Jp is None else enc(Jp,I)))
    bst=m.bstatus(R,X,bid,ch)                                                         # as the status, each judgment bare
    on=bid in m.chain(R,X,ch)[0]
    return (STATUS.index(st),None if bst is UNK else STATUS.index(bst),final_at(m,X,h,ch),on,tuple(sorted(reps)),tuple(sorted(I(x) for x in m.block_marks(R,X,bid,ch))))
def chain_needs(m,p,R,ch):
    """In the mode m is in: the blocks on the chain, from the first up to the first matched one naming the proposal, whose
    first reports name it."""
    X=m.E[p].body['commons']; out=[]
    if X=='charter' or X not in ch.pins: return out
    for h,bid in enumerate(m.chain(R,X,ch)[0][1:],1):
        if not any(m.E[j].body['proposal']==p for j in m.reports(bid,h,R,X,ch)): continue
        out.append((h,bid))
        st=m.status(R,X,bid,ch)
        if st=='matched' or st is UNK: break                                             # bare, past it nothing is read
    return out
def chain_versions(m,p,R,ch):
    """The versions finding where a proposal landed needs, either way: the status, both ways, of each block on the chain
    with rulings, and of each on the bare chain by bare statuses, up to the first matched that way whose first reports
    name it."""
    if m.impl is None: return set()
    X=m.E[p].body['commons']; out=set()
    if m.twin(ch) is not UNKLINE: bw=m.bare_call(chain_needs,m,p,R,m.twin(ch))
    else: c_,t_=m.known(ch); bw=[] if m.bare_landed(p,R,ch) is UNK else m.bare_call(chain_needs,m,p,c_.reach,t_)   # bare, a landing fixed before the line is unknown
    for h,bid in chain_needs(m,p,R,ch)+bw: out|=status_versions(m,X,bid,h,R,ch)
    return out
def truth_judgment(m,v,I):
    """The judged decision a verdict states, in its own reach, or None where its at names nothing it could be judged on.
    Bare, where its at names a block the bare chain doesn't hold there, that decision is unknown (verdicts section 4)."""
    b=m.E[v].body; p=b['p']; r=m.reach[v]&~(1<<v); ch=m.line(r); X=m.E[p].body['commons']; below=None
    if X=='charter': ok=b['at']==V.last_change(ch)
    else:
        c=m.chain(r,X,ch)[0] if X in ch.pins else []
        ok=b['at'] in c; below=c.index(b['at'])+1 if ok else None
    if not ok: return None
    if X!='charter' and not m.on_bare_chain(v): return enc(m.jd(p,r,ch,below,False,(None,True,m.OFF)),I)
    return enc(m.judge(p,r,ch,below,None,True),I)
def standing(m,R,ch,g):
    """Whether a grant's next event, reaching R, would be full there so far as its grant goes, and what it may do."""
    gr=m.grants[g]; path=gr['path']; mine=[j for j in bits(R) if m.E[j].under==g]
    nxt=max((m.E[j].seq for j in mine),default=-1)+1
    ok=gr['sound'] and (gr['max'] is None or nxt<gr['max']) and not any(m.cuts(q,R,ch) for q in path) \
        and all(m.full(q,R,ch) for q in path[1:]) and m.branch(g,R,ch) is None and not m.phantom(path[0])
    if m.BARE: return (bool(ok),(),ok)
    return (bool(ok),listed(m,g) if gr['sound'] else (),None if m.twin(ch) is UNKLINE else bool(m.bare_call(lambda: standing(m,R,m.twin(ch),g)[0])))
def listed(m,g):
    """A grant's capabilities as its seat's entry or its share lists them, in that order."""
    if is_seat(g): return tuple((m.gen if g[1]==G else m.blocks[g[1]].state)['seat/'+g[2]][2])
    return tuple(m.E[g].body['acts'])
def in_reach(m,R,g):
    if is_seat(g): return g in m.grants and (g[1]==G or (R>>g[1])&1)
    return isinstance(g,int) and g in m.grants and (R>>g)&1
def answer(m,R,q,I):
    """The answer to a question in R, with the line and the kernel version in force there. Raises Held where a judgment
    needs a version this model lacks, and Refused('no-subject') where the question names nothing in R."""
    ch=m.line(R); k=q[0]; sub=lambda x,kind=None: isinstance(x,int) and x>=0 and (R>>x)&1 and (kind is None or m.E[x].kind==kind)
    if k=='status': res=status_answer(m,R,ch,q[1],q[2],I)
    elif k=='decision':
        p=q[1]
        if not sub(p,'proposal'): raise Refused('no-subject')
        X=m.E[p].body['commons']; vs=chain_versions(m,p,R,ch)
        Lr=m.landed_at(p,R,ch); Lb=m.bare_landed(p,R,ch)                               # with rulings, and by bare statuses
        for ev in (Lr,Lb):                                                             # each side's judgment, both halves
            if ev is UNK or ev=='held': continue                                       # held: the hold below says so
            c_=ch if ev is None else m.ctx_of(p,ev)[2]; vs|={m.kv(c_),kvb(m,c_)}-{None}
        hold(m,vs)
        def side(ev):
            if ev is UNK: return None                                                  # whether it landed bare, the record can't say
            if ev is None: return ('judged',None,False,enc(m.judge(p,R,ch,None,None,False,True),I))
            L=m.ctx_of(p,ev); fin=X=='charter' or final_at(m,X,m.E[ev].body['height'],ch)
            return ('landed',I(ev),fin,enc(m.judge(*L),I))
        res=(side(Lr),side(Lb),() if Lr==Lb else tuple(sorted(I(x) for x in m.landing_marks(p,R,ch))))
    elif k=='truth':
        v=q[1]
        if not sub(v,'verdict'): raise Refused('no-subject')
        t=m.true(v)
        if t is None: raise Held(m.kv(m.line(m.reach[v]&~(1<<v))))
        res=(bool(t),truth_judgment(m,v,I))
    elif k=='permits':
        p,g=q[1],q[2]
        if not sub(p,'proposal') or not in_reach(m,R,g): raise Refused('no-subject')
        lacks(m,ch); X=m.E[p].body['commons']; Jd=None
        if X!='charter' and m.could_report(g,R,ch,X): Jd=enc(m.judge(p,R,ch,len(m.chain(R,X,ch)[0]),m.vo(m.grants[g]['path'][0])),I)
        pb=m.bare_permits(p,R,g); res=(bool(m.permits(p,R,g)),Jd,None if pb is UNK else bool(pb))   # and bare: on the bare line, onto its head
    elif k=='level':
        if not sub(q[1]): raise Refused('no-subject')
        res=(m.level(q[1],R,ch),kb(m.bare_level(q[1],R,ch)))
    elif k=='standing':
        if not in_reach(m,R,q[1]): raise Refused('no-subject')
        res=standing(m,R,ch,q[1])
    else: res=bool(sub(q[1]))                                                        # in
    return (I(ch.at),m.kv(ch),res,kvb(m,ch),tuple(sorted(I(x) for x in m.line_marks(ch))))   # and the line bare: its version, or null, and its marks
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
def closure(pool,xs,stab=frozenset()):
    out=set(); todo=list(xs)
    while todo:
        x=todo.pop()
        if x in out or x not in pool: continue
        out.add(x); todo+=[r for r in refs_enc(pool,pool[x][0],stab) if r not in out]
    return out
def order(pool,S,rng=None,stab=frozenset()):
    """References first; among the events ready, the lowest id, or with rng any of them."""
    deps={i:{r for r in refs_enc(pool,pool[i][0],stab) if r in S} for i in S}; up={}
    for i,d in deps.items():
        for r in d: up.setdefault(r,[]).append(i)
    ready=[i for i,d in deps.items() if not d]; heapq.heapify(ready); out=[]
    while ready:
        i=heapq.heappop(ready) if rng is None else ready.pop(rng.randrange(len(ready)))
        out.append(i)
        for k in up.get(i,()):
            deps[k].discard(i)
            if not deps[k]:
                if rng is None: heapq.heappush(ready,k)
                else: ready.append(k)
    return out
def held_version(m,e):
    """A charter block naming a proposal under a version this model lacks is held, not refused (verdicts section 2), if it
    fails only for want of it: admitted again, its decision deemed open, it is an event. Otherwise it isn't one."""
    if m.impl is None or e.kind!='block' or not isinstance(e.body,dict) or e.body.get('commons')!='charter' or e.body.get('proposal') is None: return None
    r=0
    for x in m.refs(e):
        if isinstance(x,int) and 0<=x<len(m.E) and m.E[x] is not None: r|=m.reach[x]
    ch=m.line(r)
    if ch is None or m.kv(ch) in m.impl: return None
    t=copy.deepcopy(m); t.deem=True; t.E.pop(); t.reach.pop()                         # the copy, before e was tried
    return m.kv(ch) if t.admit(copy.deepcopy(e)) is not None else None
def is_id(x): return isinstance(x,str)
def is_digest(x):
    """A digest of a hash the kernel knows: in the model, 16 hex digits."""
    return isinstance(x,str) and len(x)==16 and all(c in '0123456789abcdef' for c in x)
def is_grant(x): return is_digest(x)                                                 # a share's event or a seat, one digest
def rising(xs): return isinstance(xs,tuple) and all(is_digest(x) for x in xs) and list(xs)==sorted(set(xs))
def qshape(q):
    """A question of one of the seven forms."""
    if not isinstance(q,tuple) or not q or q[0] not in QUESTIONS: return False
    k=q[0]
    if k=='status': return len(q)==3 and is_id(q[1]) and is_digest(q[2])
    if k=='permits': return len(q)==3 and is_digest(q[1]) and is_grant(q[2])
    if k=='standing': return len(q)==2 and is_grant(q[1])
    return len(q)==2 and is_digest(q[1])
class Checker:
    """Holds a ledger id, the versions it implements, perhaps its line (from genesis's id, the charter block ids to one it
    trusts), and every event of every proof it accepted. rng: admit in a random order that puts references first."""
    def __init__(s,ledger,impl=None,line=None,limit=None,rng=None):
        s.lid=ledger; s.impl=impl; s.line=list(line) if line else None; s.limit=limit; s.store={}; s.cache={}; s.rng=rng; s.named=None
    def check(s,P):
        s.named=None
        try: return s._check(P)
        except Refused as x: s.named=x.at; return ('refused',x.why)
        except Held as x: return ('held',x.v)
        except Exception as x: return ('error','%s: %s'%(type(x).__name__,str(x)[:80]))      # a fault in the model, never an outcome
    def _check(s,P):
        if not isinstance(P,dict) or not {0,1,2,3,4,5}<=set(P)<={0,1,2,3,4,5,6} or P[0]!=VERSION: raise Refused('malformed')   # 1 read
        g,A,evs,q,ans=P[1],P[2],P[3],P[4],P[5]; base=P.get(6,())
        if not(isinstance(g,tuple) and len(g)==2 and isinstance(g[0],dict) and isinstance(g[1],tuple)): raise Refused('malformed')
        if not rising(A) or not 1<=len(A)<=64 or 6 in P and (not base or not rising(base)): raise Refused('malformed')
        if not isinstance(evs,tuple) or not all(isinstance(w,tuple) and len(w)==2 and isinstance(w[0],tuple) and is_id(w[1]) for w in evs): raise Refused('malformed')
        if not qshape(q) or not(isinstance(ans,tuple) and len(ans)==5): raise Refused('malformed')
        if s.limit is not None and len(evs)>s.limit: raise Refused('too-large')           # the checker's own
        entries,kernels=g
        try: lid=ledger_id(entries,kernels)                                               # 2 genesis is the ledger's, and a ledger
        except Exception: raise Refused('malformed')
        if lid!=s.lid: raise Refused('other-ledger')
        if not Model(entries,[],s.impl,kernels).fit: raise Refused('not-a-ledger')
        ids=[eid(w[0]) for w in evs]                                                      # 3 events in rising id order, none twice,
        if ids!=sorted(set(ids)): raise Refused('not-canonical')
        new=dict(zip(ids,evs))                                                            #   each one that reads
        unread=[i for i in ids if not reads_wire(new,new[i][0])]
        if unread: raise Refused('not-an-event',unread[0])
        if any(w[0][0]!=lid for w in evs): raise Refused('other-ledger')                  # 4 every event in this ledger
        if any(b not in s.store for b in base): raise Refused('no-base')                  # 5 a base it holds
        pool=dict(s.store) if base else {}; pool.update(new)                              #   what it holds is read only for a delta
        stab=seats_of(entries,lid,pool)                                                   #   a seat it can name is no reference
        if any(r not in pool for i in ids for r in refs_enc(pool,new[i][0],stab)): raise Refused('missing')   # 6 every reference resolves
        if any(a not in pool for a in A): raise Refused('no-anchor')
        S=closure(pool,A,stab)-closure(pool,base,stab)                                    # 7 exactly the reach, less the base's
        if set(ids)-S: raise Refused('extra')
        if S-set(ids): raise Refused('missing')
        m,idx=s.rebuild(entries,kernels,pool,closure(pool,A,stab),stab)                   # 8 every one an event, in its own reach
        R=reach(m,[idx[a] for a in A]); ch=m.line(R)
        if ch is None: raise Refused('two-lines')                                         # 9 one line
        if s.line is not None and m.ids[ch.at] not in s.line:                            # 10 on the checker's line, if it holds one
            T=s.line[-1]; t=G if T==lid else idx.get(T)
            if t is None or t not in {c.at for c in m.path(ch)}: raise Refused('off-line')
        got=answer(m,R,s.question(q,idx,stab),ids_of(m))                                       # 11 the answer, recomputed
        if got!=ans: raise Refused('differs')                                             # 12 the same answer
        for i,w in new.items(): s.store.setdefault(i,w)                                 # a copy it holds stays as it was
        return ('accepted',got)
    def rebuild(s,entries,kernels,pool,S,stab):
        """Admits the reach, each event after what it refers to. Not an event: one that fails in its own reach, and
        whatever cites one. Held: a charter block that fails only for want of a version, and whatever cites one, unchecked.
        Any non-event refuses, naming the lowest id that fails in its own reach; else anything held holds, naming the
        lowest version."""
        key=frozenset(S)
        if s.rng is None and key in s.cache: return s.cache[key]
        m=Model(entries,[],s.impl,kernels); idx={}; st={}; held=set()
        for i in order(pool,S,s.rng,stab):
            x,sg=pool[i]; rs=set(refs_enc(pool,x,stab))
            if any(st[r]!='event' for r in rs): st[i]='not' if any(st[r] in('not','failed') for r in rs) else 'held'; continue
            k=key_of(entries,pool,x[2],stab); st[i]='failed'
            if k is None or sg!=sign(k,i): continue
            e=decode(pool,x,idx,stab,m)
            try: n=m.admit(e)
            except Exception: continue                                                   # a body that doesn't read as its kind
            if n is None:
                v=held_version(m,e)
                if v is not None: st[i]='held'; held.add(v)
                continue
            try: same=encode(m,n)[:7]==x[:7]
            except Exception: same=False
            if not same:                                                                  # not the one encoding of what it decodes to
                m.E[n]=None; m.reach[n]=0; del m.ids[n],m.idx[i],m.wire[i]; continue
            idx[i]=n; st[i]='event'
        failed=sorted(i for i in S if st[i]=='failed')
        if failed: raise Refused('not-an-event',failed[0])
        if held: raise Held(min(held))
        if s.rng is None: s.cache[key]=(m,idx)
        return m,idx
    @staticmethod
    def question(q,idx,stab):
        k=q[0]
        def ev(x):
            if x not in idx: raise Refused('no-subject')
            return idx[x]
        def gr(x):
            if x in idx: return idx[x]
            if x in stab: b,name=stab[x]; return ('seat',G if b==G else ev(b),name)
            raise Refused('no-subject')
        if k=='status': return q
        if k=='in': return (k,idx.get(q[1],-1))
        if k=='permits': return (k,ev(q[1]),gr(q[2]))
        if k=='standing': return (k,gr(q[1]))
        return (k,ev(q[1]))
