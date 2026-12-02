"""Grows worlds of members who mostly behave, then checks what docs/blocks.md promises and attacks it."""
import random, sys
import model
from model import Ev, G, Model, bits, block_id, root_of
class World:
    def __init__(s,r,M=Model):
        s.r=r; n=r.randint(2,4); s.names=['s%d'%i for i in range(n)]
        acts=lambda: model.ACTS if r.random()<.7 else tuple(a for a in model.ACTS if a!='order')
        s.gen={'seat/'+x:('seat','k0'+x,acts() if i else model.ACTS) for i,x in enumerate(s.names)}
        s.gen.update({'commons/main':('commons',),'rule/charter':('rule',r.randint(1,max(1,n-1))),'rule/main':('rule',r.randint(1,2))})
        s.m=M(s.gen,[]); s.know={}; s.n=0
    def all(s): return sum(1<<i for i,e in enumerate(s.m.E) if e is not None)
    def main(s):
        """A line people follow: the longest, then the first."""
        return max(s.m.leaves(),key=lambda c:(c.height,-(c.at if c.at!=G else -1)))
    def join(s,u,*more):
        """What a grant's holder knows, with more learned, so long as it's one line."""
        K=s.know.get(u,0)
        for x in more:
            if s.m.line(K|x) is not None: K|=x
        s.know[u]=K; return K
    def tip(s,K,u):
        c=[j for j in bits(K) if s.m.E[j].under==u]
        return max(c,key=lambda j:(s.m.E[j].seq,j)) if c else None
    def need(s,u):
        g=u if not isinstance(u,tuple) else u[1]
        return s.m.reach[g] if g!=G else 0
    def put(s,u,kind,body,K=None,fork=False):
        m=s.m; K=s.join(u,s.need(u)) if K is None else K
        t=s.tip(K if fork else K|s.mine(u,K),u)
        if t is not None: K|=m.reach[t]
        if m.line(K) is None: return None
        own=m.reach[t] if t is not None else 0; rest=K&~own
        heads=[j for j in bits(rest) if not any(o!=j and (m.reach[o]>>j)&1 for o in bits(K))]
        i=m.admit(Ev(kind,u,m.E[t].seq+1 if t is not None else 0,t,heads,body))
        if i is not None: s.join(u,m.reach[i])
        return i
    def mine(s,u,K):
        """A grant's own events on the line its holder is on."""
        o=0
        for j,e in enumerate(s.m.E):
            if e is not None and e.under==u and s.m.line(K|o|s.m.reach[j]) is not None: o|=s.m.reach[j]
        return o
    def live(s,c):
        l=set(c.live.values()); return [g for g,v in s.m.grants.items() if v['path'][0] in l and v['sound']],sorted(l,key=repr)
    def body(s,X,K,p,change,bad=False):
        r,m=s.r,s.m; ch=m.line(K)
        if X=='charter':
            new=m.apply(ch.state,change)
            if new is None: return None
            pins={}
            for k in new:
                if k.startswith('commons/'):
                    Y=k[8:]; c=m.chain(K,Y,ch)[0] if Y in ch.pins else [G]
                    pins[Y]=r.choice(c) if bad else (c[-1] if r.random()<.6 else r.choice(c[c.index(ch.pins[Y]):])) if Y in ch.pins else G
                    if Y in ch.pins and m.chain(K,Y,ch)[1] and r.random()<.7:            # settle a halt
                        o=[m.valid[j][0] for j in bits(K) if j in m.valid and m.E[j].body['prev']==c[-1] and m.E[j].body['commons']==Y]
                        if o: pins[Y]=r.choice(o)
            return dict(commons=X,prev=ch.at,change=change,root=root_of(new),proposal=p,pins=pins)
        if X not in ch.pins: return None
        c,h=m.chain(K,X,ch); new=m.apply(m.manifest(c[-1]),change)
        return None if new is None else dict(commons=X,height=len(c),prev=c[-1],change=change,root=root_of(new),outside=r.choice([None,None,1]),proposal=p)
    def charter_change(s,ch,K,u=None):
        r=s.r; st=ch.state; x=r.choice(s.names); k=r.random(); out=[]; cur=st.get('seat/'+x)
        acts=model.ACTS if r.random()<.8 else ('propose','rule')
        if k<.4: s.n+=1; out=[('seat/'+x,cur,('seat','k%d%s'%(s.n,x),acts))]
        elif k<.7 and cur is not None: out=[('seat/'+x,cur,None)]
        elif k<.8: out=[('commons/side',st.get('commons/side'),('commons',))]
        else: c=r.choice(['rule/charter','rule/main','rule/side']); out=[(c,st.get(c),('rule',r.randint(1,3)))]
        if cur is not None and out[0][0].startswith('seat/') and r.random()<.5:
            honor={}
            for j in bits(K):
                if r.random()<.6: honor[s.m.E[j].under]=j
            out.append(('ended/'+x,st.get('ended/'+x),('ended',ch.live[x],tuple(sorted(honor.items(),key=repr)))))
        return tuple(c for c in out if c[1]!=c[2])
    def drive(s,c=None):
        r,m=s.r,s.m; c=c or s.main(); A=m.on(c); gs,seats=s.live(c); X=r.choice(['charter','charter','main','main','side'])
        voice=lambda x: r.choice([g for g in gs if m.grants[g]['path'][0]==x])
        near=lambda: A if r.random()<.85 or not A else m.reach[r.choice(list(bits(A)))]
        u=voice(r.choice(seats)); K=s.join(u,near()); ch=m.line(K)
        if X!='charter' and X not in ch.pins: return
        if X=='charter': change=s.charter_change(ch,K) if r.random()<.8 else ()
        else: cur=m.manifest(m.chain(K,X,ch)[0][-1]); n=r.choice('abc'); change=((n,cur.get(n),r.choice([None,1,2,3])),); change=tuple(q for q in change if q[1]!=q[2])
        if not change and X!='charter': return
        p=None
        if change:
            p=s.put(u,'proposal',dict(commons=X,change=change))
            if p is None: return
            for x in seats:
                if r.random()<.85: v=voice(x); s.join(v,m.reach[p],near() if r.random()<.5 else 0); s.put(v,'ruling',dict(target=p,say='approve' if r.random()<.96 else 'veto'))
        done=False
        for x in r.sample(seats,len(seats)):
            if r.random()<.3 or done and (X=='charter' or r.random()<.6): continue
            v=voice(x); K=s.join(v,s.all_on(v,c) if r.random()<.9 else (m.reach[p] if p is not None else 0)); b=s.body(X,K,p,change)
            if b is None: continue
            i=s.put(v,'block',b); done|=i is not None and (X=='charter' or i in m.valid)
    def all_on(s,u,c):
        K=s.know.get(u,0); l=s.m.line(K); A=s.m.on(c)
        return A if s.m.line(A|K) is not None else K
    def step(s,bad=True):
        r,m=s.r,s.m; x=r.random()
        if x<.3: return s.drive()
        c=s.main(); gs,seats=s.live(c); u=r.choice(gs); A=m.on(c)
        for _ in range(r.choice([1,2,4])):
            if A and r.random()<.75: s.join(u,m.reach[r.choice(list(bits(A)))])
        if r.random()<.5: s.join(u,A)
        K=s.join(u,s.need(u)); ch=m.line(K); props=[j for j in bits(K) if m.E[j].kind=='proposal']; what=r.random()
        if what<.12:
            q=s.charter_change(ch,K)
            if q: s.put(u,'proposal',dict(commons='charter',change=q))
        elif what<.4 and props: s.put(u,'ruling',dict(target=r.choice(props[-4:]),say='veto' if r.random()<.25 else 'approve'))
        elif what<.65:
            X=r.choice(['charter','main','main','side'])
            if X!='charter' and X not in ch.pins: return
            P=[p for p in props if m.E[p].body['commons']==X and m.open(p,K,ch)]; p=r.choice(P) if P and r.random()<.8 else None
            if p is not None: change=m.E[p].body['change']
            elif X=='charter': change=()
            else: cur=m.manifest(m.chain(K,X,ch)[0][-1]); n=r.choice('abc'); change=((n,cur.get(n),r.choice([1,2,3,4])),); change=tuple(q for q in change if q[1]!=q[2])
            evs=[j for j in bits(K) if j in m.valid and m.E[j].body['commons']==X]
            if evs and r.random()<.4: s.put(u,'block',m.E[r.choice(evs[-3:])].body)
            elif change or X=='charter':
                b=s.body(X,K,p,change)
                if b: s.put(u,'block',b)
        elif what<.8: s.put(u,'share',dict(acts=tuple(a for a in m.grants[u]['acts'] if r.random()<.95) or tuple(sorted(m.grants[u]['acts']))[:1],may=r.random()<.7,max=r.choice([None]*4+[3]),at=r.choice([None]*3+[(r.choice(['main','side']),r.randint(1,3))])))
        elif what<.92:
            sh=[j for j in bits(K) if m.E[j].kind=='share' and m.above(u,j)]
            if sh:
                t=r.choice(sh); honor={}
                for j in bits(K):
                    if r.random()<.7: honor[m.E[j].under]=j
                s.put(u,'unshare',dict(of=t,honor=honor))
        elif bad: s.naughty()
        if r.random()<.04 and bad: s.rival()
    def offer(s,A,c,gs,stand=False):
        """A proposal on main, from A, approved by every live grant that may: an open decision to land."""
        r,m=s.r,s.m; ch=m.line(A); cur=m.manifest(m.chain(A,'main',ch)[0][-1]); n=r.choice('abc')
        change=((n,cur.get(n),r.choice([q for q in (1,2,3,4) if q!=cur.get(n)])),)
        a=[g for g in gs if 'propose' in m.grants[g]['acts']]
        if not a: return None
        p=s.put(r.choice(a),'proposal',dict(commons='main',change=change),A)
        if p is None: return None
        for g in gs:
            if 'rule' in m.grants[g]['acts'] and r.random()<.8: s.put(g,'ruling',dict(target=p,say='approve'),A|m.reach[p])
        return p
    def support(s,q,K,gs,seat):
        """Every grant but those of one seat approves a proposal, from K; gives K with the approvals."""
        r,m=s.r,s.m; out=K
        for g in gs:
            if m.grants[g]['path'][0]!=seat and r.random()<.9:
                i=s.put(g,'ruling',dict(target=q,say='approve'),K)
                if i is not None: out|=m.reach[i]
        return out
    def tighten(s,ch):
        """A charter change that tightens main's rule: one more approval."""
        cur=ch.state.get('rule/main')
        return (('rule/main',cur,('rule',(cur[1] if cur else 1)+s.r.randint(1,2))),)
    def stale(s):
        """An orderer whose chain predates a charter change (P250): it reports an open proposal of main from the line as
        it stands; a charter change, most often of main's rule, lands without seeing that report; perhaps a second orderer
        reports the same block, from the same reach or synced; perhaps the orderer's throwaway share reports it naming
        nothing, and is revoked (round 1's A1); perhaps another proposal lands above it from a synced reach (A2); then a
        checkpoint pins it. The proposal may carry a standing obligation, which binds the one above where the block
        below is matched in its reach, or as final at its pin (P265)."""
        r,m=s.r,s.m; c=s.main(); A=m.on(c); gs,seats=s.live(c)
        ords=[g for g in gs if 'order' in m.grants[g]['acts']]
        if 'main' not in c.pins or len(ords)<2: return
        P=[p for p in bits(A) if m.E[p].kind=='proposal' and m.E[p].body['commons']=='main' and m.open(p,A,c)]
        if not P or r.random()<.7: P=[s.offer(A,c,gs,True)]                     # most often a fresh proposal, approved
        p=P[0] if P[0] is None else r.choice(P)
        if p is None: return
        A=m.on(s.main()); o=r.choice(ords); seat=m.grants[o]['path'][0]; b=s.body('main',A,p,m.E[p].body['change'])
        if b is None: return
        g=None
        if r.random()<.3:                                                    # a throwaway share, made before the report (round 2's F5)
            g=s.put(o,'share',dict(acts=tuple(sorted(m.grants[o]['acts'])),may=False,max=None,at=None),A)
        j=s.put(o,'block',b,A)
        if j is None or j not in m.valid: return
        if g is not None: s.put(g,'block',dict(b,proposal=None),A|m.reach[g])  # its report naming nothing, from before the report
        others=[g for g in ords if m.grants[g]['path'][0]!=seat]
        if not others: return
        v=r.choice(others); ch=m.line(A); change=s.tighten(ch) if r.random()<.6 else s.charter_change(ch,A)
        if change:
            q=s.put(v,'proposal',dict(commons='charter',change=change),A)
            if q is not None:
                K=s.support(q,A|m.reach[q],gs,seat)
                if (K>>j)&1==0:
                    cb=s.body('charter',K,q,change)
                    if cb: s.put(v,'block',cb,K)
        if r.random()<.4:                                                    # a second report of the same block
            w=r.choice(ords)
            if w!=o: s.put(w,'block',b,A if r.random()<.5 else s.all_on(w,s.main()))
        if r.random()<.5:                                                    # another proposal lands above, synced
            c2=s.main(); A2=m.on(c2); q2=s.offer(A2,c2,s.live(c2)[0])
            if q2 is not None:
                w=r.choice(ords); K=s.all_on(w,s.main()); b2=s.body('main',K,q2,m.E[q2].body['change'])
                if b2: s.put(w,'block',b2,K)
        if g is not None: s.put(o,'unshare',dict(of=g,honor={}),A)
        if r.random()<.85:                                                   # a pin, after the change
            z=r.choice(others); c2=s.main(); Z=m.on(c2); cb=s.body('charter',Z,None,())
            if cb: cb['pins']={x:m.chain(Z,x,c2)[0][-1] for x in c2.pins}; s.put(z,'block',cb,Z)
    def rival(s):
        """Two blocks on one commons at once."""
        r,m=s.r,s.m; c=s.main(); A=m.on(c); gs,_=s.live(c); X=r.choice(['main','charter'])
        for _ in range(2):
            u=r.choice(gs); cur=m.manifest(m.chain(A,'main',c)[0][-1]); ch=() if X=='charter' else (('a',cur.get('a'),r.choice([5,6,7])),)
            b=s.body(X,A,None,ch)
            if b: s.put(u,'block',b,K=A,fork=True)
    def naughty(s,who=None):
        """Someone forks, backdates, or plays with an old key, on any line."""
        r,m=s.r,s.m; A=s.all(); gs=who if who is not None else list(m.grants)
        if not gs or not A: return
        u=r.choice(gs); K=s.need(u); ids=list(bits(A))
        for _ in range(r.randint(0,4)):
            x=m.reach[r.choice(ids)]
            if m.line(K|x) is not None: K|=x
        for j in bits(A):
            if m.E[j].under==u and r.random()<.4 and m.line(K|m.reach[j]) is not None: K|=m.reach[j]
        ch=m.line(K); k=r.random(); props=[j for j in bits(K) if m.E[j].kind=='proposal']; fork=r.random()<.8
        if k<.12:
            q=s.charter_change(ch,K)
            if q: s.put(u,'proposal',dict(commons='charter',change=q),K,fork)
        elif k<.4 and props: s.put(u,'ruling',dict(target=r.choice(props),say=r.choice(['approve','veto'])),K,fork)
        elif k<.5: s.put(u,'share',dict(acts=tuple(m.grants[u]['acts']),may=True,max=None,at=None),K,fork)
        elif k<.62:
            if getattr(s,'mute',False): return
            sh=[j for j in bits(A) if m.E[j].kind=='share' and m.above(u,j) and m.line(K|m.reach[j]) is not None]
            if sh: t=r.choice(sh); s.put(u,'unshare',dict(of=t,honor={}),K|m.reach[t],fork)
        else:
            X=r.choice(['charter','main','main','side'])
            if X!='charter' and X not in ch.pins: return
            P=[p for p in props if m.E[p].body['commons']==X]; p=r.choice(P) if P and r.random()<.6 else None
            evs=[j for j in bits(K) if j in m.valid]
            if evs and r.random()<.3: s.put(u,'block',m.E[r.choice(evs)].body,K,fork); return
            if p is not None: change=m.E[p].body['change']
            elif X=='charter': change=()
            else: cur=m.manifest(m.chain(K,X,ch)[0][-1]); change=(('b',cur.get('b'),r.choice([8,9])),)
            b=s.body(X,K,p,change,True)
            if b: s.put(u,'block',b,K,fork)
