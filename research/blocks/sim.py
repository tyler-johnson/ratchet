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
def check(M,worlds,seed,stats=None,stop=True,only=None):
    fails={}
    def bad(k,w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
    S=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n) if stats is not None else None
    for w in (only or range(worlds)):
        r=random.Random(seed*100003+w); W=World(r,M); dirty=r.random()<.6; W.dirty=dirty
        for _ in range(r.randint(10,50)): W.step(dirty)
        m=W.m; ls=m.leaves(); S('events',sum(e is not None for e in m.E)); S('refused',sum(e is None for e in m.E)); S('lines',len(ls)); S('worlds forked',len(ls)>1)
        c=W.main() if r.random()<.7 else r.choice(ls); R=m.on(c); now=snap(m,c,R); path=m.path(c)
        S('charter blocks',c.height); S('checkpoints',sum(m.E[x.at].body['proposal'] is None for x in path[1:])); S('seats ended',sum(len(x.ends) for x in path[1:]))
        for (x,b),v in now['status'].items(): S('%s'%v)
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
    st={}; f=check(Model,int(sys.argv[1]),int(sys.argv[2]) if len(sys.argv)>2 else 1,st,stop=False); f['worlds']=f.get('worlds',[])[:8]; print(f); print(st)
