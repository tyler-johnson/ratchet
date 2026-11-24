"""count(S) = max vertex-disjoint sponsorship paths from roots to S (each seat used once).
Claims checked by brute force on random graphs, cycles allowed."""
import itertools, random, time
from collections import deque
def count(n, edges, roots, S, removed=frozenset(), cap=None, paths=False):
    S=set(S)-removed; roots=set(roots)-removed
    IN=lambda v:2*v; OUT=lambda v:2*v+1; s,t=2*n,2*n+1
    g=[{} for _ in range(2*n+2)]
    def add(a,b,c):
        g[a][b]=g[a].get(b,0)+c; g[b].setdefault(a,0)
    for v in range(n):
        if v not in removed: add(IN(v),OUT(v),1 if cap is None else cap[v])
    INF=10**6
    for a,b in edges:
        if a not in removed and b not in removed and a!=b: add(OUT(a),IN(b),INF)
    for r in roots: add(s,IN(r),INF)
    for v in S: add(OUT(v),t,INF)
    f=0
    while True:
        par={s:None}; q=deque([s])
        while q and t not in par:
            u=q.popleft()
            for w,c in g[u].items():
                if c>0 and w not in par: par[w]=u; q.append(w)
        if t not in par: return f
        b=INF; v=t
        while par[v] is not None: b=min(b,g[par[v]][v]); v=par[v]
        v=t
        while par[v] is not None: g[par[v]][v]-=b; g[v][par[v]]+=b; v=par[v]
        f+=b
def reach(n,edges,roots,C):
    adj={}
    for a,b in edges: adj.setdefault(a,[]).append(b)
    seen=set(r for r in roots if r not in C); q=deque(seen)
    while q:
        u=q.popleft()
        for w in adj.get(u,()):
            if w not in C and w not in seen: seen.add(w); q.append(w)
    return seen
def rnd(n,p,rng,acyclic):
    roots=set(range(rng.randint(1,3))); E=set()
    for b in range(len(roots),n):
        for a in rng.sample(range(b),min(b,rng.randint(1,3))): E.add((a,b))
    if not acyclic:
        for _ in range(rng.randint(0,n)): E.add((rng.randrange(n),rng.randrange(n)))
    for v in range(n):
        if rng.random()<.1: roots.add(v)
    return list(E),roots
rng=random.Random(7); N=4000; mism=honest_bad=apart_bad=0; dist_over=0; comp_under=0; ktests=0;kbad=0
for i in range(N):
    n=rng.randint(4,9); E,R=rnd(n,.3,rng,i%2==0)
    S=set(rng.sample(range(n),rng.randint(1,n)))
    c=count(n,E,R,S)
    # 1: equals smallest coalition C that captures every member of S
    for k in range(n+1):
        if any(not (S & reach(n,E,R,set(C))) for C in itertools.combinations(range(n),k)): break
    mism+= (k!=c)
    # 2: with any coalition C, at least count-|C| of S stay honest
    C=set(rng.sample(range(n),rng.randint(0,n)))
    if len(S & reach(n,E,R,C)) < c-len(C): honest_bad+=1
    # 3: 'apart from x' : nothing captured by x alone contributes
    x=rng.randrange(n); cap={v for v in range(n) if v not in reach(n,E,R,{x})}
    if count(n,E,R,S & cap,removed=frozenset({x}))!=0: apart_bad+=1
print('graphs',N,'count!=min capture:',mism,' honest-bound violations:',honest_bad,' apart violations:',apart_bad)
# 4: attack: coalition m mints arbitrary fake seats and cross-vouches freely
viol=0; maxseen={}
for i in range(1500):
    n=rng.randint(6,14); E,R=rnd(n,.3,rng,False); m=rng.randint(1,4); C=rng.sample(range(n),m)
    # the attacker's fakes: sponsored only by C or other fakes; fakes vouch for anyone
    F=list(range(n,n+rng.randint(5,40)))
    E2=list(E)
    for b in F:
        for a in rng.sample(C+F,rng.randint(1,4)): E2.append((a,b))
    for _ in range(60): E2.append((rng.choice(F+C),rng.choice(F)))
    c=count(n+len(F),E2,R,set(F)|set(C)); viol+= c>m
    # honest seats fooled: q of them vouch for fakes
    q=rng.randint(0,3); H=rng.sample([v for v in range(n) if v not in C],min(q,n-m))
    for h in H:
        for b in rng.sample(F,min(5,len(F))): E2.append((h,b))
    viol+= count(n+len(F),E2,R,set(F)|set(C))>m+len(H)
print('attack: fakes counted above corrupt+fooled:',viol)
# 5: compare naive rules under one corrupt seat that admits a chain
E=[(0,1),(0,2),(1,3)]; n=4; k=20
E2=E+[(3,4)]+[(v,v+1) for v in range(4,4+k-1)]
F=set(range(4,4+k)); print('one corrupt seat, chain of',k,'fakes: seats',len(F),' spread by distance>=3 apart:',len([0 for j in range(0,k,3)]),' count:',count(4+k,E2,{0},F))
# 6: split conservation with capacity (weights)
w=[5,3,2]+[10]*8; E3=[(0,3),(0,4),(3,5),(1,6),(1,7),(2,8),(8,9),(8,10)]
print('weights: fakes of seat0 count',count(11,E3,{0,1,2},{3,4,5},cap=w),'(cap 5); all',count(11,E3,{0,1,2},range(3,11),cap=w),'(5+3+2)')
# 7: cost
for n in (200,1000,5000):
    r=random.Random(1); R=set(range(20)); E=[(a,b) for b in range(20,n) for a in r.sample(range(b),min(b,3))]
    S=set(r.sample(range(n),min(n,60))); t=time.time(); c=count(n,E,R,S); print('n',n,'count',c,'sec',round(time.time()-t,3))
# 8: liveness: honest group, founders F, each newcomer gets k sponsors; how big is count of random validator sets?
import statistics as st
for founders in (1,3,7):
    for k in (1,2,3):
        res=[]
        for tr in range(40):
            r=random.Random(tr); n=60; E=[(a,b) for b in range(founders,n) for a in r.sample(range(b),min(b,k))]
            res.append([count(n,E,set(range(founders)),set(r.sample(range(n),m))) for m in (2,3,5)])
        print('founders',founders,'sponsors',k,'| chance that m random validators count as m:',{m:round(sum(x[i]==m for x in res)/40,2) for i,m in enumerate((2,3,5))})
