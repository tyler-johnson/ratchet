"""The rules of docs/blocks.md, draft 10: draft 4's, and a report judged again at its block's first pin, under every
rule on its proposal's span (P250, P251), and there also with the blocks below read as final where one reads otherwise,
which only the blocks below its own line hasn't pinned can (P271); matched only if every judgment made of it is open, so
a pin only closes (P265); each judgment at a pin and each status fixed there kept once made (P258). Sets of events are
int bitmasks. Seats are ('seat',charter block event or 'genesis', name); other grants are the index of a share event.
Contents stand for their digests. Levels: 2 full, 1 closing, 0 none."""
import hashlib
G='genesis'
ACTS=('order','propose','rule')
MAX_SEEN=64                                  # formats section 3: an event names at most 64 others it has seen
def digest(*x): return hashlib.sha256(repr(x).encode()).hexdigest()[:16]
def root_of(m): return digest('root',tuple(sorted(m.items())))
def block_id(b): return digest('block',b['commons'],b['height'],b['prev'],b['root'],b['outside'])
class Ev:
    def __init__(s,kind,under,seq,prev,seen,body): s.kind=kind; s.under=under; s.seq=seq; s.prev=prev; s.seen=tuple(seen); s.body=body
def bits(m):
    while m:
        l=m&-m; yield l.bit_length()-1; m^=l
def adoptable(new,old):
    """Whether someone could act under a charter."""
    acts={}
    for n,v in new.items():
        if n.startswith('seat/'):
            if not(isinstance(v,tuple) and len(v)==3 and v[0]=='seat'): return False
            acts[n[5:]]=set(v[2])
        if n.startswith('commons/') and v!=('commons',): return False
        if n.startswith('rule/') and not(isinstance(v,tuple) and len(v)==2 and v[0]=='rule' and v[1]>=1): return False
        if n.startswith('ended/') and not(isinstance(v,tuple) and len(v)==3 and v[0]=='ended' and isinstance(v[2],tuple)): return False
    if any(n.startswith('commons/') and n not in new for n in old): return False
    if 'sealed' in old: return all(n.startswith('ended/') or new.get(n)==old.get(n) for n in set(new)|set(old))
    if 'sealed' in new: return True
    if 'rule/charter' not in new: return False
    count=lambda a: sum(a in x for x in acts.values())
    return count('order')>=1 and count('propose')>=1 and count('rule')>=new['rule/charter'][1]
