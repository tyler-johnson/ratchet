"""Draft 3 authority rules: kernel, independent oracle, properties, and mutants that must be caught.
One chain per grant. Level of an event in a view: 2 full, 1 closing only, 0 none.
Cap = ((action lo,hi),(name lo,hi)). 'share','open' open things; 'close' closes; 'unshare' always stands."""
import random, sys
KERNEL = '''
def inside(c,p): return p[0][0]<=c[0][0] and c[0][1]<=p[0][1] and p[1][0]<=c[1][0] and c[1][1]<=p[1][1]
class Kernel:
    def __init__(s,seats,evs):
        s.seats=seats; s.E={}; s.cl={}; s.lv={}; s.ok={}
        for e in evs:
            if s.admit(e): s.E[e.id]=e
        evs=list(s.E.values())
        at={}
        for e in evs: at.setdefault((e.under,e.seq),set()).add(e.id)
        s.fork={}
        for (u,q),ids in at.items():
            if len(ids)>1: s.fork[u]=min(q,s.fork.get(u,q))
        s.rev={}
        for e in evs:
            if e.kind=='unshare' and s.above(e): s.rev.setdefault(e.of,[]).append(e)
    def refs(s,e):
        out=list(e.seen)+([e.prev] if e.prev else [])+([e.under] if e.under not in s.seats else [])
        if e.kind=='unshare': out+=[e.of]+[g for g in e.honor if g not in s.seats]+list(e.honor.values())
        return out
    def admit(s,e):
        if not all(i in s.E for i in s.refs(e)): return False
        if e.under not in s.seats and s.E[e.under].kind!='share': return False
        if e.prev is None: return e.seq==0
        q=s.E[e.prev]
        return q.under==e.under and q.seq==e.seq-1
    def closure(s,i):
        if i not in s.cl:
            out=set(); st=[i]
            while st:
                j=st.pop()
                if j in out or j not in s.E: continue
                out.add(j); st+=s.refs(s.E[j])
            s.cl[i]=out
        return s.cl[i]
    def path(s,u):
        out=[]
        while u not in s.seats:
            e=s.E.get(u)
            if e is None or e.kind!='share' or len(out)>=16: return None
            out.append(e); u=e.under
        return [u]+out[::-1]
    def caps(s,g): return s.seats[g] if g in s.seats else s.E[g].caps
    def struct(s,e):
        if e.id in s.ok: return s.ok[e.id]
        s.ok[e.id]=r=s._struct(e); return r
    def _struct(s,e):
        p=s.path(e.under)
        if p is None: return False
        if not all(s.struct(x) for x in p[1:]): return False
        if e.under in s.E:
            g=s.E[e.under]
            if g.max is not None and e.seq>=g.max: return False
            if e.kind=='share' and (not g.may or g.max is not None): return False
        mine=s.caps(e.under)
        return all(any(inside(c,m) for m in mine) for c in e.caps)
    def above(s,u):
        t=s.E.get(u.of)
        if t is None or t.kind!='share' or not s.struct(t): return False
        p=s.path(t.id); ids=[p[0]]+[x.id for x in p[1:-1]]
        return u.under in ids
    def honored(s,r,e):
        h=r.honor.get(e.under); h=s.E.get(h) if h else None
        while h is not None:
            if h.id==e.id: return True
            h=s.E.get(h.prev) if h.prev else None
        return False
    def level(s,i):
        if i in s.lv: return s.lv[i]
        if i not in s.E: return 0
        e=s.E[i]
        if not s.struct(e): s.lv[i]=0; return 0
        if e.kind=='unshare': s.lv[i]=2 if s.above(e) else 0; return s.lv[i]
        p=s.path(e.under); l=2; lifted=False
        for x in p[1:]:
            l=min(l,s.level(x.id))
            for r in s.rev.get(x.id,()):
                if s.honored(r,e): lifted=True
                elif e.id in s.closure(r.id): l=min(l,1)
                else: l=0
        if e.under in s.fork and e.seq>=s.fork[e.under] and not lifted: l=min(l,1)
        s.lv[i]=l; return l
'''
class Ev:
    n=0
    def __init__(s,kind,under,seq,prev,seen,caps=(),of=None,honor=None,max=None,may=True):
        Ev.n+=1; s.id='e%d'%Ev.n; s.kind=kind; s.under=under; s.seq=seq; s.prev=prev; s.seen=tuple(seen); s.caps=list(caps); s.of=of; s.honor=honor or {}; s.max=max; s.may=may