def plain_open(m,p,R,ch,h):
    """A decision read off the text, the rule a number: full, not carried out below h, and, for every rule entry on the
    span, at least that many live seats with a full approval and no closing veto."""
    X=m.E[p].body['commons']; span=[]; x=ch; chP=m.line(m.reach[p])
    while True:
        span.append(x)
        if x is chP: break
        x=x.up
    rs=[x.state.get('rule/'+X) for x in span]
    if None in rs or m.level(p,R,ch)!=2 or m.done(p,X,R,ch,h): return False
    yes=set()
    for j in bits(R):
        e=m.E[j]
        if e.kind!='ruling' or e.body['target']!=p: continue
        g=m.grants[e.under]['path'][0]; l=m.level(j,R,ch)
        if e.body['say']=='veto' and l>=1: return False
        if e.body['say']=='approve' and l==2 and ch.live.get(g[2])==g: yes.add(g)
    return all(len(yes)>=x[1] for x in rs)
def statuses(m,R,c,S,bad,w,judge=None):
    """Every block's status read again off the text: by its first reports' own judgments, and at its first pin, where a
    first report naming a proposal of its commons left out a charter block changing an entry, judged again as if its
    maker had also cited the last of them, whatever the rule (P250); and at its first pin, each such report judged again
    in its own reach with the blocks below read as final, where one reads otherwise there. The synced judgment reads them
    as final too. Matched only if every judgment made is open: a pin only closes (P265)."""
    judge=judge or (lambda p,Rs,lR,h,j: plain_open(m,p,Rs,lR,h))
    def at(fz,f):
        keep_,keepf=m.memo,m.forced; m.memo={}; m.forced=fz
        try: return f()
        finally: m.forced,m.memo=keepf,keep_
    def differs(j,X,h,pin,every=False):
        """A block below the report reads otherwise in its own reach than at its pin: status, first reports, bare status.
        Only those above X's last pin on the report's own line are compared (P270); every=True compares all, to check that
        the bound loses nothing."""
        r=m.reach[j]&~(1<<j); cr=m.line(r); Rp=pin.reach
        lo=1 if every or cr is None or cr not in m.path(pin) or X not in cr.pins else len(m.back(cr.pins[X]))
        for k,x in enumerate(m.back(pin.pins[X])[lo:h],lo):
            if m.status(r,X,x,cr)!=m.status(Rp,X,x,pin) or set(m.reports(x,k,r,X,cr))!=set(m.reports(x,k,Rp,X,pin)): return True
            if hasattr(m,'bstatus') and any(m.bstatus(r,X,x,cr,q)!=m.bstatus(Rp,X,x,pin,q) for q in ('full','half')): return True
        return False
    for X in c.pins:
        for h,bid in enumerate(m.chain(R,X,c)[0][1:],1):
            line=m.path(c); pin=next((x for x in line[1:] if X in x.pins and bid in m.back(x.pins[X])),None); out=False
            evs=m.reports(bid,h,R,X,c); own=[]
            for j in evs:
                p=m.E[j].body['proposal']; o=m.valid[j][1]
                if pin is not None and p is not None and m.E[p].kind=='proposal' and m.E[p].body['commons']==X:
                    r=m.reach[j]&~(1<<j); cj=m.line(r)
                    d_=differs(j,X,h,pin)
                    if d_!=differs(j,X,h,pin,True): bad('the as-final trigger differs bounded to the unpinned blocks below',w)
                    if d_:
                        S('pinned reports with a block below that reads otherwise at the pin')
                        f_=m.E[p].body['change']==m.E[j].body['change'] and at({('below',r,X):(h,pin.at)},lambda: judge(p,r,cj,h,j))
                        S('pinned reports closed only with the blocks below as final',bool(o) and not f_)
                        o=bool(o) and bool(f_)
                    left=[x for x in line[line.index(cj)+1:line.index(pin)] if not (x.reach>>j)&1]
                    if any(m.E[x.at].body['change'] for x in left):
                        Rs=r
                        for x in left:
                            if m.E[x.at].body['change']: Rs|=x.reach
                        S('pinned reports judged again'); lR=m.line(Rs); prev=m.E[j].body['prev']; fz={('below',Rs,X):(h,pin.at)}
                        S('pinned reports judged again under another rule',lR.state.get('rule/'+X)!=cj.state.get('rule/'+X))
                        for Y in pin.pins:                                     # the chains the pin settles, read off the pins
                            if Y not in lR.pins: continue
                            cY=m.chain(Rs,Y,lR)[0]; stY=m.back(pin.pins[Y])
                            if Y==X:
                                if not (len(cY)>=h and cY[h-1]==prev): fz[(Rs,Y)]=(stY[:h],False)
                            elif cY[:len(stY)]!=stY:
                                top=max(i for i,x in enumerate(stY) if x==G or any(e in m.valid and m.valid[e][0]==x for e in bits(Rs))); fz[(Rs,Y)]=(stY[:top+1],False)
                        if len(fz)>1: S('pinned reports judged on chains the pin settles')
                        if not at(fz,lambda: judge(p,Rs,lR,h,j)): out=True
                own.append(o)
            want='unmatched' if not evs else 'uncertified' if not any(m.valid[j][2] for j in evs) else 'matched' if all(own) and not out else 'unmatched'
            S('pinned blocks unmatched on being judged again',bool(evs) and want=='unmatched' and all(m.valid[j][1] for j in evs))
            if m.status(R,X,bid,c)!=want: bad('a status differs from the text',w)
