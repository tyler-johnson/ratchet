"""End-to-end check of the slice, contradiction and landing rules, written independently of the
model described in docs/evidence-inputs.md. Checks are ordinary invariants over a manifest; they read through a recorder and
know nothing about roots. Compares slices with entry lists from the same reads."""
import random, hashlib
def full(M,lo,hi): return tuple(sorted((n,d) for n,d in M.items() if lo<=n and (hi is None or n<hi)))
def names(M,lo,hi): return tuple(n for n,_ in full(M,lo,hi))
def pre(p): return p, p[:-1]+chr(ord(p[-1])+1)
class Rec:                                   # what an honest observer sees
    def __init__(s,M): s.M=M; s.sl=[]; s.ent={}
    def get(s,n):
        v=s.M.get(n); s.sl.append((n,n+'\0','full')); 
        if v is not None: s.ent[n]=v
        return v
    def ls(s,p):
        lo,hi=pre(p); s.sl.append((lo,hi,'names')); return names(s.M,lo,hi)
def total(r):  return sum(r.get(n) for n in r.ls('g/'))<= (r.get('cap') or 0)        # budget
def refs(r):   return all(r.get('d/%d'%(r.get(n)%5)) is not None for n in r.ls('r/')) # links resolve
def one(r):    return len(r.ls('h/'))<=1                                              # one head
def shadow(r): v=r.get('c/local'); v=r.get('c/base') if v is None else v; return v is None or v<7
CHECKS={'total':total,'refs':refs,'one':one,'shadow':shadow}
view={'full':full,'names':names}
def run(name,M,flake=0,rng=None):
    r=Rec(M); ok=CHECKS[name](r)
    if flake and rng.random()<flake: ok=not ok
    return dict(ob=name,ok=ok,at=dict(M),sl=[(lo,hi,v,view[v](M,lo,hi)) for lo,hi,v in r.sl],ent=dict(r.ent))
def holds(e,M,mode):
    if mode=='slices': return all(view[v](M,lo,hi)==x for lo,hi,v,x in e['sl'])
    return all(M.get(n)==d for n,d in e['ent'].items())
def met(name,evs,M,mode,contra):
    E=[e for e in evs if e['ob']==name]
    cur=[]
    for e in E:
        if e['at']==M: cur.append(e)
        elif holds(e,M,mode) and not (contra and any(o['ok']!=e['ok'] and (holds(e,o['at'],mode) or holds(o,e['at'],mode)) for o in E)): cur.append(e)
    return bool(cur) and all(e['ok'] for e in cur)
NAMES=['cap']+['g/%d'%i for i in range(5)]+['r/%d'%i for i in range(4)]+['d/%d'%i for i in range(5)]+['h/%d'%i for i in range(4)]+['c/local','c/base']
def edit(M,rng):
    ch={}
    for _ in range(rng.choice([1,1,2,3])):
        n=rng.choice(NAMES); ch[n]=None if (n in M and rng.random()<.35) else rng.choice([1,2,3,8])
    return ch
def apply(M,ch):
    M=dict(M)
    for n,v in ch.items():
        if v is None: M.pop(n,None)
        else: M[n]=v
    return M
def sim(mode,contra,flake,seed,rounds=150,width=4):
    rng=random.Random(seed); main={'cap':8,'d/1':1,'d/2':1,'d/3':1,'c/base':1}; evs=[run(c,main) for c in CHECKS]
    st=dict(landed=0,bad=0,norerun=0,conflict=0,blocked=0,need=0,runs=0,moved=0)
    for _ in range(rounds):
        base=dict(main); props=[]
        for _ in range(width):
            ch=edit(base,rng); v=apply(base,ch); new=[]
            for c in CHECKS:                                   # only run what doesn't carry
                if not met(c,evs,v,mode,contra): new.append(run(c,v,flake,rng)); st['runs']+=1
            evs+=new
            if all(met(c,evs,v,mode,contra) for c in CHECKS): props.append(ch)
        for ch in props:
            if any(main.get(n)!=base.get(n) for n in ch): st['conflict']+=1; continue     # exact change
            L=apply(main,ch); st['moved']+= main!=base
            miss=[c for c in CHECKS if not met(c,evs,L,mode,contra)]
            if main!=base: st['norerun']+= not miss; st['need']+=len(miss)
            for c in miss: evs.append(run(c,L,flake,rng)); st['runs']+=1
            if not all(met(c,evs,L,mode,contra) for c in CHECKS): st['blocked']+=1; continue
            main=L; st['landed']+=1
            st['bad']+= not all(CHECKS[c](Rec(L)) for c in CHECKS)
            if not all(CHECKS[c](Rec(L)) for c in CHECKS): main={'cap':8,'d/1':1,'d/2':1,'d/3':1,'c/base':1}; base=dict(main)
        evs=evs[-60:]
    return st
def agg(*a,seeds=6):
    t={}
    for s in range(seeds):
        for k,v in sim(*a,s).items(): t[k]=t.get(k,0)+v
    return t
if __name__=='__main__':
    for label,a in (('entries, as foundations has it',('entries',False,0)),('slices',('slices',False,0)),('slices + contradiction',('slices',True,0))):
        t=agg(*a); print(f"{label:34} landed {t['landed']} broken {t['bad']} | moved {t['moved']} no re-run {t['norerun']/max(1,t['moved']):.0%} | same-name conflicts {t['conflict']} refused {t['blocked']}")
    print('with flakes:')
    for fl in (.01,.05,.2):
        for c in (False,True):
            t=agg('slices',c,fl); print(f"  flake {fl:.0%} contradiction {c!s:5} landed {t['landed']} broken {t['bad']} ({t['bad']/max(1,t['landed']):.1%}) runs per landing {t['runs']/max(1,t['landed']):.2f} refused {t['blocked']}")
    # how long one bad fail poisons carry: content never changes, a hundred unrelated edits follow
    M={'cap':8,'g/1':1}; p=run('total',M); f=dict(run('total',M),ok=False); V=[apply(M,{'zz/%d'%i:1}) for i in range(100)]
    print('unrelated edits, pass carries on: clean',sum(met('total',[p],v,'slices',True) for v in V),'/100; after one bad fail',sum(met('total',[p,f],v,'slices',True) for v in V),'/100; after 20 more passes',sum(met('total',[p,f]+[run('total',M)]*20,v,'slices',True) for v in V),'/100')