def load(src):
    ns={}; exec(src,ns); return ns['Kernel']
# ---------------- oracle: written from the prose, fixpoint over relations, no shared helpers
def oracle(seats,evs):
    names=lambda e: {x for x in [*e.seen,e.prev,e.under,*( [e.of,*e.honor.keys(),*e.honor.values()] if e.kind=='unshare' else [])] if x is not None and x not in seats}
    every=list(evs); by={e.id:e for e in evs}
    while True:                                  # throw out what isn't an event until nothing changes
        bad={i for i,e in by.items() if names(e)-set(by)
             or (e.under in by and by[e.under].kind!='share')
             or (e.seq!=0 if e.prev is None else e.prev in by and (by[e.prev].under,by[e.prev].seq+1)!=(e.under,e.seq))}
        if not bad: break
        for i in bad: del by[i]
    evs=list(by.values()); par={e.id:names(e) for e in evs}
    anc={i:{i}|par[i] for i in by}; ch=True
    while ch:
        ch=False
        for i in anc:
            n=set().union(*[anc[j] for j in anc[i]])
            if not n<=anc[i]: anc[i]|=n; ch=True
    cells=lambda cs:{(a,n) for c in cs for a in range(*c[0]) for n in range(*c[1])}
    def single(c,parents):                       # inside ONE parent, empties judged by their corners
        return any(q[0][0]<=c[0][0] and c[0][1]<=q[0][1] and q[1][0]<=c[1][0] and c[1][1]<=q[1][1] for q in parents)
    good=set(); depth={}
    for _ in range(len(evs)+1):
        for e in evs:
            if e.id in good: continue
            if e.under in seats: caps=seats[e.under]; g=None; d=0
            elif e.under in good and by[e.under].kind=='share': g=by[e.under]; caps=g.caps; d=depth[g.id]
            else: continue
            if d>16: continue
            if g and g.max is not None and (e.seq>=g.max or e.kind=='share'): continue
            if g and e.kind=='share' and not g.may: continue
            if not all(single(c,caps) for c in e.caps): continue
            if e.kind=='share':
                depth[e.id]=d+1
                if d+1>16: pass
            good.add(e.id)
    def grants(e):
        out=[]; u=e.under
        while u in by: out.append(u); u=by[u].under
        return out,u
    revs=[]
    for e in evs:
        if e.kind=='unshare' and e.id in good and e.of in good and by[e.of].kind=='share':
            up,seat=grants(by[e.of])
            if e.under in up+[seat]: revs.append(e)
    def line(h):
        out=set()
        while h in by: 
            out.add(h); n=by[h].prev; 
            if n is None or by.get(n) is None or by[n].under!=by[h].under: break
            h=n
        return out
    fork={}
    for a in evs:
        for b in evs:
            if a.id!=b.id and a.under==b.under and a.seq==b.seq: fork[a.under]=min(a.seq,fork.get(a.under,a.seq))
    lev={}
    for e in sorted(evs,key=lambda e:len(grants(e)[0])):
        if e.id not in good: lev[e.id]=0; continue
        up,_=grants(e)
        if e.kind=='unshare': lev[e.id]=2 if e in revs else 0; continue
        v=[2]+[lev[u] for u in up]; lift=False
        for r in revs:
            if r.of in up:
                h=r.honor.get(e.under)
                if h in by and by[h].under==e.under and e.id in line(h): lift=True
                else: v.append(1 if e.id in anc[r.id] else 0)
        if not lift and e.under in fork and e.seq>=fork[e.under]: v.append(1)
        lev[e.id]=min(v)
    return {e.id:lev.get(e.id,0) for e in every}
