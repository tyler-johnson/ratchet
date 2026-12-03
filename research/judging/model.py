"""The rules of docs/judging.md, draft 25, kernel version 3's: obligations, evidence, rulings, counting and the rule language.
A share may list obligations ('obliges', definitions, none standing), and a proposal carries those of every share on its
grant's path that touch its change, from admission (P281 to P289); a share lists them only on a ledger whose genesis
lists 3 or more (kernels, (1,2,3) unless a model says otherwise). A decision
holds every rule on its proposal's span, and a report is judged again at its block's first pin whatever the rule
(P250, P251), and there also with the blocks below read as final; it is matched only if every judgment made of it is
open, so a pin only closes (P265); unknown in its own reach and known closed at its pin, it is unmatched (P257). Built on
research/blocks/model.py, loaded as it is into a private copy, so nothing there changes. Manifests are dicts; names and
seat names are text. A rule is a tuple: ('all',r..) ('any',r..) ('met',) ('count',action,scope,t,apart)
('share',action,scope,num,den,apart) ('by',seat name,action) ('none',action,scope,apart) ('changes',from,to,r).
A scope is a range of seat names, apart a tuple of 'author', 'sponsors' and 'subjects'. An obligation's definition is
a sorted tuple of pairs (see ob), and its id the digest of that. A voice is the seat that began an unbroken run of entries
at one name: a rotation continues it, and counting and voting work on voices.

Bare is one computation: the same rules with every waiver and set-aside left out, everywhere. The model runs it as a mode
(bare_call), with its own memory: rulings are inert, the blocks below are read by their bare statuses, and the charter
line is read bare, each charter block in force bare, read as a checkpoint at its place, or unknown (twin). Evidence that
read nothing a charter ruling changed is read bare on the version its at names on the bare line (bare_at); evidence that
did is unknown bare (unknown_ev), and so is whatever it bears on (bears): a bare value is True, False or UNK, combined by
Kleene's rules, exactly, and a charter block whose bare decision is UNK leaves the bare line unknown from there on
(UNKLINE)."""
import os, sys, types
_p=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','blocks','model.py')
B=types.ModuleType('blocks'); exec(compile(open(_p).read(),_p,'exec'),B.__dict__)
G,Ev,bits,digest,root_of,apply=B.G,B.Ev,B.bits,B.digest,B.root_of,B.Model.apply
if 'ratchet_unknown' not in sys.modules:                                       # one pair for every copy of the models
    _u=types.ModuleType('ratchet_unknown')
    class Unknown:
        """A bare value the record can't say. Neither true nor false: reading it as either is a fault in the model."""
        __slots__=('name',)
        def __init__(s,name): s.name=name
        def __bool__(s): raise TypeError('%s is neither true nor false'%s.name)
        def __repr__(s): return s.name
    _u.Unknown=Unknown; _u.UNK=Unknown('unknown'); _u.UNKLINE=Unknown('an unknown line'); sys.modules['ratchet_unknown']=_u
UNK=sys.modules['ratchet_unknown'].UNK                                          # a bare result, state, status or level
UNKLINE=sys.modules['ratchet_unknown'].UNKLINE                                  # the bare charter at and after a block whose bare decision is UNK
UNKNM=object()                                                                  # from state() only: UNK, and a known fail is current, so not met
def AND(xs):
    """Kleene's and: False if any is, else UNK if any is, else True. Evaluated in order, and stops at the first False."""
    u=False
    for x in xs:
        if x is UNK: u=True
        elif not x: return False
    return UNK if u else True
def OR(xs):
    u=False
    for x in xs:
        if x is UNK: u=True
        elif x: return True
    return UNK if u else False
def NOT(x): return UNK if x is UNK else not x
def ISM(st): return UNK if st is UNK else st=='matched'
ALL=('',None); SPECIAL=('waive','set-aside'); FLAGS={'author','sponsors','subjects'}
def inr(n,lo,hi): return lo<=n and (hi is None or n<hi)
def rng_ok(lo,hi): return isinstance(lo,str) and (hi is None or isinstance(hi,str) and lo<hi)
def ob(commons,lo='',hi=None,kinds=('test',),scope=ALL,t=1,apart=(),reads=(),floor=(),standing=False,q=''):
    return tuple(sorted(dict(commons=commons,lo=lo,hi=hi,kinds=tuple(kinds),scope=scope,t=t,apart=tuple(apart),reads=tuple(reads),floor=tuple(floor),standing=standing,q=q).items()))
def D(d): return dict(d)
def oid(d): return digest('ob',d)
def ob_ok(d):
    try: x=D(d)
    except Exception: return False
    return set(x)=={'commons','lo','hi','kinds','scope','t','apart','reads','floor','standing','q'} and ob(**x)==d and rng_ok(x['lo'],x['hi']) and rng_ok(*x['scope']) \
        and len(x['kinds'])>0 and isinstance(x['t'],int) and x['t']>=1 and set(x['apart'])<=FLAGS and all(len(f)==4 and (f[0] is None or f[0] in x['reads']) and rng_ok(f[1],f[2]) and f[3] in('full','names') for f in x['floor'])
def rule_ok(r,d=0):
    if not isinstance(r,tuple) or not r or d>7: return False                    # at most 8 deep, the outer term being 1
    op,a=r[0],r[1:]
    if op in('all','any'): return len(a)>0 and all(rule_ok(x,d+1) for x in a)
    if op=='met': return a==()
    if op=='changes': return len(a)==3 and rng_ok(a[0],a[1]) and rule_ok(a[2],d+1)
    if op=='by': return len(a)==2 and all(isinstance(x,str) for x in a) and a[1] not in SPECIAL
    if op not in('count','share','none') or not(isinstance(a[0],str) and a[0] not in SPECIAL and (a[1]=='subjects' or isinstance(a[1],tuple) and len(a[1])==2 and rng_ok(*a[1])) and set(a[-1])<=FLAGS): return False
    if op=='none': return len(a)==3
    if op=='count': return len(a)==4 and isinstance(a[2],int) and a[2]>=1
    return len(a)==5 and isinstance(a[2],int) and isinstance(a[3],int) and 1<=a[2]<=a[3]
LOCKED=('seat/','root/','ended/','commons/','oblige/'); EXACT=('rule/charter','sealed')
def free(lo,hi):
    """The first name in [lo,hi) whose change alone adoption can't refuse, or None."""
    rs=[(p,p[:-1]+chr(ord(p[-1])+1)) for p in LOCKED]+[(n,n+'\0') for n in EXACT]; x=lo
    while True:
        y=x
        for a,b in rs:
            if a<=x<b: x=b
        if y==x: return x if hi is None or x<hi else None
def nones(r,nm):
    """For a single name, the (seats, apart) each action is forbidden from by the none terms that bind it."""
    if r[0] in('all','any'): out={}; [out.setdefault(k,[]).extend(v) for x in r[1:] for k,v in nones(x,nm).items()]; return out
    if r[0]=='changes': return nones(r[3],nm) if inr(nm,r[1],r[2]) else {}
    return {r[1]:[(r[2],r[3])]} if r[0]=='none' else {}
def counted(r):
    """The actions a rule counts toward opening."""
    if r[0] in('all','any'): return set().union(*map(counted,r[1:]))
    if r[0]=='changes': return counted(r[3])
    return {r[2]} if r[0]=='by' else {r[1]} if r[0] in('count','share') else set()
def shape(new,old):
    """What a charter must be to be adopted, but for whether its rule could open, which needs the sponsorship graph."""
    acts={}
    for n,v in new.items():
        if n.startswith('seat/'):
            if not(isinstance(v,tuple) and len(v)==3 and v[0]=='seat'): return False
            acts[n[5:]]=set(v[2])
        if n.startswith('commons/') and v!=('commons',): return False
        if n.startswith('rule/') and not(isinstance(v,tuple) and len(v)==2 and v[0]=='rule' and rule_ok(v[1])): return False
        if n.startswith('ended/') and not(isinstance(v,tuple) and len(v)==3 and v[0]=='ended' and isinstance(v[2],tuple)): return False
        if n.startswith(('root/','lifted/')) and v!=(n.split('/')[0],): return False
        if n.startswith('oblige/') and not(isinstance(v,tuple) and len(v)==2 and v[0]=='oblige' and ob_ok(v[1])): return False
    if any(n.startswith('commons/') and n not in new for n in old): return False
    if any(n.startswith('root/') and 'seat/'+n[5:] not in new for n in new): return False        # a root/ entry names a live seat
    if any(n.startswith('oblige/') and not set(D(v[1])['reads'])<={k[8:] for k in new if k.startswith('commons/')}|{'charter'} for n,v in new.items()): return False
    if 'sealed' in old: return all(n.startswith('ended/') or new.get(n)==old.get(n) for n in set(new)|set(old))
    if 'sealed' in new: return True
    return 'rule/charter' in new and sum('order' in x for x in acts.values())>=1 and sum('propose' in x for x in acts.values())>=1
B.adoptable=shape
def fits(M,F,lo='',hi=None,view='full'):
    """Whether manifest M agrees, in a range, with what a proposed version in doubt fixes: F, each name its change sets
    with the content it sets, None where it removes the name (A269)."""
    return all((M.get(n)==t if view=='full' else (n in M)==(t is not None)) for n,t in F.items() if inr(n,lo,hi))
def agrees(of,lo,hi,view,A,dA,FA,V,dV,FV,get,rr):
    """Whether a slice is the same on two versions, each side's parts in doubt (dA, dV) matching anything but, for a
    proposed version in doubt, what its change fixes (FA, FV). The model only ever puts one side in doubt: it compares
    evidence unknown bare with a version judged, or with a pass's version, and neither of those is in doubt (bears,
    silences). Both sides in doubt (the a and b branch) is reached only by oracle.py, whose worlds can hold two pieces of
    evidence made on loose versions; a kernel needs no such branch (P139)."""
    a=of in dA; b=of in dV
    if not a and not b:
        MA,MV=get(A,of),get(V,of); return MA is not None and MV is not None and rr(MA,lo,hi,view)==rr(MV,lo,hi,view)
    if of is not None: return True
    if a and b: return all((FV[n]==t if view=='full' else (FV[n] is None)==(t is None)) for n,t in FA.items() if n in FV and inr(n,lo,hi))
    return fits(V[1],FA,lo,hi,view) if a else fits(A[1],FV,lo,hi,view)