def ended(m,c,R):
    """Grants that were ended or revoked, read off the events with no help from the model's cuts."""
    out=set()
    for x in m.path(c)[1:]:
        for n,_,_ in m.E[x.at].body['change']:
            if n.startswith('seat/') and n[5:] in x.up.live: out.add(x.up.live[n[5:]])
    for j in bits(R):
        e=m.E[j]
        if e.kind=='unshare' and not isinstance(e.body['of'],tuple) and m.grants[e.body['of']]['sound'] and m.grants[e.under]['sound'] and e.under in m.grants[e.body['of']]['path'][:-1]: out.add(e.body['of'])
    return out
def prefix(a,b): return a==b[:len(a)]
def snap(m,c,R):
    X=[x for x in c.pins]
    return dict(levels={j:m.level(j,R,c) for j in bits(R)},chains={x:m.chain(R,x,c) for x in X},status={(x,b):m.status(R,x,b,c) for x in X for b in m.chain(R,x,c)[0][1:]},open=[j for j in bits(R) if m.E[j].kind=='proposal' and m.open(j,R,c)])
class Book:
    """A world written by hand: each grant's events in a row, each seeing all before it unless told what it saw."""
    def __init__(s,g,M=Model): s.m=M(g,[]); s.last={}
    def all(s): return [i for i,e in enumerate(s.m.E) if e is not None]
    def R(s,seen=None):
        K=0
        for i in (s.all() if seen is None else seen): K|=s.m.reach[i]
        return K
    def put(s,u,kind,body,seen=None,prev=-1):
        m=s.m; t=s.last.get(u) if prev==-1 else prev; seen=s.all() if seen is None else seen
        i=m.admit(Ev(kind,u,m.E[t].seq+1 if t is not None else 0,t,[j for j in seen if j!=t],body))
        if i is not None: s.last[u]=i
        return i
    def propose(s,u,change,X='charter'): return s.put(u,'proposal',dict(commons=X,change=tuple(change)))
    def pass_(s,u,change,X='charter'):
        p=s.propose(u,change,X); s.put(u,'ruling',dict(target=p,say='approve')); return p
    def charter(s,u,change=(),p=None,pins=None):
        m=s.m; K=s.R(); ch=m.line(K); new=m.apply(ch.state,tuple(change))
        pins=dict({Y:m.chain(K,Y,ch)[0][-1] for Y in ch.pins},**(pins or {}))
        return s.put(u,'block',dict(commons='charter',prev=ch.at,change=tuple(change),root=root_of(new),proposal=p,pins=pins))
    def report(s,u,change,p=None,seen=None):
        m=s.m; K=s.R(seen); ch=m.line(K); c=m.chain(K,'main',ch)[0]; new=m.apply(m.manifest(c[-1]),tuple(change))
        return s.put(u,'block',dict(commons='main',height=len(c),prev=c[-1],change=tuple(change),root=root_of(new),outside=None,proposal=p),seen)
    def share(s,u,at=None): return s.put(u,'share',dict(acts=model.ACTS,may=True,max=None,at=at))
    def level(s,i): return s.m.level(i,s.R())