# ---------------- worlds
def rg(r): return tuple(sorted((r.randint(0,6),r.randint(0,6))))
def sub(r,c): 
    if r.random()<.12: return (rg(r),rg(r))
    f=lambda x:tuple(sorted((r.randint(x[0],x[1]),r.randint(x[0],x[1]))))
    return (f(c[0]),f(c[1]))
def grow(r,seats,evs,n,chains=None,only=None):
    by={e.id:e for e in evs}
    ch=lambda u:[e for e in evs if e.under==u]
    for _ in range(n):
        G=list(only) if only else list(seats)+[e.id for e in evs if e.kind=='share']
        u=r.choice(G); c=ch(u); tip=max(c,key=lambda e:e.seq) if c else None
        if c and r.random()<.07: tip=r.choice([None]+c)                    # fork the chain
        seq=0 if tip is None else tip.seq+1
        if r.random()<.01 and evs: tip=r.choice(evs); seq=tip.seq+1                # another's chain
        if r.random()<.015: seq+=r.choice([1,4,-1,-3])                                           # malformed
        seen=[e.id for e in r.sample(evs,min(len(evs),r.randint(0,2)))]
        mine=seats[u] if u in seats else by[u].caps
        c0=r.choice(mine) if mine else ((0,0),(0,0)); k=r.choice(['share','share','open','open','close','unshare'])
        if k=='unshare':
            S=[e for e in evs if e.kind=='share']
            if not S: continue
            t=r.choice(S); hon={}
            for e in r.sample(evs,min(len(evs),r.randint(0,4))): hon[e.under]=e.id
            if r.random()<.15 and evs: hon[r.choice(evs).under]=r.choice(evs).id
            e=Ev('unshare',u,seq,tip and tip.id,seen,of=t.id,honor=hon)
        elif k=='share':
            e=Ev('share',u,seq,tip and tip.id,seen,caps=[sub(r,c0) for _ in range(r.randint(1,2))],max=r.choice([None]*5+[2]),may=r.random()<.85)
            if only is not None: only.append(e.id)
        else: e=Ev(k,u,seq,tip and tip.id,seen,caps=[sub(r,c0)])
        evs.append(e); by[e.id]=e
    return evs