def covered(sl,floor):
    """Whether slices cover every slice of a floor, together."""
    for of,lo,hi,v in floor:
        at=lo
        for a,b in sorted(((a,b) for o,a,b,w in sl if o==of and (w=='full' or v=='names')),key=lambda x:x[0]):
            if at is None or a>at: break
            at=None if b is None else max(at,b)
        if not(at is None or hi is not None and at>=hi): return False
    return True
def count(E,roots,S,gone=frozenset()):
    """The largest number of sponsorship paths from roots to S that share no seat: a flow with each seat split in two."""
    S=set(S)-gone; nodes=({x for e in E for x in e}|set(roots)|S)-gone; cap={}; adj={}
    def add(a,b,c): cap[a,b]=cap.get((a,b),0)+c; cap.setdefault((b,a),0); adj.setdefault(a,set()).add(b); adj.setdefault(b,set()).add(a)
    for v in nodes: add(('i',v),('o',v),1)
    for a,b in E:
        if a in nodes and b in nodes and a!=b: add(('o',a),('i',b),1)
    for r in set(roots)-gone: add('s',('i',r),1)
    for v in S: add(('o',v),'t',1)
    f=0
    while True:
        par={'s':None}; q=['s']
        for u in q:
            for w in sorted(adj.get(u,()),key=repr):
                if cap[u,w]>0 and w not in par: par[w]=u; q.append(w)
        if 't' not in par: return f
        v='t'
        while par[v] is not None: cap[par[v],v]-=1; cap[v,par[v]]+=1; v=par[v]
        f+=1
def need(e):
    """The action an event needs."""
    k,b=e.kind,e.body
    if k=='ruling': return b['say'] if b['say'] in SPECIAL else 'rule'
    if k=='evidence': return 'evidence/'+b['kind']
    return {'proposal':'propose','block':'order','obligation':'oblige','vouch':'vouch'}[k]
PENDING=object()                                                                    # a charter block whose twin is being found
class BareValid:
    """The valid reports of the bare line, each judged in its own reach the first time it is asked, in index order."""
    def __init__(s,m): s.m=m; s.d={}; s.upto=0; s.busy=set()
    def _get(s,j):
        m=s.m
        if not(isinstance(j,int) and not isinstance(j,bool) and 0<=j<len(m.E)) or m.E[j] is None or j in s.busy: return None
        if j in s.d: return s.d[j]
        while s.upto<j:                                                               # earlier ones first: no deep recursion
            k=s.upto; s.upto+=1
            if k not in s.d and k!=m.admitting and m.E[k] is not None: s.d[k]=s._one(k)
        v=s._one(j)
        if j!=m.admitting: s.d[j]=v
        return v
    def _one(s,j):
        s.busy.add(j)                                                                 # as at admission: not yet valid itself
        try: return s.m.bare_report(j)
        finally: s.busy.discard(j)
    def __contains__(s,j): return s._get(j) is not None
    def __getitem__(s,j):
        v=s._get(j)
        if v is None: raise KeyError(j)
        return v
    def get(s,j,d=None):
        v=s._get(j); return d if v is None else v
