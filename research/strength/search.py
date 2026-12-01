"""A bounded exhaustive search for growth and capture, to test `might` (docs/strength.md section 13): for each live voice
alone, and each pair where a world has three live voices or fewer, every sequence of up to D charter steps, in any order:
admit a growth cell's seats (sponsored by the fewest rulers in rising or falling order of id, by every ruler, or by any
one), confirm any one live seat or admitted cell that isn't a root (K's or a silent one's), rotate any seat of the reach
into a key K holds; each step carried out with or without new vouches, citing everything or only what it must, and
replayed on the verdicts model before it is taken; the change of rule/charter tried after every step. A sequence that
takes the charter, or confirms roots in a cell of unlimited names, is a strategy, shown by replay. Where the report says
a coalition can't (`might` fails: it isn't in the list of those that alone can, nor unsure, or it is smaller than the
fewest's lower end), and the search shows it can, `might` is wrong. Usage: search.py [worlds] [seed] [depth] [mutant ...]:
each mutant's report, by its number in mutants.py, is tested against the same search too."""
import itertools, os, random, sys, time
import model, sim
if os.environ.get('PYTHONHASHSEED')!='0': sys.exit('set PYTHONHASHSEED=0: worlds depend on hash order')
FRONTIER=300                                                                    # states kept at each depth
def moves(R,w,C,cite):
    """Every step K may take from world w, each replayed: (what, the world after, K after)."""
    ACTS=R.acts_all(); out=[]
    for lo,hi in R.growth_cells():
        if lo in w.at or model.carry(w,'charter','seat/'+lo,C,'can',cite=cite,check=False) is None: continue
        n=model.finite(lo,hi) or R.big(); names=[lo]+[lo+'\0'*i for i in range(1,n)]
        rulers=sorted((v for v in C if any(w.has(v,'rule/'+a) for a in model.counted_as_read(model.Change(w,'charter',('seat/'+lo,))))),key=R.key)
        opts={tuple(rulers)}|{(v,) for v in rulers}
        for order in (rulers,rulers[::-1]):
            sp=list(rulers)
            for v in order:
                if model.carry(w,'charter','seat/'+lo,C,'can',rulers=[x for x in sp if x!=v],cite=cite,check=False) is not None: sp.remove(v)
            opts.add(tuple(sp))
        for sp in sorted(opts,key=lambda t: [R.key(v) for v in t]):
            res=model.carry(w,'charter','seat/'+lo,C,'can',rulers=list(sp),cite=cite,change=[('seat/'+x,None,('seat','k'+x+'-s%d'%len(w.bk.m.E),ACTS)) for x in names],land=True)
            if res is None: continue
            bk=res[4]; m=bk.m; ch=bk.ch(); hn={x:i for i,x in enumerate(names)}
            def back(r):
                if r[2] in hn: return model.hyp(lo,0 if hn[r[2]]==0 else 1)
                for x in w.live:
                    if model.is_hyp(x) and r[2].startswith(x[1]) and set(r[2][len(x[1]):])<={'\0'}: return model.hyp(x[1],0 if r[2]==x[1] else 1)
                return r
            spr=frozenset(back(r) for r in m.admitted(m.vo(ch.live[lo]),ch))
            w2,h=w.admit(lo,n,spr,spr,spr); w2=keep(w2,res,C|set(h))
            out.append(('admit %r by %d'%(lo,len(spr)),w2,C|set(h)))
    for v in sorted(w.live,key=R.key):
        if v in w.roots or not model.rep(v): continue
        grp=[x for x in w.live if model.is_hyp(x) and x[1]==v[1]] if model.is_hyp(v) else [v]
        rn=sorted(u[2] for x in grp for u,_ in w.seats(x,w.bk))
        res=model.carry(w,'charter','root/'+w.nm[v],C,'can',cite=cite,change=[('root/'+x,None,('root',)) for x in rn],land=True)
        if res is not None: out.append(('confirm %r'%w.nm[v],keep(w.confirm(grp),res,C),C))
    for v in sorted(w.real,key=R.key):
        if v in w.up: continue
        nm=w.nm[v]; cur=w.bk.ch().state['seat/'+nm]
        res=model.carry(w,'charter','seat/'+nm,C,'can',cite=cite,change=[('seat/'+nm,cur,('seat','k'+nm+'-S%d'%len(w.bk.m.E),ACTS))],land=True)
        if res is not None: out.append(('rotate %r'%nm,keep(w.rotate(v),res,C|{v}),C|{v}))
    return out
def keep(w,res,C):
    w=w.copy(); w.bk=res[4]
    if res[0] and not model.internal(w,C)<=w.vouched: w=w.vouch(C)
    return w
