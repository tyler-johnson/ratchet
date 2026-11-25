"""Writes worlds and the levels the Python rules and oracle both give them, for the Rust kernel to match.
Usage: vectors.py <worlds> <seed> <file>"""
import json, random, sys
from authority2 import KERNEL, Ev, grow, load, oracle, rg
import authority2
# A real capability can't be empty, and an act needs one action.
def wide(r):
    a=r.randint(0,5); return (a,r.randint(a+1,6))
def within(r,x):
    a=r.randint(x[0],x[1]-1); return (a,r.randint(a+1,x[1]))
authority2.rg=wide
authority2.sub=lambda r,c: (wide(r),wide(r)) if r.random()<.12 else (within(r,c[0]),within(r,c[1]))
K=load(KERNEL); n,seed,out=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3]; r=random.Random(seed); worlds=[]
for w in range(n):
    Ev.n=0; seats={'S0':[((0,6),(0,6))],'S1':[(wide(r),wide(r)),(wide(r),wide(r))]}
    evs=grow(r,seats,[],r.randint(4,26))
    for e in evs:
        if e.kind in('open','close'): e.caps=[((c[0][0],c[0][0]+1),c[1]) for c in e.caps]
        if e.kind=='share' and e.caps==[]: e.caps=[((0,1),(0,1))]
    k=K(seats,evs); L={e.id:k.level(e.id) for e in evs}; assert L==oracle(seats,evs)
    views=[]
    for e in r.sample(list(k.E.values()),min(2,len(k.E))):
        c=k.closure(e.id); V=[x for x in evs if x.id in c]; kv=K(seats,V); lv={x.id:kv.level(x.id) for x in V}; assert lv==oracle(seats,V)
        views.append({'head':e.id,'levels':lv})
    worlds.append({'seats':seats,'events':[{'id':e.id,'kind':e.kind,'under':e.under,'seq':e.seq,'prev':e.prev,'seen':sorted(set(e.seen)),'caps':e.caps,'of':e.of,'honor':e.honor,'max':e.max,'may':e.may} for e in evs],
        'refused':[e.id for e in evs if e.id not in k.E],'levels':{i:v for i,v in L.items() if i in k.E},'views':views})
with open(out,'w') as f: f.write('[\n'+',\n'.join(json.dumps(w,separators=(',',':')) for w in worlds)+'\n]\n')
print(n,'worlds',sum(len(w['events']) for w in worlds),'events',sum(len(w['refused']) for w in worlds),'refused')