class Charter: pass
class Model:
    def __init__(s,genesis,evs):
        s.gen=dict(genesis); s.E=[]; s.reach=[]; s.memo={}; s.grants={}; s.kids=[]; s.forced=getattr(s,'forced',None) or {}; s.pinmemo=getattr(s,'pinmemo',None) or {}
        s.root=Charter(); s.root.at=G; s.root.up=None; s.root.height=0; s.root.state=s.gen; s.root.pins={n[8:]:G for n in s.gen if n.startswith('commons/')}
        s.root.live={}
        for n,v in s.gen.items():
            if n.startswith('seat/'): s.seat(G,n[5:],v,s.root)
        s.blocks={}                       # valid charter blocks by event
        s.valid={}                        # valid events on other commons -> (block id, matched, named a proposal)
        s.body={}                         # block id -> body, from a valid event
        for e in evs: s.admit(e)
    def seat(s,at,name,v,ch):
        ref=('seat',at,name); ch.live[name]=ref
        s.grants[ref]=dict(acts=set(v[2]),may=True,max=None,at=None,path=(ref,),sound=True)
    # ---- what is an event
    def refs(s,e):
        out=set(e.seen)|({e.prev} if e.prev is not None else set()); b=e.body
        pair=lambda h: {x for p in h for x in p if not isinstance(x,tuple)}
        if not isinstance(e.under,tuple): out.add(e.under)
        if e.kind=='unshare': out|={b['of']}|pair(b['honor'].items())
        if e.kind=='ruling': out.add(b['target'])
        if e.kind=='proposal':
            for n,_,to in b['change']:
                if n.startswith('ended/') and isinstance(to,tuple) and len(to)==3 and to[0]=='ended' and isinstance(to[2],tuple) and all(isinstance(p,tuple) and len(p)==2 for p in to[2]): out|=pair(to[2])
        if e.kind=='block':
            if b['proposal'] is not None: out.add(b['proposal'])
            if b['commons']=='charter' and b['prev']!=G: out.add(b['prev'])
        return out
    def admit(s,e):
        n=len(s.E); s.E.append(None); s.reach.append(0)
        if any(not(isinstance(x,int) and 0<=x<n and s.E[x] is not None) for x in s.refs(e)) or e.under not in s.grants: return None
        if len(set(e.seen)-{e.prev})>MAX_SEEN: return None                  # more than formats lets an event list
        if e.prev is None:
            if e.seq!=0: return None
        elif s.E[e.prev].under!=e.under or s.E[e.prev].seq+1!=e.seq: return None
        if e.kind in ('proposal','block') and (any(a==b for _,a,b in e.body['change']) or len({n for n,_,_ in e.body['change']})!=len(e.body['change'])): return None
        if e.kind=='proposal' and not e.body['change']: return None
        if e.kind=='block' and e.body['commons']!='charter' and not e.body['change']: return None
        if e.kind=='unshare' and any(s.E[h].under!=g for g,h in e.body['honor'].items()): return None
        m=1<<n
        for x in s.refs(e): m|=s.reach[x]
        if s.line(m) is None: return None                                    # two lines
        g=s.grants[e.under]; at=g['path'][0][1]
        if at!=G and not (m>>at)&1: return None                              # its seat's block
        e.covered=s.covers(g,e); s.E[n]=e; s.reach[n]=m
        if e.kind=='block' and e.body['commons']=='charter':
            keep,s.memo=s.memo,{}; c=s.charter_block(n); s.memo=keep           # judged with itself left out
            if c is None: s.E[n]=None; s.reach[n]=0; return None
            s.blocks[n]=c; s.memo.pop(('line',m),None)
        if e.kind=='share':
            s.grants[n]=dict(acts=set(e.body['acts']),may=e.body['may'],max=e.body['max'],at=e.body['at'],path=g['path']+(n,),sound=e.covered)
        if e.kind=='block' and e.body['commons']!='charter':
            keep,s.memo=s.memo,{}; v=s.world_block(n); s.memo=keep
            if v: s.valid[n]=v; s.body.setdefault(v[0],e.body)
        return n
    def covers(s,g,e):
        if not g['sound'] or (g['max'] is not None and e.seq>=g['max']): return False
        if e.kind=='share': return g['may'] and g['max'] is None and len(g['path'])<=16 and set(e.body['acts'])<=g['acts']
        if e.kind=='unshare': return s.above(e.under,e.body['of'])
        return {'proposal':'propose','ruling':'rule','block':'order'}[e.kind] in g['acts']
    def above(s,u,of):
        g=s.grants.get(of)
        return not isinstance(of,tuple) and g is not None and g['sound'] and u in g['path'][:-1]
    def reads_ended(s,v):
        return isinstance(v,tuple) and len(v)==3 and v[0]=='ended' and isinstance(v[1],tuple) and isinstance(v[2],tuple) and all(isinstance(p,tuple) and len(p)==2 and isinstance(p[1],int) and 0<=p[1]<len(s.E) and s.E[p[1]] is not None and s.E[p[1]].under==p[0] for p in v[2]) and len({p[0] for p in v[2]})==len(v[2])
    # ---- lines
    def line(s,R):
        """The charter in force in a set, or None if it holds two lines."""
        key=('line',R)
        if key in s.memo: return s.memo[key]
        top=s.root; cs=sorted((s.blocks[j] for j in bits(R) if j in s.blocks),key=lambda c:c.height)
        for c in cs:
            if c.up is not top: top=None; break
            top=c
        s.memo[key]=top; return top
    def path(s,c):
        out=[]
        while c is not None: out.append(c); c=c.up
        return out[::-1]
    def on(s,c):
        """Everything judged on the line that ends at a charter block."""
        ok={x.at for x in s.path(c)}; m=0
        for i,e in enumerate(s.E):
            if e is not None and all(j in ok for j in bits(s.reach[i]) if j in s.blocks): m|=1<<i
        return m
    def leaves(s):
        ups={c.up.at for c in s.blocks.values()}
        return [c for c in [s.root]+list(s.blocks.values()) if c.at not in ups]
    def charter_block(s,n):
        e=s.E[n]; b=e.body; r=s.reach[n]&~(1<<n); ch=s.line(r)
        if b['prev']!=ch.at or not e.covered or s.dropped(n,s.reach[n],ch) or any(s.grants[g]['at'] is not None for g in s.grants[e.under]['path'][1:]): return None
        change=b['change']; p=b['proposal']
        if change:
            if p is None or s.E[p].kind!='proposal' or s.E[p].body['commons']!='charter' or s.E[p].body['change']!=change or not s.open(p,r): return None
        elif p is not None: return None
        new=s.apply(ch.state,change)
        if new is None or root_of(new)!=b['root']: return None
        c=Charter(); c.at=n; c.up=ch; c.height=ch.height+1; c.state=new; c.live=dict(ch.live); c.pins={}; c.reach=r|1<<n; c.ends={}
        for name,_,to in change:
            if name.startswith('seat/') and name[5:] in c.live: c.ends[c.live.pop(name[5:])]=None
        c.named=[]
        gone=set(c.ends)|{g for x in s.path(ch) for g in getattr(x,'ends',())}
        for name,_,to in change:
            if name.startswith('ended/') and to is not None:
                if not s.reads_ended(to) or to[1] not in gone or to[1][2]!=name[6:]: return None
                c.named.append((to[1],dict(to[2])))
        if change and not adoptable(new,ch.state): return None
        for X in {k[8:] for k in new if k.startswith('commons/')}:
            if X not in b['pins']: return None
            if X not in ch.pins:
                if b['pins'][X]!=G: return None
            elif not s.may_pin(b['pins'][X],ch.pins[X],X,r,ch): return None
            c.pins[X]=b['pins'][X]
        if set(b['pins'])!=set(c.pins): return None
        for name,_,to in change:
            if name.startswith('seat/') and to is not None: s.seat(n,name[5:],to,c)
        return c
    def may_pin(s,b,last,X,r,ch):
        if b==last: return True
        evs=[j for j in bits(r) if j in s.valid and s.E[j].body['commons']==X]
        up,backed=s.backed(evs,r,ch)
        if b not in backed: return False
        while b in up:
            b=up[b]
            if b==last: return True
        return False
    # ---- levels
    def cuts(s,g,R,ch):
        """The cuts on one grant: (what it honors, the events that make it, whether it is firm)."""
        key=('cuts',g,R,ch.at)
        if key in s.memo: return s.memo[key]
        out=[]
        if isinstance(g,tuple):
            for c in s.path(ch):
                if c.up is None: continue
                if g in c.ends: out.append((c.reach,1<<c.at,True))
                out+=[(s.named(h)|1<<c.at,1<<c.at,True) for x,h in c.named if x==g]     # nothing drops the block that makes it
        else:
            for j in bits(R):
                e=s.E[j]
                if e.kind=='unshare' and e.body['of']==g and e.covered: out.append((s.named(e.body['honor']),1<<j,not s.firmly(j,R,ch)))
            at=s.grants[g]['at']
            if at is not None:
                X,h=at; V=lambda Z: [j for j in bits(Z) if j in s.valid and s.E[j].body['commons']==X and s.E[j].body['height']>=h]
                by=[j for j in V(R) if not s.firmly(j,R,ch)]; pinned=False
                for c in s.path(ch)[1:]:                                 # the first charter block to pin that height
                    if X in c.pins and len(s.back(c.pins[X]))>h: by=sorted(set(by)|{j for j in V(c.reach) if not s.firmly(j,c.reach,c.up)}); pinned=True; break
                if by:
                    hon=-1; some=False
                    for x in [s.back(ch.pins[X])[h]] if pinned else sorted({s.valid[j][0] for j in by if s.E[j].body['height']==h}):
                        for j in s.reports(x,h,R,X,ch): hon&=s.reach[j]; some=True
                    out.append((hon if some else 0,sum(1<<j for j in by),True))
        s.memo[key]=out; return out
    def named(s,honor):
        """The events a map from chains to their last good events honors, as a set."""
        m=0
        for g,h in honor.items():
            while h is not None and s.E[h].under==g:
                m|=1<<h; h=s.E[h].prev
            q=g                                                            # and the shares it was done under
            while m and not isinstance(q,tuple) and s.E[honor[g]].under==g: m|=1<<q; q=s.E[q].under
        return m
    def dropped(s,i,R,ch):
        """The cuts that drop an event: (the grant each is on, what makes it, whether it is firm)."""
        return [(g,by,f) for g in s.grants[s.E[i].under]['path'] for hon,by,f in s.cuts(g,R,ch) if not (hon>>i)&1]
    def firmly(s,i,R,ch): return any(f for _,_,f in s.dropped(i,R,ch))
    def within(s,i):
        g=s.grants[s.E[i].under]; return g['sound'] and (g['max'] is None or s.E[i].seq<g['max'])
    def branch(s,u,R,ch):
        key=('branch',u,R,ch.at)
        if key in s.memo: return s.memo[key]
        at=set(); f=None
        for j in bits(R):
            e=s.E[j]
            if e.under==u and not s.firmly(j,R,ch):
                if e.seq in at: f=e.seq if f is None else min(f,e.seq)
                at.add(e.seq)
        s.memo[key]=f; return f
    def full(s,i,R,ch,weak=False):
        """weak: but for revocations that were themselves dropped."""
        key=('full',i,R,ch.at,weak)
        if key not in s.memo: s.memo[key]=s._full(i,R,ch,weak)
        return s.memo[key]
    def _full(s,i,R,ch,weak):
        e=s.E[i]
        if not e.covered or not isinstance(e.under,tuple) and not s.full(e.under,R,ch,weak): return False
        if s.firmly(i,R,ch) if weak else s.dropped(i,R,ch): return False
        f=s.branch(e.under,R,ch)
        return f is None or e.seq<f
    def level(s,i,R,ch=None):
        ch=ch or s.line(R); key=('level',i,R,ch.at)
        if key not in s.memo: s.memo[key]=s._level(i,R,ch)
        return s.memo[key]
    def could(s,w,i):
        """Whether the grant an event is done under could have done another."""
        e=s.E[i]; g=s.grants[s.E[w].under]
        if not s.within(w): return False
        if e.kind=='share': return g['may'] and g['max'] is None and set(e.body['acts'])<=g['acts']
        if e.kind=='unshare': return s.above(s.E[w].under,e.body['of'])
        return {'proposal':'propose','ruling':'rule','block':'order'}[e.kind] in g['acts']
    def cites(s,w,i,g,by,R,ch):
        """Whether an event that reaches another keeps it closing, against a cut on a grant."""
        if s.reach[w]&by&~(1<<w): return False                                   # it had seen the cut
        if w in s.blocks and (by>>w)&1: return True                              # it is the charter block that makes it
        return g not in s.grants[s.E[w].under]['path'] and s.could(w,i) and not s.firmly(w,R,ch)
    def _level(s,i,R,ch):
        if s.full(i,R,ch): return 2
        e=s.E[i]
        if not e.covered: return 0
        if any((c.reach>>i)&1 and s.level(i,c.reach,c)>0 for c in s.path(ch)[1:] if c.reach!=R): return 1     # it closed where a charter block reached it
        for g,by,f in s.dropped(i,R,ch):
            if not f: continue
            if s.reach[i]&by: return 0
            if not any((s.reach[w]>>i)&1 and s.cites(w,i,g,by,R,ch) for w in bits(R) if w>i): return 0
        return 1
    # ---- other commons
    @staticmethod
    def apply(m,change):
        m=dict(m)
        for name,frm,to in change:
            if m.get(name)!=frm or frm==to: return None
            if to is None: del m[name]
            else: m[name]=to
        return m
    def back(s,b):
        out=[b]
        while out[-1]!=G: out.append(s.body[out[-1]]['prev'])
        return out[::-1]
    def backed(s,evs,R,ch,weak=False):
        """Blocks with valid events, by the block before, and those that some full one is for, or above."""
        up={s.valid[j][0]:s.body[s.valid[j][0]]['prev'] for j in evs}; out=set()
        for j in evs:
            if s.full(j,R,ch,weak):
                b=s.valid[j][0]
                while b in up and b not in out: out.add(b); b=up[b]
        return up,out
    def chain(s,R,X,ch=None):
        """A commons' standing blocks from genesis, and whether it is halted."""
        f=s.forced.get((R,X)) if s.forced else None                         # a pin's re-judgment: the chains the pin settles
        if f is not None: return f
        ch=ch or s.line(R); key=('chain',R,X,ch.at)
        if key in s.memo: return s.memo[key]
        if X not in ch.pins: return [G],True
        c=s.back(ch.pins[X]); evs=[j for j in bits(R) if j in s.valid and s.E[j].body['commons']==X]
        up,backed=s.backed(evs,R,ch); _,once=s.backed(evs,R,ch,True)
        halted=False
        while True:
            nxt=[b for b in backed if up[b]==c[-1]]
            if sum(up[b]==c[-1] for b in once)>1: halted=True
            if halted or not nxt: break
            c.append(nxt[0])
        s.memo[key]=(c,halted); return c,halted
    def manifest(s,b):
        m={}
        for x in s.back(b)[1:]: m=s.apply(m,s.body[x]['change'])
        return m
    def world_block(s,n):
        e=s.E[n]; b=e.body; X=b['commons']; r=s.reach[n]&~(1<<n); ch=s.line(r)
        if X not in ch.pins or s.level(n,s.reach[n],ch)!=2 or any(s.grants[p]['at'] is not None for p in s.grants[e.under]['path'][1:]): return None
        c,halted=s.chain(r,X,ch); h=b['height']; bid=block_id(b)
        if h<1 or h>len(c) or c[h-1]!=b['prev']: return None
        if h==len(c):
            if halted: return None
        elif c[h]!=bid: return None
        new=s.apply(s.manifest(b['prev']),b['change'])
        if new is None or root_of(new)!=b['root']: return None
        p=b['proposal']
        matched=p is not None and s.E[p].kind=='proposal' and s.E[p].body['commons']==X and s.E[p].body['change']==b['change'] and s.open(p,r,ch,h)
        return bid,matched,p is not None and s.E[p].kind=='proposal'
    def reports(s,b,h,R,X,ch):
        """The full first reports of a block: where it was pinned if it was, and else in R. In a judgment at a pin, a block
        below the report's: as final, as pinned (P265)."""
        pb=s.pinned_below(R,X,b)
        if pb is not None: R,ch=s.reports_at_pin(pb,X,h,R,ch)
        for c in s.path(ch)[1:]:
            if X in c.pins and len(s.back(c.pins[X]))>h: R,ch=c.reach&~(1<<c.at),c.up; break
        evs=[j for j in bits(R) if j in s.valid and s.valid[j][0]==b and s.full(j,R,ch,True)]
        return [j for j in evs if not any(o!=j and (s.reach[j]>>o)&1 for o in evs)]
    def mode_key(s): return ()
    def ruled_call(s,f,*a): return f(*a)
    def pinned_below(s,R,X,b):
        """In a judgment at a pin, R its set: the pin, where b is a block below the report on the chain the pin settles,
        so that it is read as final, by its status and first reports as pinned (P265). Else None."""
        f=s.forced.get(('below',R,X)) if s.forced else None
        if f is None: return None
        h,pat=f; pb=s.blocks[pat]
        return pb if b in s.back(pb.pins[X])[1:h] else None
    def at_pin(s,pb): return s.line(pb.reach)
    def final_key(s,X,b,h,ch):
        """A status is fixed once a charter block on the line pins its commons at its height or above (section 5): kept
        under that block, so no reach judges it twice (P258)."""
        P0=next((c for c in s.path(ch)[1:] if X in c.pins and len(s.back(c.pins[X]))>h),None)
        return None if P0 is None else ('st',X,b,P0.at)+s.mode_key()
    def status(s,R,X,b,ch=None):
        """Section 5: matched if every first report is, in its own reach, and at its block's first pin also with the blocks
        below read as final, and in its synced set where it left out a change of an entry: every judgment made of it."""
        pb=s.pinned_below(R,X,b)
        if pb is not None: return s.status_at_pin(pb,X,b)
        ch=ch or s.line(R); h=len(s.back(b))-1; key=s.final_key(X,b,h,ch)
        if key is not None and key in s.pinmemo: return s.pinmemo[key]
        out=s._status(R,X,b,ch,h)
        if key is not None: s.pinmemo[key]=out
        return out
    def status_at_pin(s,pb,X,b): return s.status(pb.reach,X,b,s.at_pin(pb))
    def reports_at_pin(s,pb,X,h,R,ch):
        """Where a block below is read as pinned, its first reports are read where its status is: at the pin."""
        return pb.reach,s.at_pin(pb)
    def own_ok(s,j,J):
        """A report matched by a judgment of it: it names a proposal for exactly its change, and the decision is open."""
        return s.E[s.E[j].body['proposal']].body['change']==s.E[j].body['change'] and J['open']
    def _status(s,R,X,b,ch,h):
        evs=s.reports(b,h,R,X,ch)
        if not evs: return 'unmatched'
        if not any(s.valid[j][2] for j in evs): return 'uncertified'
        if not all(s.valid[j][1] for j in evs): return 'unmatched'
        if not all(s.own_ok(j,J) for j,J in s.own_pinned(evs,X,h,ch)): return 'unmatched'      # a pin only closes (P265)
        lo=s.left_out(evs,X,h,ch)
        return 'unmatched' if lo is True else 'held' if lo=='held' else 'matched'
    # ---- at a block's first pin, each first report judged again, whatever the rule (section 5, P250)
    def cross(s,j):
        """Whether a report names a proposal of another commons: it is unmatched and judged nowhere (verdicts section 6)."""
        p=s.E[j].body['proposal']
        return p is not None and s.E[p].kind=='proposal' and s.E[p].body['commons']!=s.E[j].body['commons']
    def cchange(s,c): return s.E[c.at].body['change']
    def can_judge(s,ch): return True
    def first_pin(s,X,b,ch):
        """The first charter block on the line whose pinned chain of X passes through block b: it pins b or one above it."""
        return next((c for c in s.path(ch)[1:] if X in c.pins and b in s.back(c.pins[X])),None)
    def settled(s,Rs,X,h,pin,ch_):
        """The chains a re-judgment over Rs takes from the pin, on every commons but the report's own, where Rs's chain
        doesn't extend what the pin pinned: the pin's chain up to the highest block Rs holds a report of."""
        out={}
        for Y in pin.pins:
            if Y not in ch_.pins or Y==X: continue
            c,_=s.chain(Rs,Y,ch_); st=s.back(pin.pins[Y])
            if c[:len(st)]==st: continue                                                  # Rs's own chain goes past the pin
            held=[i for i,x in enumerate(st) if x==G or any(e in s.valid and s.valid[e][0]==x for e in bits(Rs))]
            out[(Rs,Y)]=(st[:held[-1]+1],False)
        return out
    def rjudge(s,p,r,ch,h,j,kind='full'):
        """A report's judgment, in a reach r, as of height h: here only whether its decision is open."""
        return dict(open=s.open(p,r,ch,h))
    def forced_call(s,forced,J_,key=None):
        """A judgment at a pin, over chains the pin settles and with the blocks below as final, in its own memory, restored
        after; kept under key, once made (P258)."""
        mk=None if key is None else key+s.mode_key()
        if mk is not None and mk in s.pinmemo: return s.pinmemo[mk]
        keep=(s.memo,s.forced); s.memo,s.forced={},forced
        try: J=J_()
        finally: s.memo,s.forced=keep
        if mk is not None: s.pinmemo[mk]=J
        return J
    def below_differs(s,j,X,h,pat):
        """Whether any block below a report on the chain its first pin settles reads otherwise in the report's own reach
        than as final: its status, its first reports, or (judging) its bare status, on the bare line and with the line as
        it is. A fact, kept once found."""
        key=('bd',j,pat)
        if key not in s.pinmemo: s.pinmemo[key]=s.ruled_call(s._below_differs,j,X,h,pat)
        return s.pinmemo[key]
    def unpinned(s,X,cr,cp):
        """The lowest height of X not yet final in a report's own line cr: one above X's last pin there, where cr is on the
        pin's line cp. Below it every block below is final in the report's own reach, at a first pin on cr, and reads there
        as at the pin in every reading: its status, first reports and bare statuses are fixed at that first pin, which the
        pin's line holds too (P270). Else 1."""
        if cr is None or X not in cr.pins: return 1
        c=cp
        while c is not None and c.height>cr.height: c=c.up
        return len(s.back(cr.pins[X])) if c is cr else 1
    def _below_differs(s,j,X,h,pat):
        """Only blocks not yet final in the report's own line are compared: those above its commons' last pin there (P270)."""
        pb=s.blocks[pat]; r=s.reach[j]&~(1<<j); cr=s.line(r); Rp=pb.reach; cp=s.line(Rp); lo=s.unpinned(X,cr,cp)
        for k,x in enumerate(s.back(pb.pins[X])[lo:h],lo):
            if s.status(r,X,x,cr)!=s.status(Rp,X,x,cp) or set(s.reports(x,k,r,X,cr))!=set(s.reports(x,k,Rp,X,cp)) or s.differs_bare(r,cr,Rp,cp,X,x): return True
        return False
    def differs_bare(s,r,cr,Rp,cp,X,x): return False
    def own_pinned(s,evs,X,h,ch,kind='full'):
        """At its block's first pin, each first report naming a proposal of X judged again in its own reach, as of the block
        before, its maker apart, with the blocks below read as final, by their statuses and first reports as pinned
        (P265): only where one reads otherwise there than in its own reach, since elsewhere the judgment is its own. It
        can only close: the report must be open here and in its own reach. Gives (report, judgment)."""
        if not evs: return []
        pin=s.first_pin(X,s.valid[evs[0]][0],ch)
        if pin is None: return []
        out=[]
        for j in evs:
            p=s.E[j].body['proposal']
            if p is None or s.E[p].kind!='proposal' or s.cross(j): continue
            r=s.reach[j]&~(1<<j); cr=s.line(r)
            if not s.can_judge(cr) or not s.below_differs(j,X,h,pin.at): continue
            J_=lambda p=p,r=r,cr=cr,j=j: s.rjudge(p,r,cr,h,j,kind)
            out.append((j,s.forced_call({('below',r,X):(h,pin.at)},J_,('own',j,pin.at,kind))))
        return out
    def pin_judgments(s,evs,X,h,ch,kind='full'):
        """At its block's first pin, each first report judged again that names a proposal of X and left out a charter block
        that changed an entry, whatever the rule. Left out, for each report alone: a charter block on the line after the
        one in force in its reach, and before the pin, that doesn't reach it. Each is judged as if its maker had also cited
        the last left-out block that changed an entry: over its own reach and that block's, as of the block before, its
        maker apart, with chains as the pin settles them where that set's own don't hold them. Gives (report, judgment),
        or 'held' where the judgment is under a version this kernel lacks."""
        if not evs: return []
        pin=s.first_pin(X,s.valid[evs[0]][0],ch)
        if pin is None: return []
        path=s.path(ch); out=[]
        for j in evs:
            p=s.E[j].body['proposal']
            if p is None or s.E[p].kind!='proposal' or s.cross(j): continue                 # another commons': judged nowhere
            cj=s.line(s.reach[j]&~(1<<j)); left=[c for c in path[path.index(cj)+1:path.index(pin)] if not (c.reach>>j)&1]
            changed=[c for c in left if s.cchange(c)]                                         # bare, on the bare line
            if not changed: continue
            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)
            if not s.can_judge(ch_): out.append((j,'held')); continue
            prev=s.E[j].body['prev']; forced=s.settled(Rs,X,h,pin,ch_)
            c_=s.chain(Rs,X,ch_)[0] if X in ch_.pins else []
            if not (X in ch_.pins and len(c_)>=h and c_[h-1]==prev):
                forced[(Rs,X)]=(s.back(pin.pins[X])[:h],False)                             # below the report, the chain the pin settles
            forced[('below',Rs,X)]=(h,pin.at)                                                # the blocks below, as final (P265)
            s.below_differs(j,X,h,pin.at)                                                     # which fixes them first, outside this memory (P258)
            J_=lambda p=p,Rs=Rs,ch_=ch_,j=j: s.rjudge(p,Rs,ch_,h,j,kind)
            out.append((j,s.forced_call(forced,J_,('sync',j,pin.at,kind))))
        return out
    def left_out(s,evs,X,h,ch):
        """True if some report judged again at the pin is closed there; else 'held' if some re-judgment is under a version
        this kernel lacks. Unmatched comes first."""
        js=s.pin_judgments(evs,X,h,ch)
        if any(J is None or J!='held' and not J['open'] for _,J in js): return True
        return 'held' if any(J=='held' for _,J in js) else False
    def done(s,p,X,R,ch,below=None):
        """Whether a proposal was carried out (section 5): some matched block on the chain makes its change, and either the
        proposal hadn't seen that block reported, or a first report of that block names it."""
        q=s.E[p].body['change']
        if X=='charter': return any(s.E[c.at].body['change']==q and not (s.reach[p]>>c.at)&1 for c in s.path(ch)[1:])
        if X not in ch.pins: return False
        for h,b in enumerate(s.chain(R,X,ch)[0][1:below],1):
            if s.body[b]['change']==q and s.status(R,X,b,ch)=='matched' and (not any(s.valid[j][0]==b and (s.reach[p]>>j)&1 for j in bits(R) if j in s.valid) or any(s.E[j].body['proposal']==p for j in s.reports(b,h,R,X,ch))): return True
        return False
    def span(s,p,ch):
        """A proposal's span: every charter block on the line from the one in force in its own reach to ch, both included."""
        path=s.path(ch); return path[path.index(s.line(s.reach[p])):]
    def rules(s,p,ch):
        """The rule entries of the proposal's commons in force on its span, each once, in order; None where one is absent
        anywhere on it, so nothing opens (P251)."""
        n='rule/'+s.E[p].body['commons']; out=[]
        for c in s.span(p,ch):
            v=c.state.get(n)
            if v is None: return None
            if v not in out: out.append(v)
        return out
    def open(s,p,R,ch=None,below=None):
        """Every rule on the span holds: here the most approvals any of them asks."""
        ch=ch or s.line(R); X=s.E[p].body['commons']; rules=s.rules(p,ch)
        if rules is None or s.level(p,R,ch)!=2 or s.done(p,X,R,ch,below): return False
        yes=set()
        for j in bits(R):
            e=s.E[j]
            if e.kind!='ruling' or e.body['target']!=p: continue
            seat=s.grants[e.under]['path'][0]; l=s.level(j,R,ch)
            if e.body['say']=='veto' and l>=1: return False
            if e.body['say']=='approve' and l==2 and ch.live.get(seat[2])==seat: yes.add(seat)
        return len(yes)>=max(r[1] for r in rules)