def scenarios(M=Model):
    """Rules the random worlds seldom reach, each built by hand."""
    out=[]; ok=lambda name,v: out.append((name,bool(v))); S=lambda n: ('seat',G,n); s0,s1,s2=S('s0'),S('s1'),S('s2')
    def book(rule=1,seats=('s0','s1','s2')):
        g={'seat/'+x:('seat','k0'+x,model.ACTS) for x in seats}; g.update({'commons/main':('commons',),'rule/charter':('rule',rule),'rule/main':('rule',1)})
        return Book(g,M)
    up=lambda a,b: (('rule/main',('rule',a),('rule',b)),)
    # a charter block makes its own proposal's change, of the charter, and nothing else
    b=book(); p=b.pass_(s0,up(1,2)); q=b.pass_(s0,(('a',None,1),),'main')
    ok('a charter block makes only its proposal\'s change',b.charter(s0,up(1,3),p) is None and b.charter(s0,(('a',None,1),),q) is None and b.charter(s0,up(1,2),p) in b.m.blocks)
    # a checkpoint keeps the charter it has, adoptable or not
    b=book(3,('s0','s1'))
    ok('a checkpoint needs no adoptable charter',b.charter(s0) in b.m.blocks)
    # ended/ names a seat ended by that change or before, under its own name, and honors only that seat's events
    b=book(); e0=b.propose(s0,(('a',None,1),),'main'); e1=b.propose(s1,(('a',None,2),),'main'); end=('seat/s1',b.m.root.state['seat/s1'],None)
    bad=[b.pass_(s0,c) for c in ([('ended/s1',None,('ended',s1,((s1,e1),)))],[end,('ended/s2',None,('ended',s1,((s1,e1),)))],[end,('ended/s1',None,('ended',s1,((s1,e0),)))])]
    good=b.pass_(s0,[end,('ended/s1',None,('ended',s1,((s1,e1),)))])
    ok('ended/ names its own ended seat, and that seat\'s events',all(b.charter(s0,b.m.E[p].body['change'],p) is None for p in bad) and b.charter(s0,b.m.E[good].body['change'],good) in b.m.blocks)
    # a pin needs a full report: one whose reporter was revoked, honoring nothing, can't be pinned
    b=book(); q=b.share(s0); r=b.report(q,(('a',None,1),)); b.put(s0,'unshare',dict(of=q,honor={}))
    ok('nothing pins a block nobody stands behind',r in b.m.valid and b.charter(s0,pins={'main':b.m.valid[r][0]}) is None and b.charter(s0) in b.m.blocks)
    # a share that ends at height 1 honors what every first report of that block reached, not what any did
    b=book(); g=b.share(s0,('main',1)); before=b.all(); e=b.propose(g,(('z',None,1),),'main')
    r0=b.report(s0,(('a',None,1),)); r1=b.report(s1,(('a',None,1),),seen=before)
    ok('an ending block honors what all its first reports reached',r0 in b.m.valid and r1 in b.m.valid and b.m.valid[r0][0]==b.m.valid[r1][0] and b.level(e)==1)
    # it ends at any block at or above its height: here only one at height 2 stands undropped
    b=book(); q=b.share(s0); g=b.share(s0,('main',1)); e=b.propose(g,(('z',None,1),),'main')
    r1=b.report(q,(('a',None,1),)); r2=b.report(s0,(('a',1,2),)); b.put(s0,'unshare',dict(of=q,honor={}))
    ok('a share ends at blocks above its height too',r2 in b.m.valid and b.m.chain(b.R(),'main')[0][1:]==[b.m.valid[r1][0],b.m.valid[r2][0]] and b.level(e)==1)
    # an ended seat's late revocation is itself dropped: it settles no fork, ends no halt, and takes back no report's status
    def late(make,pins=None):
        b=book(); g=b.share(s1); x=make(b,g); p=b.pass_(s0,[('seat/s1',b.m.root.state['seat/s1'],None)])
        c=b.charter(s0,b.m.E[p].body['change'],p,pins); j=b.put(s1,'unshare',dict(of=g,honor=x[0]))
        return b,c in b.m.blocks and j is not None and b.m.firmly(j,b.R(),b.m.line(b.R())),x[1:]
    def fork(b,g):
        e0=b.propose(g,(('z',None,1),),'main'); ea=b.propose(g,(('z',None,2),),'main'); eb=b.put(g,'proposal',dict(commons='main',change=(('z',None,3),)),prev=e0)
        return {g:ea},ea,eb
    b,fine,(ea,eb)=late(fork)
    ok('a late revocation settles no fork',fine and eb is not None and b.level(ea)==1)
    def rivals(b,g):
        before=b.all(); ra=b.report(g,(('a',None,1),),seen=before); rb=b.report(s0,(('a',None,2),),seen=before); return {},ra,rb
    b,fine,(ra,rb)=late(rivals,{'main':G})
    ok('a late revocation ends no halt',fine and ra in b.m.valid and rb in b.m.valid and b.m.chain(b.R(),'main')==([G],True))
    def first(b,g):
        p=b.pass_(s0,(('a',None,1),),'main'); ra=b.report(g,(('a',None,1),),p); rb=b.put(s0,'block',dict(b.m.E[ra].body,proposal=None)); return {},ra,rb
    b,fine,(ra,rb)=late(first,{'main':G})
    ok('a late revocation takes back no report\'s status',fine and ra in b.m.valid and rb in b.m.valid and b.m.status(b.R(),'main',b.m.valid[ra][0])=='matched')
    # a report names a proposal it matches only if it makes that proposal's change
    b=book(); p=b.pass_(s0,(('a',None,1),),'main'); r=b.report(s0,(('a',None,2),),p)
    ok('a report of another change matches nothing',r in b.m.valid and b.m.status(b.R(),'main',b.m.valid[r][0])=='unmatched')
    # a change made, undone, and proposed again after that can be made again
    b=book()
    for x,y in ((1,2),(2,1)): p=b.pass_(s0,up(x,y)); b.charter(s0,up(x,y),p)
    p=b.pass_(s0,up(1,2))
    ok('a change undone can be made again',b.m.line(b.R()).height==2 and b.m.open(p,b.R()) and b.charter(s0,up(1,2),p) in b.m.blocks)
    # an event lists at most 64 others it has seen (formats section 3): 65 is no event, 64 is one
    b=book(); xs=[b.propose(s1,(('n%d'%i,None,1),),'main') for i in range(65)]
    ok('an event that lists 65 events it has seen is none',b.put(s0,'proposal',dict(commons='main',change=(('a',None,1),)),seen=xs) is None and b.put(s0,'proposal',dict(commons='main',change=(('a',None,1),)),seen=xs[1:]) is not None)
    # ---- draft 6: a report judged again at its block's first pin, under every rule on its proposal's span (P250, P251)
    st=lambda b,j: b.m.status(b.R(),'main',b.m.valid[j][0])
    on=lambda b,j: b.m.valid[j][0] in b.m.chain(b.R(),'main')[0]
    def stale(n,approvers=(s0,),also=None):
        """A600 (round 4's H2): s0 proposes on main and approves; the charter tightens rule/main from 1 to n; s0, which
        hasn't read the change, reports its block; a checkpoint pins it."""
        b=book(); p=b.propose(s0,(('a',None,1),),'main')
        for u in approvers: b.put(u,'ruling',dict(target=p,say='approve'))
        before=b.all(); q=b.pass_(s1,up(1,n)); c=b.charter(s1,up(1,n),q)
        if also: also(b)
        j=b.report(s0,(('a',None,1),),p,seen=before); pre=st(b,j); pin=b.charter(s2); return b,j,c,pre,pin
    for n in (2,9):
        b,j,c,pre,pin=stale(n); R=b.R()
        ok('A600 a report that hasn\'t read the change of main\'s rule to %d: matched in its own reach, unmatched at its pin, on the chain, and the same from every later reach'%n,
           None not in (c,pin) and pre=='matched' and st(b,j)=='unmatched' and on(b,j) and b.m.first_pin('main',b.m.valid[j][0],b.m.line(R)).at==pin and b.charter(s1) in b.m.blocks and st(b,j)=='unmatched')
    b,j,c,pre,pin=stale(2,(s0,s1))
    ok('A600 the same report meeting the tighter rule stays matched at its pin',None not in (c,pin) and pre==st(b,j)=='matched')
    # A601: loosening helps no proposal in flight: p made under count 2, one approval, landed after a change to count 1
    b=book(); b.charter(s1,up(1,2),b.pass_(s1,up(1,2))); p=b.propose(s0,(('a',None,1),),'main'); b.put(s0,'ruling',dict(target=p,say='approve'))
    c=b.charter(s1,up(2,1),b.pass_(s1,up(2,1))); j=b.report(s0,(('a',None,1),),p)
    q=b.propose(s0,(('b',None,1),),'main'); b.put(s0,'ruling',dict(target=q,say='approve')); k=b.report(s0,(('b',None,1),),q)
    ok('A601 a proposal made under a stricter rule and landed after a loosening must meet both: unmatched; one made after the loosening needs one approval',
       None not in (c,j,k) and st(b,j)=='unmatched' and st(b,k)=='matched' and not b.m.open(p,b.R()))
    # A602: a proposal spanning several changes: count 1, then 3, then 1 again; and main's rule removed and restored
    for chg in ((up(1,3),up(3,1)),((('rule/main',('rule',1),None),),(('rule/main',None,('rule',1)),))):
        for k_ in (2,3):
            b=book(seats=('s0','s1','s2','s3')); p=b.propose(s0,(('a',None,1),),'main')
            for u in (s0,s1,s2)[:k_]: b.put(u,'ruling',dict(target=p,say='approve'))
            cs=[b.charter(s1,x,b.pass_(s1,x)) for x in chg]; j=b.report(s0,(('a',None,1),),p)
            want='matched' if k_==3 and chg[0]==up(1,3) else 'unmatched'
            ok('A602 a proposal spanning %s, %d approvals: %s'%('count 1, 3, 1' if chg[0]==up(1,3) else 'main\'s rule removed and restored',k_,want),None not in cs and j is not None and st(b,j)==want)
    # A603: an ending by block fires whatever the status: a share of s0 ending at main's height 1 is cut by the stale
    # report's block, matched before its pin and unmatched after
    out3=[]
    def tick(b):
        g=b.share(s2,('main',1)); out3.append(g)
    b,j,c,pre,pin=stale(2,also=tick); g=out3[0]; e=b.propose(g,(('z',None,1),),'main')
    ok('A603 an ending by block fires at a block unmatched at its pin, as before it',None not in (c,pin,g,e) and pre=='matched' and st(b,j)=='unmatched' and b.level(e)==0 and b.m.cuts(g,b.R(),b.m.line(b.R())))
    # A604: a left-out change that ends an approver: judged again without its vote
    b=book(); b.charter(s1,up(1,2),b.pass_(s1,up(1,2))); p=b.propose(s0,(('a',None,1),),'main'); b.put(s0,'ruling',dict(target=p,say='approve')); b.put(s2,'ruling',dict(target=p,say='approve'))
    before=b.all(); q=b.pass_(s1,(('seat/s2',b.m.root.state['seat/s2'],None),)); c=b.charter(s1,(('seat/s2',b.m.root.state['seat/s2'],None),),q)
    j=b.report(s0,(('a',None,1),),p,seen=before); pre=st(b,j); pin=b.charter(s1)
    ok('A604 a left-out ending of an approver: matched in its own reach, unmatched at the pin, where the ended seat\'s vote is gone',None not in (c,j,pin) and pre=='matched' and st(b,j)=='unmatched')
    # A605: no report shields another: a co-report that read the change and a later approval is matched in its own reach;
    # the stale one still sinks the block at the pin
    b=book(); p=b.propose(s0,(('a',None,1),),'main'); b.put(s0,'ruling',dict(target=p,say='approve')); b.put(s1,'ruling',dict(target=p,say='approve'))
    before=b.all(); c=b.charter(s1,up(1,3),b.pass_(s1,up(1,3))); b.put(s2,'ruling',dict(target=p,say='approve'))
    j=b.report(s0,(('a',None,1),),p,seen=before); k=b.put(s2,'block',b.m.E[j].body,seen=[x for x in b.all() if x!=j]); pre=st(b,j); pin=b.charter(s1)
    ok('A605 a stale report beside a synced one that meets the tighter rule: matched before the pin, unmatched at it',None not in (c,j,k,pin) and k in b.m.valid and b.m.valid[k][1] and pre=='matched' and st(b,j)=='unmatched')
    # A606: a left-out checkpoint judges nothing again; a left-out change of another entry judges it again, the same
    for x in ((),(('note',None,('note',1)),)):
        b=book(); p=b.propose(s0,(('a',None,1),),'main'); b.put(s0,'ruling',dict(target=p,say='approve')); before=b.all()
        c=b.charter(s1,x,b.pass_(s1,x) if x else None); j=b.report(s0,(('a',None,1),),p,seen=before); pin=b.charter(s2)
        js=b.m.pin_judgments(b.m.reports(b.m.valid[j][0],1,b.R(),'main',b.m.line(b.R())),'main',1,b.m.line(b.R()))
        ok('A606 a left-out %s: %s, matched'%('note' if x else 'checkpoint','judged again' if x else 'not judged again'),None not in (c,j,pin) and st(b,j)=='matched' and len(js)==(1 if x else 0))
    # A607: a block unmatched at its pin carries nothing out
    b,j,c,pre,pin=stale(2); p=b.m.E[j].body['proposal']; R=b.R(); ch=b.m.line(R)
    ok('A607 the proposal of a block unmatched at its pin is not carried out by it',pre=='matched' and st(b,j)=='unmatched' and not b.m.done(p,'main',R,ch))
    # A608: two left-out changes, count 1 to 2, then to 3; two approvals. Synced with the last, so judged under every rule
    # on the span: unmatched; synced with the first alone it would pass
    b=book(); p=b.propose(s0,(('a',None,1),),'main'); b.put(s0,'ruling',dict(target=p,say='approve')); b.put(s1,'ruling',dict(target=p,say='approve'))
    before=b.all(); cs=[b.charter(s1,x,b.pass_(s1,x)) for x in (up(1,2),up(2,3))]; j=b.report(s0,(('a',None,1),),p,seen=before); pre=st(b,j); pin=b.charter(s2)
    ok('A608 a report that left out two tightenings is judged as if synced with the last: unmatched',None not in cs+[j,pin] and pre=='matched' and st(b,j)=='unmatched')
    # A609: a stale report of a block the pin doesn't follow: no first pin, not judged again (verdicts A144)
    b=book(); p=b.propose(s0,(('a',None,1),),'main'); b.put(s0,'ruling',dict(target=p,say='approve')); before=b.all()
    c=b.charter(s1,up(1,2),b.pass_(s1,up(1,2))); j=b.report(s0,(('a',None,1),),p,seen=before)
    k=b.report(s1,(('a',None,2),),None,seen=[x for x in b.all() if x!=j]); bj,bk=b.m.valid[j][0],b.m.valid[k][0]
    pin=b.charter(s2,pins={'main':bk}); R=b.R(); ch=b.m.line(R)
    ok('A609 a stale report of a block off the chain its pin settles is not judged again: matched',None not in (c,j,k,pin) and bj not in b.m.chain(R,'main')[0] and b.m.status(R,'main',bj,ch)=='matched' and b.m.first_pin('main',bj,ch) is None)
    # A610: a co-report the left-out change holds: the stale report is judged as of the block before, not on a chain
    # that already holds its block, so it isn't carried out by its own block
    b=book(); p=b.propose(s0,(('a',None,1),),'main'); b.put(s0,'ruling',dict(target=p,say='approve')); before=b.all()
    k=b.report(s1,(('a',None,1),),p); c=b.charter(s2,(('note',None,('note',1)),),b.pass_(s2,(('note',None,('note',1)),)),{'main':G})   # holds k, pins nothing new
    j=b.put(s0,'block',b.m.E[k].body,seen=before); pin=b.charter(s2)
    ok('A610 a stale co-report, its left-out change holding the other report, is judged as of the block before: matched',None not in (k,c,j,pin) and j in b.m.valid and b.m.valid[j][0]==b.m.valid[k][0] and st(b,j)=='matched' and len(b.m.pin_judgments(b.m.reports(b.m.valid[j][0],1,b.R(),'main',b.m.line(b.R())),'main',1,b.m.line(b.R())))==1)
    # A611: two stale reports of one block, both judged again: one meets the tighter rule, the other doesn't; no report
    # shields another
    b=book(); p=b.propose(s0,(('a',None,1),),'main'); b.put(s0,'ruling',dict(target=p,say='approve')); one=b.all()
    c=b.charter(s2,up(1,2),b.pass_(s2,up(1,2))); a1=b.put(s1,'ruling',dict(target=p,say='approve'),seen=one)
    j=b.report(s1,(('a',None,1),),p,seen=one+[a1]); k=b.put(s0,'block',b.m.E[j].body,seen=one); pin=b.charter(s2)
    js=dict(b.m.pin_judgments(b.m.reports(b.m.valid[j][0],1,b.R(),'main',b.m.line(b.R())),'main',1,b.m.line(b.R())))
    ok('A611 two stale reports of one block, judged again, one open and one closed: unmatched',None not in (c,j,k,pin) and len(js)==2 and js[j]['open'] and not js[k]['open'] and st(b,j)=='unmatched')
    # ---- draft 9, from round 3 (P265)
    # A696 (round 3's R3, carried out once, in this model): s1 lands p1 (b1); s0's throwaway share reports b1 naming
    # nothing; s1 lands a revert (b2); s0 lands p1 again (b3) from its reach, where b1 is unmatched; the share revoked;
    # a checkpoint. b1 ends matched and carries p1 out, so b3, judged again with it as final, is unmatched
    b=book(); m=b.m; g0=b.put(s0,'share',dict(acts=model.ACTS,may=True,max=None,at=None)); g=b.put(g0,'share',dict(acts=model.ACTS,may=False,max=None,at=None))
    p1=b.pass_(s2,(('x',None,1),),'main'); before=b.all(); k1=b.report(s1,(('x',None,1),),p1); g1=b.put(g,'block',dict(m.E[k1].body,proposal=None),seen=before)
    q=b.pass_(s2,(('x',1,None),),'main'); k2=b.report(s1,(('x',1,None),),q); k3=b.report(s0,(('x',None,1),),p1); rv=b.put(g0,'unshare',dict(of=g,honor={})); pin=b.charter(s2)
    ok('A696 a proposal carried out by a block that ends matched is not carried out again: b3 unmatched at its pin',None not in (g1,k2,k3,rv,pin) and (st(b,k1),st(b,k2),st(b,k3))==('matched','matched','unmatched'))
    # A694 (round 3's blind B7): carried out once, its second clause. p saw a report of b, by a share later revoked, and a
    # first report of b names p: carried out
    b=book(); m=b.m; g=b.share(s0); r0=b.put(g,'block',dict(commons='main',height=1,prev=G,change=(('a',None,1),),root=root_of({'a':1}),outside=None,proposal=None))
    p=b.pass_(s1,(('a',None,1),),'main'); r1=b.put(s1,'block',dict(m.E[r0].body,proposal=p)); b.put(s0,'unshare',dict(of=g,honor={})); R=b.R(); ch=m.line(R)
    ok('A694 a proposal that saw its block reported is carried out where a first report of that block names it',None not in (r0,p,r1) and st(b,r1)=='matched' and (m.reach[p]>>r0)&1 and m.done(p,'main',R,ch))
    return out