def check(Kernel,worlds,seed,stop=True,stats=None):
    r=random.Random(seed); fails={}
    def bad(k): fails[k]=fails.get(k,0)+1
    for w in range(worlds):
        Ev.n=0; seats={'S0':[((0,6),(0,6))],'S1':[(rg(r),rg(r)),(rg(r),rg(r))]}
        evs=grow(r,seats,[],r.randint(5,26)); K=Kernel(seats,evs)
        try: L={e.id:K.level(e.id) for e in evs}
        except RecursionError: bad('loop'); return fails
        O=oracle(seats,evs)
        if L!=O: bad('oracle')
        if stats is not None:
            for e in evs: stats[L[e.id]]=stats.get(L[e.id],0)+1
            stats['events']=stats.get('events',0)+len(evs)
        # P6 no two full-level events on one chain unless one follows the other
        for a in evs:
            for b in evs:
                if a.id<b.id and a.under==b.under and L[a.id]==2==L[b.id] and 'unshare' not in (a.kind,b.kind):
                    def before(x,y):
                        while y is not None:
                            if y==x: return True
                            y=K.E[y].prev
                        return False
                    if not before(a.id,b.id) and not before(b.id,a.id): bad('two branches')
        # P7 a cap holds
        for g in evs:
            if g.kind=='share' and g.max is not None and sum(L[e.id]>0 and e.under==g.id and e.prev is not None for e in evs)>0:
                line={e.seq for e in evs if e.under==g.id and L[e.id]>0}
                if any(q>=g.max or q<0 for q in line): bad('cap escaped')
        # P1 escalation, cell by cell (not with inside())
        cells=lambda cs:{(a,n) for c in cs for a in range(*c[0]) for n in range(*c[1])}
        for e in evs:
            if L[e.id]:
                u=e.under
                while True:
                    cs=seats[u] if u in seats else K.E[u].caps
                    if not cells(e.caps)<=cells(cs): bad('escalation')
                    if u in seats: break
                    u=K.E[u].under
        # P2 adding anything but an unshare never raises a level
        more=grow(r,seats,list(evs),6); more=[e for e in more if e in evs or e.kind!='unshare']
        ids={e.id for e in more}; more=[e for e in more if e.prev is None or e.prev in ids]
        M=Kernel(seats,more)
        if any(M.level(e.id)>L[e.id] for e in evs): bad('raised')
        # P3 attacker holds a revoked share and everything under it; new events do nothing, others unaffected
        for u in [e for e in evs if e.kind=='unshare' and L[e.id]==2][:2]:
            t=u.of; sub_=[t]+[e.id for e in evs if e.kind=='share' and any(x.id==t for x in (K.path(e.id) or [None])[1:])]
            new=grow(r,seats,list(evs),8,only=list(dict.fromkeys(sub_))); A=Kernel(seats,new); fresh=[e for e in new if e not in evs]
            if stats is not None: stats['attacks']=stats.get('attacks',0)+len(fresh)
            for e in fresh:
                if e.kind!='unshare' and A.level(e.id)>0: bad('acted after revocation')
            for e in evs:
                inside_=any(x.id==t for x in (K.path(e.under) or ['']) [1:] if hasattr(x,'id')) 
                if not inside_ and A.level(e.id)!=L[e.id]: bad('outsiders changed')
        # P4 what a revoker had seen keeps its closing effect
        for u in [e for e in evs if e.kind=='unshare' and L[e.id]==2]:
            W=[e for e in evs if e.kind!='unshare' or e.id==u.id]; ids={e.id for e in W}
            W=[e for e in W if e.prev is None or e.prev in ids]
            ids={e.id for e in W}
            if u.id in ids and all((e.prev in ids or e.prev is None) for e in W):
                X=Kernel(seats,W); Y=Kernel(seats,[e for e in W if e.id!=u.id])
                for e in W:
                    if e.id!=u.id and e.id in X.closure(u.id) and Y.E.get(e.id) and Y.level(e.id)>0 and X.level(e.id)==0: bad('closer erased')
        # P5 forking your own chain can't erase your closers or touch chains outside yours
        C=[e for e in evs if L[e.id]>0 and e.kind=='close']
        if C:
            c=r.choice(C); k=r.randint(0,c.seq); pv=next((e.id for e in evs if e.under==c.under and e.seq==k-1),None)
            z=Ev('open',c.under,k,pv,[],caps=[]); F=Kernel(seats,evs+[z])
            if F.level(c.id)==0: bad('fork erased closer')
        if stop and fails: return fails
    return fails