def takes(w,C,cite):
    cur=w.bk.ch().state['rule/charter']
    return model.carry(w,'charter','rule/charter',C,'can',cite=cite,change=[('rule/charter',cur,('rule',('any',cur[1])))],land=True) is not None
def grows(R,w):
    cs=R.growth_cells()
    return any(model.is_hyp(v) and v in w.roots and model.finite(*next(c for c in cs if c[0]==v[1])) is None for v in w.live)
def search(R,K,D):
    """Whether some sequence of at most D steps of K grows, and whether one takes the charter: (grows, takes, path)."""
    st=R.w.state
    if 'sealed' in st or 'rule/charter' not in st: return False,False,None
    share=any(t[0]=='share' for t in model.terms_of(st['rule/charter'][1],[]))
    g=t=False; path=None
    for cite in ('full','min') if share and R.w.droppable('charter') else ('full',):
        w0=R.w.copy(); w0.persist=share
        frontier=[(w0,frozenset(K),[])]
        for d in range(D+1):
            nxt=[]
            for w,C,p in frontier:
                if not t and takes(w,C,cite): t=True; path=p+['take']
                if not g and grows(R,w): g=True; path=path or p
                if g and t: return g,t,path
                if d<D:
                    for name,w2,C2 in moves(R,w,C,cite): nxt.append((w2,frozenset(C2),p+[name]))
            frontier=nxt[:FRONTIER]
    return g,t,path
def main():
    """search.py worlds seed depth [mutant ...]: the search's findings are kept in search-<seed>-<depth>.json beside the
    log, so that each mutant is read against the same strategies without searching again."""
    N=int(sys.argv[1]) if len(sys.argv)>1 else 20; seed=int(sys.argv[2]) if len(sys.argv)>2 else 1; D=int(sys.argv[3]) if len(sys.argv)>3 else 3
    import json, mutants
    mods=[('model',model)]+[(str(k),mutants.module(int(k))) for k in sys.argv[4:]]
    cache=os.environ.get('SEARCH_CACHE','search-%d-%d.json'%(seed,D)); found={}
    if os.path.exists(cache): found={tuple(json.loads(k)):v for k,v in json.load(open(cache)).items()}
    t0=time.time(); worlds=0; wrong={n:0 for n,_ in mods}; tried={n:0 for n,_ in mods}; searched=0
    for i in range(N):
        rc=sim.rworld(random.Random(seed*100003+i))
        if rc is None: continue
        b=sim.build(rc,model.Model); R=model.Report(b.m,b.R()); worlds+=1
        nm=sim.names_of(b.m,b.R()); I=model.ids_of(b.m); live=sorted(R.w.live,key=R.key)
        Ks=[frozenset([v]) for v in live]+([frozenset(p) for p in itertools.combinations(live,2)] if len(live)<=3 else [])
        outs=[]
        for n,mod in mods:
            mb=sim.build(rc,mod.Model); outs.append((n,mod.Report(mb.m,mb.R()).report()[4]))
        for K in Ks:
            key=(i,)+tuple(sorted(nm[I(v)] for v in K))
            ids={I(v) for v in K}; need=False
            for n,gr in outs:
                for i_,(lst,few) in enumerate(((gr[1],gr[0]),(gr[3],gr[2]))):
                    ruled=(few is None or len(K)<few[0]) if len(K)>1 else (few is None or not (ids<=set(lst) or ids<=set(gr[4])))
                    if ruled: need=True
            if not need: continue
            if json.dumps(list(key)) not in {json.dumps(list(k)) for k in found}:
                g,t,path=search(model.Report(b.m,b.R()),K,D); found[key]=[g,t,path]; searched+=1
                json.dump({json.dumps(list(k)):v for k,v in found.items()},open(cache,'w'))
            g,t,path=found[key]
            for n,gr in outs:
                for i_,(lst,few) in enumerate(((gr[1],gr[0]),(gr[3],gr[2]))):
                    ruled=(few is None or len(K)<few[0]) if len(K)>1 else (few is None or not (ids<=set(lst) or ids<=set(gr[4])))
                    if not ruled: continue
                    tried[n]+=1
                    if (g,t)[i_]:
                        wrong[n]+=1; print('%s: world %d seed %d: %s %s, which the report rules out (%s); by %s'%(n,i,seed,list(key[1:]),('grows','takes the charter')[i_],few,path),flush=True)
    for n,_ in mods: print('%s: %d worlds, %d coalitions ruled out, searched to depth %d, %d shown to do it'%(n,worlds,tried[n],D,wrong[n]),flush=True)
    print('%d searches, %.0fs'%(searched,time.time()-t0),flush=True)
if __name__=='__main__': main()
