"""Breaks the checker in model.py one rule at a time. The scenarios or the checks in sim.py must notice."""
import os, sys, types
import model, sim
SRC=open(__file__.replace('mutants.py','model.py')).read()
M=[
# the checking algorithm, step by step
("        if lid!=s.lid: raise Refused('other-ledger')\n","","genesis need not be the ledger's"),
("        if any(w[0][0]!=lid for w in evs): raise Refused('other-ledger')","        pass","events of another ledger"),
("        if ids!=sorted(set(ids)): raise Refused('not-canonical')","        pass","events in any order, or twice"),
("        if ids!=sorted(set(ids)): raise Refused('not-canonical')","        if len(ids)!=len(set(ids)): raise Refused('not-canonical')","events in any order"),
("        if any(b not in s.store for b in base): raise Refused('no-base')","        pass","a base it doesn't hold"),
("        S=closure(pool,A)-closure(pool,base)","        S=closure(pool,A)","a delta must list what the checker holds"),
("        if set(ids)-S: raise Refused('extra')\n","","events beyond the reach"),
("        if set(ids)-S: raise Refused('extra')\n","        if set(ids)-closure(pool,A): raise Refused('extra')\n","a delta may list what its base holds"),
("        if set(ids)-S: raise Refused('extra')\n        if S-set(ids): raise Refused('missing')\n        m,idx=s.rebuild(entries,kernels,pool,closure(pool,A))",
 "        m,idx=s.rebuild(entries,kernels,pool,set(pool))","judged over everything listed and held"),
("            if k is None or sg!=sign(k,i): raise Refused('not-an-event')","            if k is None: raise Refused('not-an-event')","signatures unchecked"),
("            if m.ids[n]!=i: raise Refused('not-an-event')","            pass","an event need not be its one encoding"),
("                if v is not None: raise Held(v)\n","","a charter block it can't judge is refused, not held"),
("        if ch is None: raise Refused('two-lines')","        if ch is None: ch=m.line(m.reach[idx[A[0]]])","two lines judged on the first anchor's"),
("            if t is None or t not in {c.at for c in m.path(ch)}: raise Refused('off-line')","            pass","off the checker's line"),
("        if got!=ans: raise Refused('differs')","        if got[2:]!=ans[2:]: raise Refused('differs')","the answer's line and version unchecked"),
("        s.store.update(new); return ('accepted',got)","        return ('accepted',got)","a checker keeps nothing it checked"),
("        got=answer(m,R,s.question(q,idx),ids_of(m))","        got=answer(m,R,s.question(q,idx),ids_of(m)) if not(q[0]=='in' and q[1] in s.store) else (m.ids[ch.at],m.kv(ch),True)","an event it holds is in any reach"),
# what an answer holds
("    return (bool(J['open']),bool(J['bare']),ids(J['mark']),st,","    return (bool(J['open']),bool(J['bare']),(),st,","judgments without their marks"),
("    return (bool(J['open']),bool(J['bare']),ids(J['mark']),st,","    return (bool(J['open']),bool(J['open']),ids(J['mark']),st,","judgments without what they would have been"),
("st=tuple(sorted((i,STATE.index(a),STATE.index(b),ids(mk))","st=tuple(sorted((i,STATE.index(a),STATE.index(a),ids(mk))","states without what they would have been"),
("ids(J.get('cert',())),ids(J.get('certb',())))","(),())","judgments without their certificate"),
("tuple(sorted(I(x) for x in m.block_marks(R,X,bid,ch))))","())","a status without the block's marks"),
("    bst='unmatched' if not evs else","    bst=st if True else","a status without what it would have been"),
("        reps.append((I(j),I(p),enc(Jo,I),None if Jp is None else enc(Jp,I)))","        reps.append((I(j),I(p),enc(Jo,I),None))","a status without its re-judgments at the pin"),
("    final=any(X in c.pins and len(m.back(c.pins[X]))>h for c in m.path(ch)[1:])","    final=True","every status final"),
("    final=any(X in c.pins and len(m.back(c.pins[X]))>h for c in m.path(ch)[1:])","    final=bid in m.chain(R,X,ch)[0]","final once on the chain"),
("    final=any(X in c.pins and len(m.back(c.pins[X]))>h for c in m.path(ch)[1:])","    final=any(X in c.pins and len(m.back(c.pins[X]))>=h for c in m.path(ch)[1:])","final once the block below is pinned"),
("    return (I(ch.at),m.kv(ch),res)","    return (None,m.kv(ch),res)","an answer that doesn't name its line"),
("        if at is not None: L=m.landed(p,R,ch)","        if False: L=m.landed(p,R,ch)","a landed proposal answered where it stands"),
("                if js: return min(js,key=s.ids.__getitem__)","                if js: return js[0]","the lowest id by arrival"),
("    elif k=='in': res=bool(sub(q[1]))","    elif k=='in': res=True","every event in every reach"),
("and not any(m.cuts(q,R,ch) for q in path) \\","\\","standing ignores cuts"),
("and m.branch(g,R,ch) is None\n","\n","standing ignores a branch"),
# held, never branded
("    if m.impl is not None and m.kv(ch) not in m.impl: raise Held(m.kv(ch))","    pass","a kernel judges versions it lacks"),
("        if m.valid[j][2]: lacks(m,m.line(m.reach[j]&~(1<<j)))\n","        pass\n","a report under a version it lacks is judged anyway"),
("        if Jp=='held': raise Held(pin_version(m,j,X,ch))","        pass","a re-judgment under a version it lacks is judged anyway"),
("        if t is None: raise Held(m.kv(m.line(m.reach[v]&~(1<<v))))\n","","a verdict whose truth it can't know is false"),
("        lacks(m,ch); X=m.E[p].body['commons']; Jd=None","        X=m.E[p].body['commons']; Jd=None","an act judged under a version it lacks"),
# subjects
("    if X=='charter' or X not in ch.pins or not any(j in m.valid and m.valid[j][0]==bid and m.E[j].body['commons']==X for j in bits(R)): raise Refused('no-subject')","    if X=='charter' or X not in ch.pins: raise Refused('no-subject')","a status of a block outside the reach"),
# what a reference is
("    return p is not None and p[0][1]=='proposal' and p[0][6].get('commons')=='charter'","    return False","a charter verdict's at is no reference"),
]
# Deleted as equivalent: judging over every event rebuilt rather than the anchors' reach. Only the anchors' reach is
# rebuilt, so every event rebuilt is in it already.
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))
    n=int(sys.argv[1]) if len(sys.argv)>1 else 60; alive=[]; by={}; scen=0
    for a,b,name in M:
        assert SRC.count(a)==1,(SRC.count(a),name)
        mod=types.ModuleType('mutant'); mod.__file__=__file__.replace('mutants.py','model.py'); exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__)
        try:
            sc=[k for k,v in sim.scenarios(mod) if not v]
            f=sim.check(mod,n,5) if not sc else {}
        except Exception as x: sc=[]; f={type(x).__name__:str(x)[:60]}
        if not sc and not f: alive.append(name)
        scen+=bool(sc); by[name]=sc[:1] or [k for k in f if k!='worlds'][:1]
    for k,v in by.items(): print('%-58s %s'%(k,v))
    print(len(M),'mutants:',len(M)-len(alive),'caught,',len(M)-len(alive)-scen,'of them by random worlds alone; unnoticed:',alive)