# ---------------- directed cases from the review
def directed(Kernel):
    A=[((0,6),(0,6))]; S={'S':A}; out=[]
    a=Ev('share','S',0,None,[],A); f=Ev('close',a.id,0,None,[],A); p=Ev('open',a.id,1,f.id,[],A)
    u=Ev('unshare','S',1,a.id,[p.id],of=a.id,honor={}); K=Kernel(S,[a,f,p,u]); out.append(('revoking a session keeps its fail, drops its pass',K.level(f.id)==1 and K.level(p.id)==1))
    b=Ev('open',a.id,1,f.id,[],A); K=Kernel(S,[a,f,p,u,b]); out.append(('a backdated act does nothing',K.level(b.id)==0))
    x=Ev('open','S',1,a.id,[],A); K=Kernel(S,[a,f,p,u,x]); out.append(('root forking its chain does not un-revoke',K.level(b.id if b.id in K.E else p.id)<2))
    h=Ev('unshare','S',1,a.id,[p.id],of=a.id,honor={a.id:p.id}); K=Kernel(S,[a,f,p,h]); out.append(('honored work stands',K.level(p.id)==2))
    m=Ev('share','S',0,None,[],A); n=Ev('share',m.id,0,None,[],A); bad=Ev('open',n.id,0,None,[],A); un=Ev('unshare',m.id,1,n.id,[],of=n.id,honor={}); ret=Ev('unshare','S',1,m.id,[n.id,bad.id],of=m.id,honor={m.id:n.id,n.id:bad.id})
    K=Kernel(S,[m,n,bad,un,ret]); out.append(('retiring the revoker does not un-revoke',K.level(bad.id)<2))
    c=Ev('share','S',0,None,[],A,max=3); d=Ev('share',c.id,0,None,[],A); e=Ev('open',d.id,0,None,[],A); K=Kernel(S,[c,d,e]); out.append(('a capped share cannot escape by sub-sharing',K.level(e.id)==0))
    g1=Ev('share','S',0,None,[],A); g2=Ev('share','S',1,g1.id,[],A); w1=Ev('unshare',g1.id,0,None,[],of=g2.id); K=Kernel(S,[g1,g2,w1]); out.append(('siblings cannot revoke each other',K.level(w1.id)==0))
    o=Ev('open',a.id,2,p.id,[],A); o2=Ev('open',a.id,2,p.id,[f.id],A); fx=Ev('unshare','S',1,a.id,[o.id,o2.id],of=a.id,honor={a.id:o.id}); K=Kernel(S,[a,f,p,o,o2,fx]); out.append(('after a fork, honor picks the branch',K.level(o.id)==2 and K.level(o2.id)==1))
    z=Ev('open','S',1,a.id,[f.id],A); hx=Ev('unshare','S',2,z.id,[],of=a.id,honor={a.id:z.id}); K=Kernel(S,[a,f,z,hx]); out.append(('honor cannot reach in through another chain',K.level(f.id)==1))
    x0=Ev('open',a.id,0,None,[],A); b1=Ev('open',a.id,1,x0.id,[],A); gp=Ev('open',a.id,7,x0.id,[],A); g8=Ev('open',a.id,8,gp.id,[],A)
    K=Kernel(S,[a,x0,b1,gp,g8]); out.append(('a gap in a chain hides no second branch',K.level(b1.id)==2 and K.level(gp.id)==0 and K.level(g8.id)==0))
    cc=Ev('share','S',1,a.id,[],A,max=2); L=[cc,Ev('open',cc.id,0,None,[],A)]
    for q in (-5,-4,-3,-2): L.append(Ev('open',cc.id,q,L[-1].id,[],A))
    K=Kernel(S,[a]+L); out.append(('counting back does not escape a cap',sum(K.level(v.id)>0 for v in L[1:])==1))
    s2=Ev('share','S',1,a.id,[],A); zz=Ev('open',s2.id,0,None,[f.id],A); uu=Ev('unshare','S',2,s2.id,[],of=a.id,honor={s2.id:zz.id})
    K=Kernel(S,[a,f,s2,zz,uu]); out.append(('reach goes through what a body names',K.level(f.id)==1))
    G=[]; u='S'
    for i in range(18): G.append(Ev('share',u,0,None,[],A)); u=G[-1].id
    K=Kernel(S,G); out.append(('sixteen shares deep, and no more',K.level(G[15].id)==2 and K.level(G[17].id)==0))
    return out