class Model(B.Model):
    BARE=False; HALF=False; inert=False; muted=frozenset(); admitting=None      # inert, muted: for oracle.py, rulings that do nothing
    kernels=(1,2,3)                                                             # genesis's list: a share's list reads only where it holds 3 or more
    def __init__(s,genesis,evs,kernels=None):
        if kernels is not None: s.kernels=tuple(kernels)
        s.ats={}; s.voices={}; s.fit=True; s.bmemo={}; s.hmemo={}; s.bvoices={}; s.twins={}; s.bats={}; s.bv=BareValid(s); s.hv=BareValid(s); s._ruled=None; s._rvalid=None; s.clmemo={}
        super().__init__(genesis,[])
        s.fit=shape(s.gen,{}) and not any(n.startswith('ended/') for n in s.gen) and ('sealed' in s.gen or s.could_open(s.root,0))   # as a charter block with nothing before
        for e in evs: s.admit(e)
    def vo(s,x):
        if not s.BARE or s.HALF: return s.voices.get(x,x)
        if x in s.bvoices: return s.bvoices[x]
        return s.voices.get(x,x) if s.made_bare(x,True) else x
    # ---- bare: one computation, the charter line included (section 4)
    def _save(s): return (s.BARE,s.HALF,s.memo,s.valid,s._ruled,s._rvalid)
    def _restore(s,st): s.BARE,s.HALF,s.memo,s.valid,s._ruled,s._rvalid=st[:6]
    def bare_call(s,f,*a):
        """f with every waiver and set-aside left out, everywhere: in bare mode, with bare memory, bare reports and the
        charter line read bare."""
        if s.BARE: return f(*a)
        st=s._save(); s._ruled,s._rvalid=s.memo,s.valid; s.BARE=True; s.memo=s.bmemo; s.valid=s.bv; s._enter(st)
        try: return f(*a)
        finally: s._restore(st)
    def half_call(s,f,*a):
        """f with every waiver and set-aside left out but the charter line as it is: what draft 7 called bare. Marks are
        found against it, and where the line differs bare, the line's marks are added."""
        if s.BARE: return f(*a)
        st=s._save(); s._ruled,s._rvalid=s.memo,s.valid; s.BARE=s.HALF=True; s.memo=s.hmemo; s.valid=s.hv; s._enter(st)
        try: return f(*a)
        finally: s._restore(st)
    def mode_call(s,kind,f,p,R,ch,*a):
        """f bare (kind full: on the bare line) or with the line as it is (kind half). Where the bare line is unknown, so is
        anything read on it: UNK."""
        if kind!='full': return s.half_call(f,p,R,ch,*a)
        t=s.twin(ch)
        return UNK if t is UNKLINE else s.bare_call(f,p,R,t,*a)
    def ruled_call(s,f,*a):
        if not s.BARE: return f(*a)
        st=s._save(); s.BARE=s.HALF=False; s.memo=s._ruled; s.valid=s._rvalid; s._leave(st)
        try: return f(*a)
        finally: s._restore(st)
    def _enter(s,st): pass
    def _leave(s,st): pass
    def line(s,R):
        if not s.BARE or s.HALF: return super().line(R)
        keep=s.memo; s.memo=s._ruled
        try: c=super().line(R)
        finally: s.memo=keep
        return None if c is None else s.twin(c)
    def twin(s,c):
        """A charter block as the bare line has it: the block itself where it and every block before it is in force bare;
        otherwise one at its place, with its reach and pins, holding the bare charter; or UNKLINE, at and after a block
        whose bare decision is UNK."""
        if c is None or c.up is None or c is UNKLINE: return c
        t=s.twins.get(c.at)
        if t is None:
            s.twins[c.at]=PENDING
            try: t=s.bare_call(s._twin,c)
            finally: s.twins.pop(c.at,None)
            s.twins[c.at]=t
        return t
    def _twin(s,c):
        up=s.twin(c.up); n=c.at; b=s.E[n].body
        if up is UNKLINE: return UNKLINE                                             # unknown from the first block that is
        if up is c.up:                                                               # the line so far as it is: in force iff open bare
            o=s.block_open(n,c.reach&~(1<<n),up) if b['change'] else True
            if o is UNK: return UNKLINE
            if o: return c
        t=s.bare_block(n,up,c) if b['change'] else None
        if t is UNKLINE: return t
        t=t if t is not None else s.checkpoint(c,up,not b['change'])
        t.pins={X:v for X,v in c.pins.items() if 'commons/'+X in t.state}               # its pins stand, of the commons the bare charter has
        return t
    def block_open(s,n,r,up): return s.open(s.E[n].body['proposal'],r,up)
    def checkpoint(s,c,up,inforce):
        """A charter block that isn't in force bare, read as a checkpoint: its place, reach and pins, and the charter before."""
        t=B.Charter(); t.at=c.at; t.up=up; t.height=c.height; t.state=up.state; t.live=dict(up.live); t.pins=c.pins; t.reach=c.reach
        t.ends={}; t.named=[]; t.sponsors={}; t.change=False; t.inforce=inforce; t.real=c; return t
    def bare_block(s,n,up,c):
        """In force bare: with the line before it read bare, it would be a charter block, all but its root, prev and pins,
        which stand: its maker's grant, its decision, its change, its ended/ entries and adoption. Else None."""
        e=s.E[n]; b=e.body; r=c.reach&~(1<<n); path=s.grants[e.under]['path']
        if not e.covered or s.phantom(path[0]) or s.dropped(n,s.reach[n],up) or any(s.grants[g]['at'] is not None for g in path[1:]): return None
        o=s.block_open(n,r,up)                                                       # UNK: unknown, unless something else refuses it
        if o is not UNK and not o: return None
        new=s.apply(up.state,b['change'])
        if new is None or not B.adoptable(new,up.state): return None
        t=s.checkpoint(c,up,True); t.state=new; t.change=True
        for name,_,to in b['change']:
            if name.startswith('seat/') and name[5:] in t.live: t.ends[t.live.pop(name[5:])]=None
        gone=set(t.ends)|{g for x in s.path(up) for g in getattr(x,'ends',())}
        for name,_,to in b['change']:
            if name.startswith('ended/') and to is not None:
                if not s.reads_ended(to) or to[1] not in gone or to[1][2]!=name[6:]: return None
                t.named.append((to[1],dict(to[2])))
        p=b['proposal']; Y=set().union(set(),*[s.yes(p,r,up,a) for a in counted(up.state['rule/charter'][1])]); rot={}
        for name,frm,to in b['change']:
            if not name.startswith('seat/') or to is None: continue
            ref=('seat',n,name[5:]); s.seat(n,name[5:],to,t)
            if frm is not None and name[5:] in up.live: rot[ref]=s.vo(up.live[name[5:]])
            else: t.sponsors[ref]=frozenset(Y)
        s.bvoices.update(rot)
        ok='sealed' in new or s.could_open(t,r)
        if not ok or o is UNK:
            for k in rot: s.bvoices.pop(k,None)
            return UNKLINE if ok else None                                           # its decision UNK, all else holding: unknown
        return t
    def made_bare(s,g,voice=False):
        """Whether a seat exists bare: genesis's, or one a charter block in force bare set."""
        if not(isinstance(g,tuple) and len(g)==3) or g[1]==G or g[1] not in s.blocks: return True
        if s.twins.get(g[1]) is PENDING: return not voice                               # its own adoption, judged: each seat its own voice
        t=s.twin(s.blocks[g[1]])
        if t is UNKLINE: return False                                                   # never read in a reach whose line is known
        return t is s.blocks[g[1]] if voice else t is s.blocks[g[1]] or t.change
    def phantom(s,g):
        """Bare, a seat that only a ruling's charter block set has no grant: its events, and its shares', count for nothing."""
        return s.BARE and not s.HALF and not s.made_bare(g)
    def _full(s,i,R,ch,weak):
        if s.BARE and s.phantom(s.grants[s.E[i].under]['path'][0]): return False
        return super()._full(i,R,ch,weak)
    def _level(s,i,R,ch):
        if s.BARE and s.phantom(s.grants[s.E[i].under]['path'][0]): return 0
        return super()._level(i,R,ch)
    def bare_report(s,n):
        """Bare, whether a report is valid, and matched: as at admission, on the bare line."""
        e=s.E[n]
        if e.kind!='block' or not isinstance(e.body,dict) or e.body.get('commons')=='charter': return None
        if not s.HALF and s.ruled_call(s.line,s.reach[n]&~(1<<n)) is not None and s.twin(s.ruled_call(s.line,s.reach[n]&~(1<<n))) is UNKLINE: return None   # never read where the line is known; half mode never reads the bare line
        keep=s.memo,s.forced; s.memo,s.forced={},{}                                     # judged with itself left out, in its own reach
        try: v=s.bare_call(s.world_block,n)                                            # alone: never with a pin's forced reading (P265)
        finally: s.memo,s.forced=keep
        if v: s.body.setdefault(v[0],e.body)
        return v or None
    def cprop(s,c):
        """The proposal a charter block on this line carried out: none bare, where it isn't in force bare."""
        return s.E[c.at].body['proposal'] if getattr(c,'inforce',True) else None
    def cchange(s,c): return s.E[c.at].body['change'] if getattr(c,'inforce',True) else ()
    def inforce(s,c):
        """Whether a charter block is in force bare: True, False or UNK."""
        t=s.twin(c); return UNK if t is UNKLINE else t.inforce
    def line_marks(s,ch):
        """The charter line's marks: the closure of every charter block on it that isn't known to be in force bare, its own
        judgment's: everything that decides whether it is a charter block (P152)."""
        if s.BARE or s.twin(ch) is ch: return set()
        key=('lm',ch.at)
        if key not in s.memo:
            out=set()
            for c in s.path(ch)[1:]:
                p=s.E[c.at].body['proposal']
                if p is not None and s.inforce(c) is not True: out|=s.closure(s.judge_at(s.ctx_of(p,c.at),()))
            s.memo[key]=out
        return s.memo[key]
    def line_cl(s,ch):
        """The closure of every charter block on the line, in force bare or not (P152): each one's decision, judged in its
        reach without itself, its maker apart, gives what it would name were it to differ. Two rulings can cancel in such a
        decision, the same both ways, and either alone decides whether the block is one, and so the charter after it."""
        if s.BARE or ch is None or ch.up is None: return frozenset()
        key=('lc',ch.at); M=s.clm()
        if key not in M:
            out=set(s.line_cl(ch.up)); p=s.E[ch.at].body['proposal']
            if p is not None: out|=s.closure(s.judge_at(s.ctx_of(p,ch.at),()))
            M[key]=frozenset(out)
        return M[key]
    # ---- what is an event
    def covers(s,g,e):
        if e.kind in('share','unshare'): return super().covers(g,e)
        return g['sound'] and (g['max'] is None or e.seq<g['max']) and need(e) in g['acts']
    def could(s,w,i):
        e=s.E[i]
        if e.kind in('share','unshare'): return super().could(w,i)
        ob_=e.body['ob'] if e.kind=='evidence' or e.kind=='ruling' and e.body['say']=='waive' else None
        return s.within(w) and need(e) in s.grants[s.E[w].under]['acts'] and (ob_ is None or s.defined(ob_,s.reach[w]))   # a citer must know the obligation
    def defined(s,i,R):
        """Whether a reach holds a definition with that id: a charter entry on its line, a proposal's list, or an obligation event."""
        if any(n.startswith('oblige/') and oid(v[1])==i for c in s.path(s.line(R)) for n,v in c.state.items()): return True
        return any(s.E[j].kind in('proposal','share') and any(oid(d)==i for d in s.E[j].body.get('obliges',())) or s.E[j].kind=='obligation' and oid(s.E[j].body['def'])==i for j in bits(R))
    def refs(s,e):
        out=super().refs(e); b=e.body; k=e.kind
        if k=='evidence': out|={x for x in (b['p'],b['base'])+tuple(j for _,j in b['heads']) if x is not None and x!=G}
        if k=='obligation' and b['target'] is not None: out.add(b['target'])
        if k=='vouch' and isinstance(b['seat'],tuple) and len(b['seat'])==3 and b['seat'][1]!=G: out.add(b['seat'][1])
        return out
    def admit(s,e):
        if not s.fit: s.E.append(None); s.reach.append(0); return None              # no event stands on a genesis that can't be adopted
        s.admitting=len(s.E)
        try:
            n=super().admit(e)
            if n is not None and not s.reads(n): s.E[n]=None; s.reach[n]=0; s.grants.pop(n,None); return None
            return n
        finally: s.bv.d.pop(s.admitting,None); s.admitting=None
    def reads(s,n):
        e=s.E[n]; b=e.body; k=e.kind
        if k=='proposal': return all(ob_ok(d) for d in b.get('obliges',())) and (b['commons']=='charter' or isinstance(b.get('base'),str))
        if k=='share':                                                       # a list of definitions, none standing, on a ledger that may name 3
            if 'obliges' not in b: return True
            return bool(b['obliges']) and max(s.kernels)>=3 and all(ob_ok(d) and not D(d)['standing'] for d in b['obliges'])
        if k=='obligation':
            if not ob_ok(b['def']) or D(b['def'])['commons']=='charter': return False     # nothing a key adds binds the charter
            return s.E[b['target']].kind=='proposal' and not D(b['def'])['standing'] if b['target'] is not None else D(b['def'])['standing']
        if k=='vouch': return isinstance(b['seat'],tuple) and b['seat'] in s.grants
        if k=='ruling':
            t=s.E[b['target']]
            if b['say']=='waive': return t.kind=='proposal' and isinstance(b.get('ob'),str)
            if b['say']=='set-aside': return t.kind=='evidence' or t.kind=='ruling' and t.body['say'] not in SPECIAL
            return t.kind=='proposal'
        if k=='evidence': return b['result'] in('pass','fail','unable') and isinstance(b['kind'],str) and s.at_of(n) is not None
        return True
    def mani(s,j,X):
        """The manifest a base names: a charter block or a valid block event of that commons, or genesis."""
        if X=='charter': return s.gen if j==G else s.blocks[j].state if j in s.blocks else None
        return {} if j==G else s.manifest(s.valid[j][0]) if j in s.valid and s.E[j].body['commons']==X else None
    @staticmethod
    def get(V,of): return V[1] if of is None else V[2].get(of)
    @staticmethod
    def rr(M,lo,hi,view): return root_of({n:(d if view=='full' else True) for n,d in M.items() if inr(n,lo,hi)})
    def derive_at(s,n,mani):
        """The version evidence's at names, (commons, proposed, {commons: current}), each block read by mani; None if there
        is none."""
        b=s.E[n].body; p=b['p']
        if p is not None and s.E[p].kind!='proposal': return None
        X=s.E[p].body['commons'] if p is not None else b.get('commons')
        M=mani(b['base'],X)
        if M is None: return None
        prop=apply(M,s.E[p].body['change']) if p is not None else M
        if prop is None: return None
        cur={X:M}
        for Y,j in b['heads']:
            if Y in cur or mani(j,Y) is None: return None
            cur[Y]=mani(j,Y)
        return (X,prop,cur)
    def at_of(s,n):
        """The version evidence was made on, (commons, proposed, {commons: current}), or None if it is malformed."""
        V=s.derive_at(n,s.mani)
        if V is None: return None
        for of,lo,hi,view,root in s.E[n].body['slices']:
            if view not in('full','names') or not rng_ok(lo,hi) or s.get(V,of) is None or s.rr(s.get(V,of),lo,hi,view)!=root: return None
        s.ats[n]=V; return V
    def at(s,j):
        """The version evidence was made on. Bare, evidence known bare is read on the version its at names on the bare
        line (bare_at): nothing it is judged by differs there, so it says what it said. Evidence unknown bare is never read
        so: its version as made is read only to say what it could bear on (bears)."""
        if s.BARE and not s.HALF: return s.bare_at(j)
        return s.ats[j]
    def bare_mani(s,n,j,X):
        """The manifest a base or head of evidence n names, on the bare line: a charter block as its twin holds it, a block
        of another commons as it is where that block is one bare (block_bare); None where there is none."""
        if X=='charter':
            if j==G: return s.gen
            t=s.twin(s.blocks[j]) if j in s.blocks else None
            return None if t is None or t is UNKLINE else t.state
        if j==G: return {}
        e=s.E[j]
        return s.manifest(B.block_id(e.body)) if e.kind=='block' and e.body['commons']==X and s.block_bare(n,X,j) else None
    def bare_at(s,j):
        """The version evidence's at names on the bare line, or None if there is none."""
        key=('bat',j)
        if key not in s.memo: s.memo[key]=s.derive_at(j,lambda k,X: s.bare_mani(j,k,X))
        return s.memo[key]
    def block_bare(s,j,Y,k):
        """Bare, whether a block of a commons other than the charter that evidence's at names is one. The at names a block
        event; the block is the block it reports, by its id: one bare where, in the evidence's own reach, it is on the bare
        chain (none is where the bare line there is unknown), or a report of it is valid bare. Genesis is one unless the
        charter in force in the evidence's own reach has that commons with rulings and not bare, or the bare line there is
        unknown."""
        if k!=G:
            key=('bb',j,Y,k)
            if key not in s.memo:
                bid=B.block_id(s.E[k].body); R=s.reach[j]; t=s.line(R)
                on=t is not None and t is not UNKLINE and bid in s.chain(R,Y,t)[0]
                s.memo[key]=on or any(s.E[i] is not None and s.E[i].kind=='block' and s.E[i].body.get('commons')==Y and B.block_id(s.E[i].body)==bid and i in s.valid for i in bits(R))
            return s.memo[key]
        c=s.ruled_call(s.line,s.reach[j]); t=s.twin(c)
        return t is not UNKLINE and ('commons/'+Y in t.state or 'commons/'+Y not in c.state)
    def differs(s,j,view):
        """The names whose entries a charter block, or genesis, holds otherwise bare: for a names view, the names one holds
        and the other doesn't."""
        if j==G: return set()
        c=s.blocks[j]; t=s.twin(c)
        if t is UNKLINE: return None
        A,Bm=c.state,t.state
        if view=='names': return set(A)^set(Bm)
        return {n for n in set(A)|set(Bm) if A.get(n)!=Bm.get(n)}
    def unknown_ev(s,j,d):
        """Bare, whether evidence read what a charter ruling changed, so the record can't say what it would have been: its
        at names no version on the bare line (a block of another commons it names isn't one bare, or its change doesn't
        apply to its base there), or a slice it is judged by of the charter block its at names holds, in its range, a name
        that block holds otherwise bare. Only in bare mode on the bare line; never at a version made before the line
        differs bare, since nothing there differs."""
        if not s.BARE or s.HALF: return False
        key=('unk',j)
        if key in s.memo: return s.memo[key]
        b=s.E[j].body; p=b['p']; X=s.E[p].body['commons'] if p is not None else b.get('commons'); named={X:b['base']}
        for Y,k in b['heads']: named[Y]=k
        out=any(not s.block_bare(j,Y,k) for Y,k in named.items() if Y!='charter')      # bare, it isn't a block
        if not out and s.bare_at(j) is None: out=True                                     # its version isn't one bare
        if not out and 'charter' in named:
            k=named['charter']
            for of,lo,hi,view in s.eff(j,d):
                if (of if of is not None else X)!='charter': continue
                D_=s.differs(k,view)
                if D_ is None or any(inr(n,lo,hi) for n in D_): out=True; break
        s.memo[key]=out; return out
    # ---- seats: sponsors, roots, the graph
    def seat_of(s,j): return s.grants[s.E[j].under]['path'][0]
    def live(s,c): return {s.vo(x) for x in c.live.values()}
    def roots(s,c):
        """The live voices whose names have a root/ entry. A voice that ends is no root."""
        return {s.vo(x) for nm,x in c.live.items() if 'root/'+nm in c.state}
    def graph(s,R,ch):
        key=('graph',R,ch.at)
        if key not in s.memo:
            E={(a,t) for c in s.path(ch)[1:] for t,sp in c.sponsors.items() for a in sp}
            E|={(s.vo(s.seat_of(j)),s.vo(s.E[j].body['seat'])) for j in bits(R) if s.E[j].kind=='vouch' and s.level(j,R,ch)==2}
            s.memo[key]=(frozenset(E),frozenset(s.roots(ch)))
        return s.memo[key]
    def count(s,E,roots,S,gone=frozenset()):
        key=('count',E,roots,frozenset(S),gone)
        if key not in s.memo: s.memo[key]=count(E,roots,S,gone)
        return s.memo[key]
    def yes(s,p,R,ch,a):
        """Voices with a full ruling of an action on a proposal, live where it was made and still."""
        L=s.live(s.line(s.reach[p]))&s.live(ch); out=set()
        for j in bits(R):
            e=s.E[j]
            if e.kind=='ruling' and e.body['target']==p and e.body['say']==a and s.level(j,R,ch)==2 and s.vo(s.seat_of(j)) in L: out.add(s.vo(s.seat_of(j)))
        return out
    def admitted(s,a,ch):
        """A seat's sponsors at admission. Later vouches add paths, never seats to set apart."""
        return set().union(set(),*[c.sponsors.get(a,()) for c in s.path(ch)[1:]])
    def apart(s,fl,p,ch,E):
        a=s.vo(s.seat_of(p)); out=set()
        if 'author' in fl or 'sponsors' in fl: out.add(a)
        if 'sponsors' in fl: out|=s.admitted(a,ch)
        if 'subjects' in fl and s.E[p].body['commons']=='charter':
            chP=s.line(s.reach[p])
            for n,_,_ in s.E[p].body['change']:
                if n.startswith('seat/'): out|={s.vo(c.live[n[5:]]) for c in (ch,chP) if n[5:] in c.live}
        return frozenset(out)
    # ---- the charter: sponsors of the seats a block makes, and whether its rule could open
    def charter_block(s,n):
        c=super().charter_block(n)
        if c is None: return None
        b=s.E[n].body; r=s.reach[n]&~(1<<n); c.sponsors={}; c.inforce=True
        if b['change']:
            p=b['proposal']; Y=set().union(set(),*[s.yes(p,r,c.up,a) for a in counted(c.up.state['rule/charter'][1])])
            for name,frm,to in b['change']:
                if not name.startswith('seat/') or to is None: continue
                new=('seat',n,name[5:])
                if frm is not None and name[5:] in c.up.live: s.voices[new]=s.vo(c.up.live[name[5:]])     # a rotation continues the voice
                else: c.sponsors[new]=frozenset(Y)
            if 'sealed' not in c.state and not s.could_open(c,r): return None
        return c
    def could_open(s,c,r):
        """Whether the rule could open some change that adoption can't refuse: every live seat making every ruling it
        may, except where a none forbids it, on sponsorship at admission alone, so that only a charter block, or a
        branch in a chain the rule needs, can make it impossible."""
        rule=c.state['rule/charter'][1]; live=set(c.live.values())
        E=frozenset({(a,t) for x in s.path(c)[1:] for t,sp in x.sponsors.items() for a in sp})
        roots=frozenset(s.roots(c)); ends={''}
        def walk(x):
            if x[0] in('all','any'): [walk(y) for y in x[1:]]
            if x[0]=='changes': ends.update(y for y in x[1:3] if y is not None); walk(x[3])
        walk(rule); ends|={D(v[1])[k] for n,v in c.state.items() if n.startswith('oblige/') for k in('lo','hi') if D(v[1])[k] is not None}
        b=sorted(ends); names=[x for x in (free(lo,hi) for lo,hi in zip(b,b[1:]+[None])) if x is not None]
        waivers=frozenset(s.vo(x) for x in live if 'waive' in s.grants[x]['acts'])
        if any(n.startswith('oblige/') and D(v[1])['commons']=='charter' for n,v in c.state.items()) and s.count(E,roots,waivers)<2: return False   # clearing rests on no one voice
        return any(s.best(rule,a,nm,c,E,roots,live,nones(rule,nm)) for a in live if 'propose' in s.grants[a]['acts'] for nm in names)
    def best(s,r,a,nm,c,E,roots,live,no):
        op=r[0]; f=lambda x: s.best(x,a,nm,c,E,roots,live,no); has=lambda x,act: act in s.grants[x]['acts']
        def gone(fl):
            out={s.vo(a)} if 'author' in fl or 'sponsors' in fl else set()
            if 'sponsors' in fl: out|=s.admitted(s.vo(a),c)
            return frozenset(out)
        within=lambda x,sc: sc!='subjects' and inr(x[2],*sc)                       # a single free name has no subjects
        makes=lambda x,act: has(x,'rule') and not any(within(x,sc) and s.vo(x) not in gone(ap) for sc,ap in no.get(act,()))
        if op=='all': return all(map(f,r[1:]))
        if op=='any': return any(map(f,r[1:]))
        if op=='changes': return not inr(nm,r[1],r[2]) or f(r[3])
        if op=='none': return True
        if op=='by': return r[1] in c.live and makes(c.live[r[1]],r[2])
        if op=='met': return True                                                 # two voices may waive every charter obligation
        y=s.count(E,roots,{s.vo(x) for x in live if within(x,r[2]) and makes(x,r[1])},gone(r[-1]))
        return y>=r[3] if op=='count' else y>=1
    # ---- obligations
    def carried(s,X,R,ch,below=None,bare=False,unsure=False):
        """Proposals carried out on a commons, at a landing only by the blocks below it. Bare, by those matched bare.
        unsure: instead, those named by a block below whose bare status is UNK."""
        if bare and not s.BARE: return UNK if s.twin(ch) is UNKLINE else s.bare_call(s.carried,X,R,s.twin(ch),below,False,unsure)
        if X=='charter': return [] if unsure else [s.cprop(c) for c in s.path(ch)[1:] if s.cprop(c) is not None]
        if X not in ch.pins: return []
        out=[]; un=[]; st=s.status
        for h,bid in enumerate(s.chain(R,X,ch)[0][1:below],1):
            x=st(R,X,bid,ch)
            named=[s.E[j].body['proposal'] for j in s.reports(bid,h,R,X,ch) if s.E[j].body['proposal'] is not None]   # one naming none carries nothing out
            if x=='matched': out+=named
            elif x is UNK: un+=named
        return un if unsure else out
    # ---- bare, below too: a block's status with every waiver and set-aside left out (section 4)
    def rjudge(s,p,r,ch,h,j,kind='full'):
        """A report's own judgment, in its own reach r."""
        return s.jd(p,r,ch,h,False,(),kind)
    def bare_match(s,j):
        """Whether a report is matched bare: it names a proposal of its commons for exactly its change, open bare in its
        own reach."""
        b=s.E[j].body; p=b['proposal']
        if p is None or s.E[p].kind!='proposal' or s.E[p].body['commons']!=b['commons'] or s.E[p].body['change']!=b['change']: return False
        r=s.reach[j]&~(1<<j); return s.rjudge(p,r,s.line(r),b['height'],j)['bare']
    def bstatus(s,R,X,b,ch=None,kind='full'):
        """A block's bare status: its status with every waiver and set-aside left out, the line read bare. So each first
        report counts as matched only if it is matched bare (bare_match). UNK where that can't be said. kind half: the
        line as it is."""
        ch=ch or s.line(R)
        if kind!='full': return s.half_call(s.status,R,X,b,ch)
        if s.twin(ch) is not UNKLINE: return s.bare_call(s.status,R,X,b,s.twin(ch))
        P=s.pinned(X,len(s.back(b))-1,s.known(ch)[1])                                  # where the line is unknown: final, as fixed at its pin
        return UNK if P is None else s.bare_call(s.status,P.reach,X,b,P)
    def known(s,ch):
        """The last charter block on the line whose bare reading is known, and that reading: where the bare line is
        unknown from some block, the one before it."""
        last=None
        for c in s.path(ch):
            t=s.twin(c)
            if t is UNKLINE: break
            last=(c,t)
        return last
    def pinned(s,X,h,t):
        """The first charter block on a bare line, up to t, that pins X at height h or above: there a block's first reports,
        status and bare status are fixed."""
        for c in s.path(t)[1:]:
            if X in c.pins and len(s.back(c.pins[X]))>h: return c
        return None
    def bare_landed(s,p,R,ch):
        """The event that carried a proposal out bare, by bare statuses on the bare line; None if none did. Where the bare
        line is unknown, a landing fixed before it, on the charter by a block in force bare and elsewhere by a block a
        charter block before it pins, is the landing still; otherwise UNK."""
        t=s.twin(ch)
        if t is not UNKLINE: return s.bare_call(s.landed_at,p,R,t)
        c,t=s.known(ch)
        if c.up is None: return UNK
        L=s.bare_call(s.landed_at,p,c.reach,t); X=s.E[p].body['commons']
        if L is None or L is UNK: return UNK
        return L if X=='charter' or s.pinned(X,s.E[L].body['height'],t) is not None else UNK
    def mode_key(s): return (s.BARE,s.HALF,s.inert,frozenset(s.muted),getattr(s,'deem',False))
    def held_own(s,j): return False                                             # verdicts: a report a kernel can't judge
    def _status(s,R,X,b,ch,h):
        """Blocks section 5's status, each first report's match True, False or, bare, UNK: its own judgment, and at its first
        pin also its judgment with the blocks below read as final where one reads otherwise, and its synced judgment where it
        left out a change; every judgment made must be open, so a pin only closes (P265). Unmatched first, from whatever is
        known: one known not matched sinks the block, though another, or its own judgment, is unknown (P257); then held;
        then UNK."""
        evs=s.reports(b,h,R,X,ch)
        if not evs: return 'unmatched'
        if not any(s.valid[j][2] for j in evs): return 'uncertified'
        own=dict(s.own_pinned(evs,X,h,ch)); held=[j for j in evs if s.held_own(j)]
        a=AND(AND([s.valid[j][1],own[j]['open']]) if j in own else s.valid[j][1] for j in evs if j not in held)   # own, and as final: closing only
        lo=s.left_out(evs,X,h,ch)
        if a is False or lo is True: return 'unmatched'
        if held: return UNK if lo is UNK or a is UNK else 'held'
        if a is UNK: return UNK
        return 'held' if lo=='held' else UNK if lo is UNK else 'matched'
    def status_at_pin(s,pb,X,b):
        """A block below, as pinned: bare where the bare line is unknown at the pin, the value fixed before it (section 4)."""
        cp=s.at_pin(pb)
        if cp is UNKLINE: return s.ruled_call(s.bstatus,pb.reach,X,b,s.ruled_call(s.line,pb.reach))
        return s.status(pb.reach,X,b,cp)
    def reports_at_pin(s,pb,X,h,R,ch):
        """A block below's first reports, read where its status is: at the pin; bare, where the bare line is unknown at the
        pin, at the charter block before it that fixed them (bstatus), and where none did, as the report's own reach has
        them, its status unknown (round 2's fix: status and first reports from one place)."""
        cp=s.at_pin(pb)
        if cp is not UNKLINE: return pb.reach,cp
        P=s.pinned(X,h,s.ruled_call(s.known,s.ruled_call(s.line,pb.reach))[1])
        return (R,ch) if P is None else (P.reach,P)
    def differs_bare(s,r,cr,Rp,cp,X,x):
        return any(s.bstatus(r,X,x,cr,k)!=s.bstatus(Rp,X,x,cp,k) for k in ('full','half'))
    def left_out(s,evs,X,h,ch,bare=False):
        """True if some report judged again at the pin is closed there, or bare closed bare (or the block before isn't on
        its chain); else 'held' if some re-judgment is under a version this kernel lacks. Unmatched comes first."""
        js=s.pin_judgments(evs,X,h,ch); k='bare' if bare else 'open'
        c=OR(True if J is None else False if J=='held' else NOT(J[k]) for _,J in js)     # bare, a re-judgment may be UNK
        if c is not False: return c
        return 'held' if any(J=='held' for _,J in js) else False
    def forced_call(s,forced,J_,key=None):
        """A judgment at a pin, over chains the pin settles and with the blocks below as final, in its own memory, nested in
        another and restored after; its closure is found the same way, when it is asked for. Kept under key once made, so
        nesting costs one judgment per report and pin (P258)."""
        mk=None if key is None else key+s.mode_key()
        if mk is not None and mk in s.pinmemo: return s.pinmemo[mk]
        def call(f):
            keep=(s.memo,s.forced,s.bmemo,s.hmemo,s._ruled)
            s.memo,s.forced,s.bmemo,s.hmemo={},forced,{},{}
            if s.BARE: s._ruled={}
            try: return f()
            finally: s.memo,s.forced,s.bmemo,s.hmemo,s._ruled=keep
        J=call(J_); got=[]
        def clf():
            if not got: got.append(call(lambda: s.closure(J_())))
            return got[0]
        out=dict(J,clf=clf)
        if mk is not None: s.pinmemo[mk]=out
        return out
    def bare_level(s,i,R,ch):
        """An event's level bare: on the bare line, UNK where that line is unknown."""
        t=s.twin(ch); return UNK if t is UNKLINE else s.bare_call(s.level,i,R,t)
    def bare_chain(s,R,X,ch):
        t=s.twin(ch); return UNK if t is UNKLINE else s.bare_call(s.chain,R,X,t)
    def block_marks(s,R,X,b,ch=None,kind='full',every=False):
        """A block's marks: over its first reports, the union of each one's own judgment's marks and, where the pin judged it
        again, that judgment's marks, matched or not. A report naming another commons' proposal has neither (blocks
        section 5's cross). every: their closures instead, every mark they give whatever reads them (P152). A block below
        read as final has its marks as fixed at its first pin, where its status and first reports are read (P274)."""
        pb=s.pinned_below(R,X,b)
        if pb is not None:
            cp=s.at_pin(pb)
            if cp is not UNKLINE: return s.block_marks(pb.reach,X,b,cp,kind,every)
        ch=ch or s.line(R); h=len(s.back(b))-1; evs=s.reports(b,h,R,X,ch); out=set()
        marks=lambda J: s.closure(J) if every else set(J['mark'])
        for j in evs:
            p=s.E[j].body['proposal']
            if p is None or s.E[p].kind!='proposal' or s.cross(j): continue
            r=s.reach[j]&~(1<<j); out|=marks(s.rjudge(p,r,s.line(r),h,j,kind))
        for _,J in s.own_pinned(evs,X,h,ch,kind)+s.pin_judgments(evs,X,h,ch,kind):
            if J not in (None,'held'): out|=marks(J)
        return out
    def differing(s,R,X,ch,below,hit,kind='full'):
        """The marks of the blocks below whose status and bare status differ, of those hit(height, block) picks."""
        out=set()
        if X=='charter' or X not in ch.pins: return out
        for h,x in enumerate(s.chain(R,X,ch)[0][1:below],1):
            if hit(h,x) and s.status(R,X,x,ch)!=s.bstatus(R,X,x,ch,kind): out|=s.block_marks(R,X,x,ch,kind)
        return out
    @staticmethod
    def own_all(Jr,Jb):
        """Every own ruling of every state of a judgment, either way: with rulings, each obligation's waivers and
        set-asides of evidence toward it that apply; bare, those put back (P136), as they apply with rulings, for each
        obligation that binds bare. Two of them can cancel inside one state, which is then the same both ways, and either
        alone changes it; a decision that differs names them all (P145)."""
        return set().union(set(),*Jr['own'].values())|set().union(set(),*Jb.get('ball',{}).values())
    @staticmethod
    def every_mark(J):
        """A judgment's own part of its closure: its decision's mark, its states' marks, its states' own rulings either way
        and the set-asides of rulings on its proposal (P145)."""
        return set(J['mark']).union(set(),*(m for _,_,m,_ in J['states'].values()))|set(J.get('ownall',()))|set(J.get('on',()))
    def fresh(s): return bool(s.forced)                                         # a pin's re-judgment keeps its closures in its own memory
    def clm(s): return s.memo if s.fresh() else s.clmemo
    def closure(s,J):
        """The marks a judgment gives whatever reads it (P152): everything its decision's mark would hold were it to
        differ. Its own part (every_mark), and the closure of everything it reads: the blocks below that it reads, at any
        depth, the verdicts its rule reads, every charter block on its line, in force bare or not, both sides' judgments
        where it landed, and where the line differs bare, its judgment with the line as it is. Each judgment's is computed
        once and reused, so the cost stays near the judgments computed."""
        if 'clf' in J: return J['clf']()
        c=J.get('ctx')
        if c is None or s.BARE: return frozenset(s.every_mark(J))
        p,R,ch,below,here,x,kind=c; key=('cl',p,R,ch.at,below,here,x,kind); M=s.clm()
        if key not in M: M[key]=frozenset(s.every_mark(J)|s.read_cl(p,R,ch,below,here,x,kind,J))
        return M[key]
    def read_cl(s,p,R,ch,below,here,x,kind,J):
        """The closure of everything a judgment reads: what its decision's mark names, wherever it differs, beyond its
        own part."""
        out=set(); L=J.get('landed')
        if L is not None:                                                        # each side's judgment, a landing's or where it stands
            for side in L[:2]:
                if side is None: out|=s.closure(s.jd(p,R,ch,None,True,x,kind))
                elif side is not UNK and side!='held': out|=s.closure(s.judge_at(s.ctx_of(p,side),x,kind))
            below=None
        else: out|=s.verdict_marks(p,R,ch,below,x,kind)
        out|=s.read_marks(p,R,ch,below,kind)
        if kind=='full':
            out|=s.line_cl(ch)
            if s.twin(ch) is not ch: out|=s.closure(s.jd(p,R,ch,below,here,x,'half'))
        return out
    def verdict_marks(s,p,R,ch,below,x,kind='full'): return set()               # verdicts: the verdicts its rule reads
    def full_marks(s,R,X,b,ch,kind='full'):
        """The closure of a block's first reports' judgments, its pin's re-judgments included: every mark they give
        whatever reads them."""
        return s.block_marks(R,X,b,ch,kind,True)
    def read_marks(s,p,R,ch,below,kind='full'):
        """The closure of the blocks below that a judgment reads, one making its change or one whose first reports'
        proposals have a standing obligation that would bind it: what binds and what lands. Two rulings below can cancel in
        a block's status, bare and not, at any depth, and each still decides it."""
        X=s.E[p].body['commons']; q=s.E[p].body['change']; names=[n for n,_,_ in q]
        if X=='charter' or X not in ch.pins: return set()
        key=('rm',p,R,ch.at,below,kind); M=s.clm()
        if key in M: return M[key]
        binds=lambda d: D(d)['standing'] and D(d)['commons']==X and any(inr(n,D(d)['lo'],D(d)['hi']) for n in names)
        out=set()
        for h,x in enumerate(s.chain(R,X,ch)[0][1:below],1):
            if s.body[x]['change']==q or any(s.E[j].body['proposal'] is not None and s.E[s.E[j].body['proposal']].kind=='proposal' and any(binds(d) for d in s.E[s.E[j].body['proposal']].body.get('obliges',())) for j in s.reports(x,h,R,X,ch)):
                out|=s.full_marks(R,X,x,ch,kind)
        M[key]=frozenset(out); return M[key]
    def brought(s,i,p,R,ch,below,kind='full'):
        """For an obligation that binds only one way: the marks of the blocks below that carried it in only one way."""
        X=s.E[p].body['commons']
        return s.differing(R,X,ch,below,kind=kind,hit=lambda h,bid: any(s.E[j].body['proposal'] is not None and s.E[s.E[j].body['proposal']].kind=='proposal' and any(oid(d)==i for d in s.E[s.E[j].body['proposal']].body.get('obliges',())) for j in s.reports(bid,h,R,X,ch)))
    def obligations(s,p,R,ch,below=None,bare=False):
        """Every obligation on a proposal judged in R, by id, at a landing with standing ones only from blocks below it.
        They only accumulate. Bare, standing ones come from the blocks below matched bare, and charter entries from the
        bare line."""
        if bare and not s.BARE: return UNK if s.twin(ch) is UNKLINE else s.bare_call(s.obligations,p,R,s.twin(ch),below)
        key=('obs',p,R,ch.at,below)
        if key in s.memo: return s.memo[key]
        b=s.E[p].body; X=b['commons']; names=[n for n,_,_ in b['change']]; chP=s.line(s.reach[p]); path=s.path(ch)
        touch=lambda d: D(d)['commons']==X and any(inr(n,D(d)['lo'],D(d)['hi']) for n in names)
        span=path[path.index(chP):]                                         # every charter from where it was made to where judged
        stand=lambda d: touch(d) and any('lifted/'+oid(d) not in c.state for c in span)
        out={}
        for c in span:
            for n,v in c.state.items():
                if n.startswith('oblige/') and touch(v[1]): out[oid(v[1])]=v[1]
        for d in b.get('obliges',()): out[oid(d)]=d
        for d in s.chain_obliges(p):                                         # its share chain's, from admission, where they touch it
            if touch(d): out[oid(d)]=d
        if X!='charter':                                                     # the charter binds only by its entries and the proposal's own list
            for j in bits(R):
                e=s.E[j]
                if e.kind=='obligation' and s.level(j,R,ch)>=1 and (touch(e.body['def']) if e.body['target']==p else e.body['target'] is None and stand(e.body['def'])): out[oid(e.body['def'])]=e.body['def']
            for q in s.carried(X,R,ch,below):
                for d in s.E[q].body.get('obliges',()):
                    if D(d)['standing'] and stand(d): out[oid(d)]=d
            un=set()                                                         # bare, from a block below whose bare status is UNK
            for q in s.carried(X,R,ch,below,unsure=True):
                for d in s.E[q].body.get('obliges',()):
                    if D(d)['standing'] and stand(d) and oid(d) not in out: out[oid(d)]=d; un.add(oid(d))
            s.memo[('unsure',p,R,ch.at,below)]=un
        s.memo[key]=out; return out
    def chain_obliges(s,p):
        """What every share on a proposal's grant's path lists, from the seat down (P283): a share below can't shed it."""
        return tuple(d for q in s.grants[s.E[p].under]['path'][1:] for d in s.E[q].body.get('obliges',()))
    def unsure(s,p,R,ch,below):
        """The obligations that bind bare only through a block below whose bare status is UNK: whether they bind is UNK."""
        s.obligations(p,R,ch,below); return s.memo.get(('unsure',p,R,ch.at,below),set())
    # ---- evidence
    def version(s,p,R,ch,below=None):
        """What a proposal is judged on: at landing the block before, otherwise its own base. None where the commons isn't
        pinned, at a landing too: bare, a commons only a ruling added has no chain (A227, A292, P147)."""
        b=s.E[p].body; X=b['commons']
        if X=='charter': M=ch.state
        elif below is not None:                                              # bare, the commons unpinned (A227) or the chain shorter: no version
            c=s.chain(R,X,ch)[0] if X in ch.pins else []
            M=s.manifest(c[below-1]) if len(c)>=below else None
        else: M=next((s.manifest(x) for x in s.chain(R,X,ch)[0][::-1] if s.manifest(x) is not None and root_of(s.manifest(x))==b['base']),None) if X in ch.pins else None
        prop=None if M is None else apply(M,b['change'])
        if prop is None: return None
        cur={X:M}
        if X!='charter': cur['charter']=ch.state
        for Y in ch.pins:
            if Y!=X: cur[Y]=s.manifest(s.chain(R,Y,ch)[0][-1])
        return X,prop,cur
    def eff(s,j,d):
        """The slices evidence is judged by: its own under a grant to narrow, else everything."""
        e=s.E[j]
        if 'narrow/'+e.body['kind'] in s.grants[e.under]['acts'] and e.body['slices']: return [x[:4] for x in e.body['slices']]   # none named: everything
        return [(None,'',None,'full')]+[(Y,'',None,'full') for Y in D(d)['reads']]
    def match(s,j,sl,V):
        A=s.at(j)
        return A is not None and all(s.get(V,of) is not None and s.rr(s.get(A,of),lo,hi,v)==s.rr(s.get(V,of),lo,hi,v) for of,lo,hi,v in sl)
    def made(s,j,V):
        A=s.at(j)
        return A is not None and A[0]==V[0] and root_of(A[1])==root_of(V[1]) and all(Y in V[2] and root_of(M)==root_of(V[2][Y]) for Y,M in A[2].items())
    def countable(s,j,d,R,ch,gone,either=False):
        """Section 3's table but for currency. either, for evidence unknown bare, read as made: 'either', it counts as a
        pass or as a fail, whichever it would have said; 'fail', it counts as a fail. Unable still counts for nothing."""
        e=s.E[j]; b=e.body; x=D(d); seat=s.seat_of(j); A=s.ats[j] if either else s.at(j)
        if A is None: return False                                                     # bare, no version: counts for nothing
        if b['ob']!=oid(d) or b['kind'] not in x['kinds'] or A[0]!=x['commons'] or not inr(seat[2],*x['scope']) or s.vo(seat) in gone: return False
        l=s.level(j,R,ch); ps=lambda: l==2 and s.vo(seat) in s.live(ch); fl=lambda: l>=1 and s.heard(j,R,ch,gone)
        if either=='fail': ok=b['result'] in('pass','fail') and fl()
        elif either: ok=b['result'] in('pass','fail') and (ps() or fl())
        else: ok=b['result']=='pass' and ps() or b['result']=='fail' and fl()
        if not ok: return False                                                        # a pass only from a live voice
        sl=s.eff(j,d)
        return all(s.get(A,of) is not None for of,_,_,_ in sl) and covered(sl,x['floor'])
    def heard(s,j,R,ch,gone):
        """Whether a voice could count, alone and with the obligation's apart out, where its fail is judged, or under the
        charter before the first charter block on the line that reached it, in that block's reach. Not where its signer
        chose to make it, nor where the block that reached it had already stranded it."""
        v=s.vo(s.seat_of(j)); at=[(R,ch)]
        first=next((c for c in s.path(ch)[1:] if (c.reach>>j)&1),None)
        if first is not None: at.append((first.reach&~(1<<first.at),first.up))
        return any(s.count(*s.graph(X,c),{v},gone)>=1 for X,c in at)
    def state(s,d,p,R,ch,V,aside,waived):
        """An obligation's state on a version, and the evidence current there. Bare, it is computed from the evidence known
        bare; it is unknown where some evidence unknown bare that would count could bear on it (bears), or where leaving
        out every pass that unknown evidence counted as a fail could silence (silences) changes it; and then UNKNM, not
        met, where a known fail is current, since no pass silences a fail."""
        x=D(d); E,roots=s.graph(R,ch); gone=s.apart(x['apart'],p,ch,E); i=oid(d)
        cand=[j for j in bits(R) if s.E[j].kind=='evidence' and s.E[j].body['ob']==i and j not in aside]
        U=[j for j in cand if s.unknown_ev(j,d)]
        ev=[j for j in cand if j not in U and s.countable(j,d,R,ch,gone)]
        sl={j:s.eff(j,d) for j in ev}; res=lambda j: s.E[j].body['result']
        can=lambda j,W: not s.E[j].body.get('unpinned') and s.match(j,sl[j],W)
        contra=lambda j: res(j)=='pass' and any(res(k)=='fail' and (can(j,s.at(k)) or can(k,s.at(j))) for k in ev)   # only a pass is silenced
        cur=[j for j in ev if s.made(j,V) or can(j,V) and not contra(j)]
        P=[j for j in cur if res(j)=='pass']; F=[j for j in cur if res(j)=='fail']
        def known(P):
            if P and F: return 'disputed'
            if F: return 'refuted'
            return 'met' if s.count(E,roots,{s.vo(s.seat_of(j)) for j in P},gone)>=x['t'] else 'unmet'
        if waived: return 'waived',cur                                                   # whatever the evidence, unknown or not
        if U:                                                                            # bare: what it rests on can't be said
            carried=[j for j in P if not s.made(j,V)]                                    # current only by carrying: a fail can silence them
            quiet=set().union(set(),*[s.silences(u,d,carried) for u in U if s.countable(u,d,R,ch,gone,'fail')])
            if any(s.bears(u,d,V) for u in U if s.countable(u,d,R,ch,gone,'either')) or quiet and known([j for j in P if j not in quiet])!=known(P): return (UNKNM if F else UNK),cur
        return known(P),cur
    def doubt(s,j):
        """Bare, the parts of evidence unknown bare that the record can't hold as made: the charter always, every commons
        whose block it names isn't one bare, and the proposed version where its own commons is in doubt, a charter
        proposal's always. The rest it read as made. A proposed version in doubt still holds what its change sets
        (fixed)."""
        b=s.E[j].body; p=b['p']; X=s.E[p].body['commons'] if p is not None else b.get('commons'); out={'charter'}
        for Y,k in ((X,b['base']),)+tuple(b['heads']):
            if Y!='charter' and not s.block_bare(j,Y,k): out.add(Y)
        if X in out: out.add(None)
        return out
    def fixed(s,j,dt):
        """What a proposed version in doubt still holds: its base is in doubt, but its change is made on it, so each name the
        change sets has the content it sets, and each it removes is absent (A269). Nothing where it isn't in doubt."""
        p=s.E[j].body['p']
        return {n:to for n,_,to in s.E[p].body['change']} if None in dt and p is not None else {}
    def carry(s,j,sl,src,dst,dsrc,ddst,fsrc={},fdst={}):
        """Whether evidence j's slices sl have the same roots on src and dst, the parts in doubt on either side matching
        anything but what a proposed version in doubt fixes. One of dsrc and ddst is always empty here."""
        return not s.E[j].body.get('unpinned') and all(agrees(of,lo,hi,v,src,dsrc,fsrc,dst,ddst,fdst,s.get,s.rr) for of,lo,hi,v in sl)
    def bears(s,u,d,V):
        """Whether evidence unknown bare could bear on a state on V, its parts in doubt matching anything but what its
        change fixes, there or not: made on V, or carrying to V."""
        dt=s.doubt(u); A=s.ats[u]; sl=s.eff(u,d); F=s.fixed(u,dt)
        if A[0]==V[0] and (fits(V[1],F) if None in dt else root_of(A[1])==root_of(V[1])) and all(Y in dt or Y in V[2] and root_of(M)==root_of(V[2][Y]) for Y,M in A[2].items()): return True
        return s.carry(u,sl,A,V,dt,(),F)
    def silences(s,u,d,carried):
        """The passes current on V only by carrying that evidence unknown bare, counted as a fail, could contradict, either
        way round: it carrying to the version the pass was made on, or the pass to its own, its parts in doubt matching
        anything but what its change fixes."""
        dt=s.doubt(u); A=s.ats[u]; sl=s.eff(u,d); F=s.fixed(u,dt)
        return {k for k in carried if s.carry(u,sl,A,s.at(k),dt,(),F) or s.carry(k,s.eff(k,d),s.at(k),A,(),dt,{},F)}
    def touches(s,t,d,p,R,V):
        """Whether evidence toward an obligation could reach its state for p on V, so that a set-aside of it is an own
        ruling of that state (P154): it is on p, or it is made on V or could carry to it, or it is a fail that could
        contradict a pass that could carry to V; bare, evidence unknown bare that could bear there or could silence such a
        pass. Evidence that can't reach the proposal reaches it, if at all, only through a block the judgment reads, and is
        named there (P152)."""
        b=s.E[t].body
        if b['p']==p: return True
        if V is None: return False
        i=oid(d)
        def can(j,W):
            Aj=s.at(j); sl=s.eff(j,d)
            return W is not None and Aj is not None and not s.E[j].body.get('unpinned') and all(s.get(Aj,of) is not None for of,_,_,_ in sl) and s.match(j,sl,W)
        others=[k for k in bits(R) if k!=t and s.E[k].kind=='evidence' and s.E[k].body['ob']==i]
        known=lambda k: not s.unknown_ev(k,d) and s.at(k) is not None
        carried=[k for k in others if s.E[k].body['result']=='pass' and known(k) and not s.made(k,V) and can(k,V)]
        if s.unknown_ev(t,d): return s.bears(t,d,V) or bool(s.silences(t,d,carried))
        A=s.at(t)
        if A is None: return False
        if s.made(t,V) or can(t,V): return True
        return b['result']=='fail' and any(can(k,A) or can(t,s.at(k)) for k in carried)
    def asides(s,R,ch):
        """Set-asides that apply, by target: full ones, and closing ones of a pass, which can only close. Bare, none."""
        if s.BARE or s.inert: return {}
        key=('aside',R,ch.at)
        if key not in s.memo:
            out={}
            for j in bits(R):
                e=s.E[j]
                if e.kind=='ruling' and e.body['say']=='set-aside':
                    t=s.E[e.body['target']]; l=s.level(j,R,ch)
                    if (l==2 or l==1 and t.kind=='evidence' and t.body['result']=='pass') and j not in s.muted: out.setdefault(e.body['target'],[]).append(j)
            s.memo[key]=out
        return s.memo[key]
    def waivers(s,p,i,R,ch):
        """The waivers that apply to obligation i for proposal p: full ones, levels read in this mode."""
        return [j for j in bits(R) if s.E[j].kind=='ruling' and s.E[j].body['say']=='waive' and s.E[j].body['target']==p and s.E[j].body['ob']==i and s.level(j,R,ch)==2 and j not in s.muted]
    def own_rulings(s,p,i,R,ch,d,V):
        """Bare, an obligation's own waivers and set-asides as they apply with rulings, whoever made them: those the mark
        names (P132, P136), the set-asides only of evidence that could reach its state on V (touches, P154). Gives (the
        evidence they set aside, every one, the waivers, those named). ch is the bare line's block; with rulings it is the
        block it stands for."""
        rc=getattr(ch,'real',ch); A=s.ruled_call(s.asides,R,rc); w=s.ruled_call(s.waivers,p,i,R,rc)
        xs={r for t,rs in A.items() if s.E[t].kind=='evidence' and s.E[t].body['ob']==i and s.touches(t,d,p,R,V) for r in rs}
        return {t for t in A if s.E[t].kind=='evidence' and s.E[t].body['ob']==i},w,xs|set(w)
    # ---- decisions
    def judge(s,p,R,ch=None,below=None,here=False): return s.jd(p,R,ch,below,here,())
    def judge_at(s,L,x,kind='full'): return s.jd(L[0],L[1],L[2],L[3],False,x,kind)
    def jd(s,p,R,ch,below,here,x,kind='full'):
        """Obligation states (ruled, bare, mark, current evidence), whether the decision is open, with rulings and bare,
        and its mark. Bare is the same judgment with every waiver and set-aside left out, everywhere: the blocks below
        read by their bare statuses and the charter line bare, so an obligation may bind only one way, its state the
        other way None. here: where it stands, even if it landed. x: what a model on top adds (verdicts: the maker apart).
        kind half: bare with the charter line as it is, against which marks are found; full adds the line's marks."""
        ch=ch or s.line(R)
        if s.BARE: return s.judge1(p,R,ch,below,here,x)
        same=s.twin(ch) is ch
        if kind=='half' and same: kind='full'
        key=('judge',p,R,ch.at,below,here,x,kind)
        if key in s.memo: return s.memo[key]
        Lr=Lb=None
        if below is None and not here: Lr=s.landed_at(p,R,ch); Lb=s.bare_landed(p,R,ch) if kind=='full' else s.half_call(s.landed_at,p,R,ch)   # Lb UNK: whether it landed bare is unknown
        if Lr==Lb=='held': out=s.held_judgment(below,x)                              # judges none
        else: out=s.combine(p,R,ch,below,here,x,kind) if Lr is None and Lb is None else s.landed_judgment(p,R,ch,Lr,Lb,x,kind)   # a side held judges none, the other kept (P363)
        if kind=='full' and not same: out=s.overlay(out,s.jd(p,R,ch,below,here,x,'half'))
        out['ctx']=(p,R,ch,below,here,x,kind)                                     # where it was judged: its closure is found there
        s.memo[key]=out; return out
    def overlay(s,J,H):
        """Where the line differs bare: the marks found against the line as it is, H's, join the full judgment's; where the
        decision differs, H's closure."""
        out=dict(J,states={},mark=set(J['mark']))
        for i,(st,bare,mk,cur) in J['states'].items(): out['states'][i]=(st,bare,set(mk)|(set(H['states'][i][2]) if st!=bare and i in H['states'] else set()),cur)
        if out['open']!=out['bare']: out['mark']|=s.closure(H).union(set(),*(m for _,_,m,_ in out['states'].values()))
        return out
    def can_judge(s,ch): return True
    def rule_of(s,r,x): return r
    def judge1(s,p,R,ch,below,here,x):
        """One judgment: with rulings, or in bare mode, with none. A state is (state, state without the obligation's own
        rulings, current evidence)."""
        key=('judge1',p,R,ch.at,below,here,x)
        if key in s.memo: return s.memo[key]
        X=s.E[p].body['commons']; rules=s.rules(p,ch); out=dict(states={},own={},bown={},ball={},on=set(),open=False,done=False,V=None,below=below,x=x,nm=set())
        if not s.can_judge(ch): s.memo[key]=out; return out
        if below is None and not here:                                           # carried out by its own block: as it landed
            ev=s.landed_at(p,R,ch)
            if ev is UNK: out=dict(out,open=UNK,done=UNK); s.memo[key]=out; return out       # bare, whether it landed is UNK
            if ev=='held': s.memo[key]=out; return out                                  # a kernel lacking a version judges none
            if ev is not None: out=dict(s.judge_at(s.ctx_of(p,ev),x),open=False,done=True); s.memo[key]=out; return out
        V=out['V']=s.version(p,R,ch,below)
        if V is None: s.memo[key]=out; return out
        A=s.asides(R,ch); obs=s.obligations(p,R,ch,below); quiet=s.BARE or s.inert; U=s.unsure(p,R,ch,below)
        for i,d in sorted(obs.items()):
            w=[] if quiet else s.waivers(p,i,R,ch)
            st,cur=s.state(d,p,R,ch,V,set(A),bool(w)); bare=st if quiet else s.state(d,p,R,ch,V,set(),False)[0]
            binds=UNK if st is UNKNM else st                                         # its state as if it binds
            if st is UNKNM: st=bare=UNK; out['nm'].add(i)                           # unknown, but a known fail is current: not met
            if i in U: st=bare=UNK; out['nm'].discard(i)                           # whether it binds is UNK
            out['states'][i]=(st,bare,cur); out['own'][i]=set(w)|{r for t,rs in A.items() if s.E[t].kind=='evidence' and s.E[t].body['ob']==i and s.touches(t,d,p,R,V) for r in rs}   # P154
            if s.BARE and not s.HALF and not s.inert:                               # on the bare line: its own rulings put back
                ta,wb,ob_=s.own_rulings(p,i,R,ch,d,V)                                    # as they apply with rulings (P136)
                if ob_:
                    out['ball'][i]=ob_                                                   # each one, changing it or not: a differing decision names them (P145)
                    sb=s.state(d,p,R,ch,V,ta,bool(wb))[0]                              # both as if it binds, where that is unsure
                    if (UNK if sb is UNKNM else sb)!=binds: out['bown'][i]=ob_
        if rules is None or s.level(p,R,ch)!=2: s.memo[key]=out; return out
        out['done']=s.done(p,X,R,ch,below); out['on']={r for t,rs in A.items() if s.E[t].kind=='ruling' and s.E[t].body['target']==p for r in rs}
        out['open']=False if out['done'] is True else AND([NOT(out['done'])]+[s.holds(s.rule_of(r[1],x),p,R,ch,out,True) for r in rules])   # every rule on the span
        s.memo[key]=out; return out
    @staticmethod
    def unknown_judgment(Jr):
        """A bare judgment on a line that is unknown: nothing in it can be said."""
        return dict(Jr,states={i:(UNK,UNK)+tuple(v[2:]) for i,v in Jr['states'].items()},open=UNK,done=UNK,own={},on=set())
    def combine(s,p,R,ch,below,here,x,kind='full'):
        """A judgment with rulings and bare, where neither landed. A state's mark: an obligation's own waivers and
        set-asides where they change its state, with rulings against all of them left out, or on the bare line against all
        of them put back (bown, P132); for one that binds one way only, the blocks below that carried it in; where the
        charter line differs bare, the line's marks. Where the decision differs, its mark has every state's, and every own
        ruling of every state either way, changing it or not (ownall, P145), with the rest section 4 lists."""
        Jr=s.judge1(p,R,ch,below,here,x); Jb=s.mode_call(kind,s.judge1,p,R,ch,below,here,x); lm=s.line_marks(ch) if kind=='full' else set()
        if Jb is UNK: Jb=s.unknown_judgment(Jr)
        out=dict(Jr,states={},bare=Jb['open'],mark=set(),ownall=s.own_all(Jr,Jb))
        for i in sorted(set(Jr['states'])|set(Jb['states'])):
            a=Jr['states'].get(i); b=Jb['states'].get(i); st=a[0] if a else None; bare=b[0] if b else None; mk=set()
            if st!=bare:
                if a is not None and a[0]!=a[1]: mk|=Jr['own'][i]                       # its own rulings, where they change it
                if b is not None and i in Jb.get('bown',{}): mk|=Jb['bown'][i]           # or change it on the bare line (P132, P136)
                if a is None or b is None: mk|=s.brought(i,p,R,ch,below,kind)             # binds one way only
                mk|=lm                                                                    # the charter line differs bare
            out['states'][i]=(st,bare,mk,a[2] if a else b[2])
        if out['open']!=out['bare']:
            out['mark']=set().union(set(),*(m for _,_,m,_ in out['states'].values()))|Jr['on']|out['ownall']|lm|s.read_marks(p,R,ch,below,kind)|(s.line_cl(ch) if kind=='full' else set())
            if Jr['done']!=Jb['done']: out['mark']|=s.differing(R,s.E[p].body['commons'],ch,below,lambda h,bid: s.body[bid]['change']==s.E[p].body['change'],kind)
        return out
    @staticmethod
    def held_judgment(below,x):
        """What a kernel lacking a version judges there: nothing, closed both ways (A240)."""
        return dict(states={},own={},on=set(),ownall=set(),open=False,bare=False,mark=set(),done=False,V=None,below=below,x=x)
    def landed_judgment(s,p,R,ch,Lr,Lb,x,kind='full'):
        """Carried out by a block naming it, with rulings or bare: each side keeps the judgment of its own landing, the bare
        one found by bare statuses, and a side that didn't land is judged where it stands. A side whose landing is held for a
        version this kernel lacks judges none: no state that way, closed (P355, P363). Where they differ, the mark names
        every own ruling of every state of both sides' judgments (P145)."""
        if Lr==Lb: return dict(s.judge_at(s.ctx_of(p,Lr),x,kind),open=False,bare=False,mark=set(),landed=(Lr,Lb))
        here=lambda: s.jd(p,R,ch,None,True,x,kind)
        Jr=s.held_judgment(None,x) if Lr=='held' else s.judge_at(s.ctx_of(p,Lr),x,kind) if Lr is not None else here()
        Jb=dict(states={i:(UNK,UNK,set(),v[3]) for i,v in Jr['states'].items()},bare=UNK,mark=set()) if Lb is UNK else s.held_judgment(None,x) if Lb=='held' else s.judge_at(s.ctx_of(p,Lb),x,kind) if Lb is not None else here()
        D=s.landing_marks(p,R,ch,kind)
        out=dict(Jr,states={},open=Jr['open'] if Lr is None else False,bare=Jb['bare'] if Lb is None or Lb is UNK else False,mark=set(),landed=(Lr,Lb),ownall=set(Jr.get('ownall',()))|set(Jb.get('ownall',())))
        for i in sorted(set(Jr['states'])|set(Jb['states'])):
            a=Jr['states'].get(i); b=Jb['states'].get(i); st=a[0] if a else None; bare=b[1] if b else None
            out['states'][i]=(st,bare,(set(a[2]) if a else set())|(set(b[2]) if b else set())|D if st!=bare else set(),a[3] if a else b[3])
        if out['open']!=out['bare']: out['mark']=D|(Jr['mark'] if Lr is None else set())|(Jb['mark'] if Lb is None or Lb is UNK else set())|out['ownall']|s.read_marks(p,R,ch,None,kind)|(s.line_cl(ch) if kind=='full' else set())|s.closure(Jr)|s.closure(Jb)
        return out
    def landing_marks(s,p,R,ch,kind='full'):
        """Where a proposal's landing differs bare: the marks of the blocks that make its change whose status and bare
        status differ, and where the line differs bare, the line's."""
        X=s.E[p].body['commons']; lm=s.line_marks(ch) if kind=='full' else set()
        if X=='charter': return lm
        return s.differing(R,X,ch,None,lambda h,bid: s.body[bid]['change']==s.E[p].body['change'],kind)|lm
    def open(s,p,R,ch=None,below=None): return s.judge(p,R,ch,below)['open']
    def done(s,p,X,R,ch,below=None,bare=False):
        """Carried out: some matched block below makes its change, and it hadn't seen that block reported, or a first
        report of that block names it. At landing too. Bare, by a block matched bare, on the bare line."""
        if bare and not s.BARE: return UNK if s.twin(ch) is UNKLINE else s.bare_call(s.done,p,X,R,s.twin(ch),below)
        q=s.E[p].body['change']
        if X=='charter': return any(s.cchange(c)==q and not (s.reach[p]>>c.at)&1 for c in s.path(ch)[1:])
        if X not in ch.pins: return False
        st=s.status
        seen=lambda b: any(s.valid[j][0]==b and (s.reach[p]>>j)&1 for j in bits(R) if j in s.valid)
        return OR(AND([ISM(st(R,X,b,ch)),not seen(b) or any(s.E[j].body['proposal']==p for j in s.reports(b,h,R,X,ch))]) for h,b in enumerate(s.chain(R,X,ch)[0][1:below],1) if s.body[b]['change']==q)
    def landed_at(s,p,R,ch):
        """The event that carried a proposal out by naming it: its charter block, or of the first matched block on the
        chain whose first reports name it, the lowest first report naming it. Bare, by bare statuses on the bare line."""
        X=s.E[p].body['commons']
        if X=='charter': return next((c.at for c in s.path(ch)[1:] if s.cprop(c)==p),None)
        if X not in ch.pins: return None
        for h,bid in enumerate(s.chain(R,X,ch)[0][1:],1):
            st=s.status(R,X,bid,ch)
            if st=='matched' or st is UNK:
                js=[j for j in s.reports(bid,h,R,X,ch) if s.E[j].body['proposal']==p]
                if js: return s.lowest(js) if st=='matched' else UNK             # bare, a block below whose status is UNK names it
        return None
    def lowest(s,js): return js[0]
    def ctx_of(s,p,ev):
        """Where a landing was judged: in the reach of the event that carried it out, without itself."""
        r=s.reach[ev]&~(1<<ev); return (p,r,s.line(r),None if s.E[p].body['commons']=='charter' else s.E[ev].body['height'])
    def landed(s,p,R,ch):
        ev=s.landed_at(p,R,ch); return None if ev is None else s.ctx_of(p,ev)
    def holds(s,r,p,R,ch,J,ruled):
        op=r[0]; E,roots=s.graph(R,ch); f=lambda x: s.holds(x,p,R,ch,J,ruled)
        if op=='all': return AND(map(f,r[1:]))
        if op=='any': return OR(map(f,r[1:]))
        if op=='met': return AND(False if i in J.get('nm',()) else UNK if v[0 if ruled else 1] is UNK else v[0 if ruled else 1] in('met','waived',None) for i,v in J['states'].items())   # None: not on it that way
        if op=='changes': return True if not any(inr(n,r[1],r[2]) for n,_,_ in s.E[p].body['change']) else f(r[3])
        if op=='by': return r[1] in ch.live and s.vo(ch.live[r[1]]) in s.yes(p,R,ch,r[2])
        subj=s.apart(('subjects',),p,ch,E) if r[2]=='subjects' else None; gone=s.apart(r[-1],p,ch,E)
        inside=lambda x: s.vo(x) in subj if subj is not None else inr(x[2],*r[2])
        if op=='none':
            A=s.asides(R,ch) if ruled else {}
            return not any(s.E[j].kind=='ruling' and s.E[j].body['target']==p and s.E[j].body['say']==r[1] and j not in A and inside(s.seat_of(j)) and s.vo(s.seat_of(j)) not in gone and s.level(j,R,ch)>=1 for j in bits(R))
        y=s.count(E,roots,{x for x in s.yes(p,R,ch,r[1]) if inside(x)},gone)
        if op=='count': return y>=r[3]
        chP=s.line(s.reach[p]); El={s.vo(x) for c in (chP,ch) for x in c.live.values() if inside(x) and 'rule' in s.grants[x]['acts']}
        return y>=1 and y*r[4]>=r[3]*s.count(E,roots|frozenset(s.roots(chP)),El,gone)     # the electorate counts from the roots of both