def check(M,worlds,seed,stats=None,stop=True,only=None):
    fails={}
    def bad(k,w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
    S=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n) if stats is not None else None
    def grown():
        for w in (only or range(worlds)):
            r=random.Random(seed*100003+w); W=World(r,M); dirty=r.random()<.6; W.dirty=dirty
            for _ in range(r.randint(10,50)): W.step(dirty)
            yield w,r,W
        for w in ([] if only else range(worlds//4)):                       # stale worlds: orderers behind a charter change (P250)
            r=random.Random(seed*100019+w); W=World(r,M); dirty=r.random()<.6; W.dirty=dirty
            for _ in range(r.randint(10,40)): W.step(dirty)
            for _ in range(r.randint(1,3)): W.stale()
            S('stale worlds'); yield 100000+w,r,W                       # numbered from 100000
    for w,r,W in grown():
        m=W.m; ls=m.leaves(); S('events',sum(e is not None for e in m.E)); S('refused',sum(e is None for e in m.E)); S('lines',len(ls)); S('worlds forked',len(ls)>1)
        c=W.main() if r.random()<.7 else r.choice(ls); R=m.on(c); now=snap(m,c,R); path=m.path(c)
        S('charter blocks',c.height); S('checkpoints',sum(m.E[x.at].body['proposal'] is None for x in path[1:])); S('seats ended',sum(len(x.ends) for x in path[1:]))
        for (x,b),v in now['status'].items(): S('%s'%v)
        statuses(m,R,c,S,bad,w)                                                  # P0b every status, read again off the text
        S('halted',sum(h for _,h in now['chains'].values())); S('pinned',sum(len(m.back(p))-1 for p in c.pins.values())); 
        for l in now['levels'].values(): S('level %d'%l)
        # P0 plainly: no two full events at one place of a chain; nothing a live seat never vouched for is full after its grant ended
        dead=ended(m,c,R); spot={}
        for j in bits(R):
            if now['levels'][j]==2:
                k=(m.E[j].under,m.E[j].seq)
                if k in spot: bad('two full branches',w)
                spot[k]=j
        for j in bits(R):
            g=m.grants[m.E[j].under]
            for q in g['path']:
                if q in dead:
                    if isinstance(q,tuple): said=[next(x for x in path[1:] if x.up.live.get(q[2])==q and any(n=='seat/'+q[2] for n,_,_ in m.E[x.at].body['change'])).reach]
                    else: said=[set(m.E[o].body['honor'].items()) for o in bits(R) if m.E[o].kind=='unshare' and m.E[o].body['of']==q]
                    for h in said:
                        ok=(h>>j)&1 if isinstance(h,int) else any(gr==m.E[j].under and (m.reach[l]>>j)&1 for gr,l in h) or any(not isinstance(j,tuple) and j in m.grants[gr]['path'] if not isinstance(gr,tuple) else False for gr,_ in h)
                        if now['levels'][j]==2 and not ok: bad('full after its grant ended, unhonored',w)
                    if now['levels'][j]>0 and isinstance(q,tuple) and j not in m.blocks and (m.reach[j]>>next(x for x in path[1:] if x.up.live.get(q[2])==q and any(n=='seat/'+q[2] for n,_,_ in m.E[x.at].body['change'])).at)&1: bad('acted after seeing its end',w)
            if not dead and now['levels'][j]==0 and m.E[j].covered and all(not isinstance(q,int) or m.grants[q]['at'] is None and m.level(q,R,c)>0 for q in g['path']): bad('worth nothing for no reason',w)
            # an ended seat's own work that its plain ending reached, on an unbranched chain
            if now['levels'][j]<1 and m.E[j].covered and len(g['path'])==1 and g['path'][0] in dead:
                x=next(x for x in path[1:] if x.up.live.get(g['path'][0][2])==g['path'][0] and any(n=='seat/'+g['path'][0][2] for n,_,_ in m.E[x.at].body['change']))
                if (x.reach>>j)&1: bad('what an ending reached is worth nothing',w)
        # P1 the charter is fixed. A smaller reach has a prefix of it, of every pinned chain, and the same status of what's pinned
        for i in r.sample(list(bits(R)),min(6,bin(R).count('1'))):
            q=m.reach[i]; cq=m.line(q)
            if cq is None or not prefix([x.at for x in m.path(cq)],[x.at for x in path]): bad('charter not a prefix',w); continue
            for x,pin in cq.pins.items():
                a=m.back(pin); b=now['chains'][x][0]
                if not prefix(a,b): bad('a pinned block moved',w)
                for y in a[1:]:
                    if m.status(q,x,y,cq)!=now['status'].get((x,y)): bad('a pinned status changed',w)
        # P2 every charter block met the rule before it, counted plainly, and no veto its maker had seen was still closing
        for x in path[1:]:
            e=m.E[x.at]; up=x.up; seat=m.grants[e.under]['path'][0]
            if up.live.get(seat[2])!=seat or 'order' not in up.state['seat/'+seat[2]][2]: bad('a charter block by who may not',w)
            p=e.body['proposal']
            if p is not None and any(m.E[y.at].body['change']==e.body['change'] and not (m.reach[p]>>y.at)&1 for y in path[1:] if y.height<x.height): bad('a proposal carried out twice',w)
            if p is None:
                if x.state!=up.state: bad('a checkpoint changed something',w)
                continue
            y={m.grants[m.E[o].under]['path'][0] for o in bits(m.reach[x.at]) if m.E[o].kind=='ruling' and m.E[o].body['target']==p and m.E[o].body['say']=='approve'}
            if len({g for g in y if up.live.get(g[2])==g})<up.state['rule/charter'][1]: bad('charter moved without its rule',w)
            if m.E[p].body['change']!=e.body['change'] or m.E[p].body['commons']!='charter': bad('charter moved by another proposal',w)
            v=[o for o in bits(m.reach[x.at]) if m.E[o].kind=='ruling' and m.E[o].body['target']==p and m.E[o].body['say']=='veto' and m.grants[m.E[o].under]['path'][0]==m.E[o].under and up.live.get(m.E[o].under[2])==m.E[o].under]
            if any(m.E[o].covered for o in v): bad('a veto from a live seat ignored',w)
        # P3 someone can always go on: a live seat with its own chain unforked, knowing all of the line, makes a checkpoint
        ok=[g for g in c.live.values() if 'order' in m.grants[g]['acts'] and m.branch(g,R,c) is None]
        if ok:
            S('went on'); N=len(m.E); t=[j for j in bits(R) if m.E[j].under==ok[0]]; t=max(t,key=lambda j:m.E[j].seq) if t else None
            b=W.body('charter',R,None,()); b['pins']={x:m.chain(R,x,c)[0][-1] for x in c.pins}; heads=[j for j in bits(R) if not any(o!=j and (m.reach[o]>>j)&1 for o in bits(R))]
            i=m.admit(Ev('block',ok[0],m.E[t].seq+1 if t is not None else 0,t,heads,b))
            if i is None: bad('nobody can go on',w)
            else:
                d=m.blocks[i]; R2=m.on(d); after=snap(m,d,R2)
                for x in c.pins:
                    if not prefix(m.back(c.pins[x]),after['chains'][x][0]): bad('a pin was lost',w)
        # P4 every ended or revoked key on a line, all colluding, on any line, changes nothing on it
        gone=ended(m,c,R); quiet=r.random()<.5; W.mute=quiet
        under=lambda g: any(q in gone for q in m.grants[g]['path'])
        if gone:
            S('attacked'); n0=len(m.E)
            for _ in range(14): W.naughty([g for g in m.grants if under(g)])
            N=m.on(c); S('attacks',sum(e is not None for e in m.E[n0:])); S('attacks on the line',bin(N&~R).count('1')); then=snap(m,c,N)
            mine={j for j in bits(N) if under(m.grants[m.E[j].under]['path'][-1])}
            for j in bits(R):
                x,y=now['levels'][j],then['levels'][j]
                if x!=y and not(not quiet and j in mine and (x,y)==(2,1)): bad('attack changed a level',w); break
            for j in bits(N&~R):
                if then['levels'][j]>0: bad('attack event counts',w); break
            for x in c.pins:
                a,b=now['chains'][x],then['chains'][x]
                if a!=b and (quiet or not prefix(b[0],a[0]) or b[1] and not a[1]): bad('attack moved a commons',w)
            if any(then['status'].get(k,v)!=v for k,v in now['status'].items()): bad('attack changed a status',w)
            o=set(j for j in then['open'] if (R>>j)&1); o0=set(now['open'])
            if o-o0 or quiet and o0-o: bad('attack opened or closed a decision',w)
        # P4b someone who knows about the endings then cites everything: still nothing
        if gone and ok and quiet:
            g=ok[0]; N=m.on(c); t=[j for j in bits(N) if m.E[j].under==g]; t=max(t,key=lambda j:m.E[j].seq) if t else None
            know=R|(m.reach[t] if t is not None else 0)
            heads=[j for j in bits(N) if not any(o!=j and (m.reach[o]>>j)&1 for o in bits(N))]
            before=snap(m,c,N)
            k=m.admit(Ev('proposal',g,m.E[t].seq+1 if t is not None else 0,t,heads,dict(commons='main',change=(('z',None,1),))))
            if k is not None and m.reach[k]&R==R and all((m.reach[k]>>x)&1 for x in ()):
                S('cited everything'); N2=m.on(c); after=snap(m,c,N2)
                for j in bits(N&~R):
                    if after['levels'][j]>0: bad('citing revived an ended key',w); break
        # P4c what closed in a charter block's reach closes for good, whoever does what, live or not
        C=[j for j in bits(R) if any((x.reach>>j)&1 and m.level(j,x.reach,x)>0 for x in path[1:] if x.reach!=R)]
        if C:
            S('held closed')
            for _ in range(10): W.mute=False; W.naughty()
            N=m.on(c)
            if any(m.level(j,N,c)==0 for j in C): bad('erased what closed where the charter reached it',w)
        # P5 a seat, live, can't erase its own sessions' vetoes that another seat cited
        now=snap(m,c,m.on(c)); R=m.on(c)
        V=[j for j in bits(R) if m.E[j].kind=='ruling' and m.E[j].body['say']=='veto' and now['levels'][j]>=1]
        if V:
            j=r.choice(V); seat=m.grants[m.E[j].under]['path'][0]
            cited=[k for k in bits(R) if k>j and (m.reach[k]>>j)&1 and m.grants[m.E[k].under]['path'][0]!=seat and m.full(k,R,c) and m.could(k,j)]
            if cited and not m.grants[m.E[j].under].get('x') and all(m.grants[q]['at'] is None for q in m.grants[m.E[j].under]['path'][1:]):
                S('erasures tried')
                for _ in range(8): W.naughty([g for g in m.grants if m.grants[g]['path'][0]==seat])
                N=m.on(c)
                if m.level(j,N,c)==0: bad('a cited veto was erased',w)
        if stop and fails: break
    return fails
if __name__=='__main__':
    import os
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order (round 2's F6)
    sc=scenarios(); print('scenarios: %d of %d hold'%(sum(v for _,v in sc),len(sc)),[n for n,v in sc if not v])
    st={}; f=check(Model,int(sys.argv[1]),int(sys.argv[2]) if len(sys.argv)>2 else 1,st,stop=False); f['worlds']=f.get('worlds',[])[:8]; print(f); print(st)