MUT=[("min(l,1)\n                else: l=0","min(l,1)\n                else: pass","unseen events under a revoked share still act"),
("elif e.id in s.closure(r.id): l=min(l,1)","elif e.id in s.closure(r.id): l=0","revocation erases closers"),
("if s.honored(r,e): lifted=True","if False: lifted=True","honor ignored"),
("            if h.id==e.id: return True\n","            return True\n","honor covers the whole chain"),
("            l=min(l,s.level(x.id))\n","","parent share levels ignored"),
("for x in p[1:]:\n            l","for x in p[-1:] if len(p)>1 else []:\n            l","only the leaf share checked"),
("        return u.under in ids","        return True","anyone may revoke"),
("ids=[p[0]]+[x.id for x in p[1:-1]]","ids=[p[0]]+[x.id for x in p[1:]]","a share may revoke itself"),
("ids=[p[0]]+[x.id for x in p[1:-1]]","ids=[p[0]]","only the seat may revoke"),
("and p[1][0]<=c[1][0] and c[1][1]<=p[1][1]","","names unchecked"),
("return p[0][0]<=c[0][0] and c[0][1]<=p[0][1] and ","return ","actions unchecked"),
("all(any(inside(c,m) for m in mine) for c in e.caps)","any(any(inside(c,m) for m in mine) for c in e.caps) or not e.caps","only one capability checked"),
("if g.max is not None and e.seq>=g.max: return False","","max-events ignored"),
(" or g.max is not None)",")","capped shares may sub-share"),
("(not g.may or","(False or","may-share ignored"),
("if not all(s.struct(x) for x in p[1:]): return False","","malformed parents accepted"),
("return q.under==e.under and q.seq==e.seq-1","return True","chain links unchecked"),
("return q.under==e.under and q.seq==e.seq-1","return q.under==e.under and q.seq<e.seq","gaps allowed"),
("return q.under==e.under and q.seq==e.seq-1","return q.seq==e.seq-1","a chain may continue another's"),
("if e.prev is None: return e.seq==0","if e.prev is None: return True","a chain may start anywhere"),
("if e.kind=='unshare': out+=[e.of]+[g for g in e.honor if g not in s.seats]+list(e.honor.values())","pass","reach ignores bodies"),
("if not all(i in s.E for i in s.refs(e)): return False","if not all(i in s.E for i in s.refs(e) if i!=e.prev): return e.prev is not None","events citing non-events accepted"),
(" and e.seq>=s.fork[e.under] and not lifted: l=min(l,1)"," and e.seq>=s.fork[e.under] and not lifted: l=0","a fork erases"),
("if e.under in s.fork and e.seq>=s.fork[e.under] and not lifted: l=min(l,1)","pass","forks ignored"),
("e.seq>=s.fork[e.under] and not lifted","e.seq>=s.fork[e.under]","honor cannot settle a fork"),
("e.seq>=s.fork[e.under]","e.seq>s.fork[e.under]","fork off by one"),
("len(out)>=16","len(out)>=99","depth limit ignored"),
("2 if s.above(e) else 0; return s.lv[i]\n","min(2 if s.above(e) else 0,min([s.level(x.id) for x in s.path(e.under)[1:]]+[2])); return s.lv[i]\n","a dead key's revocation is undone (level)"),
("if e.kind=='unshare' and s.above(e): s.rev","if e.kind=='unshare' and s.above(e) and e.under not in s.fork: s.rev","forked revoker's revocations vanish"),
]
if __name__=='__main__':
    st={}; K=load(KERNEL); f=check(K,int(sys.argv[1]) if len(sys.argv)>1 else 4000,11,stats=st)
    print('kernel: failures',f,'| events',st.get('events'),'levels full/closing/none',st.get(2),st.get(1),st.get(0),'| attack events',st.get('attacks'))
    for n,ok in directed(K): print('  ','ok  ' if ok else 'FAIL',n)
    caught=0; alive=[]
    for a,b,name in MUT:
        assert KERNEL.count(a)>=1,name
        M=load(KERNEL.replace(a,b,1))
        try: r=check(M,1500,5); d=[n for n,ok in directed(M) if not ok]
        except Exception as x: r={'crash':type(x).__name__}; d=[]
        if r or d: caught+=1
        else: alive.append(name)
    print('mutants',len(MUT),'caught',caught,'alive',alive)
