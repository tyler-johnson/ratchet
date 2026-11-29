"""Single removals the repo's oracle doesn't make, at one leaf (R, c) of a verdicts-model world: against every judgment a
block, an answer or an act is made of, not only those judged with nobody apart. A waiver or set-aside whose removal alone
(the world rebuilt with it inert, every other ruling as it is) flips the result of a judgment that differs must be in
that judgment's mark:
  maker    each first report's and charter block's judgment with its maker apart, as blocks are judged (the dump's
           'landings' and 'charters')
  decided  the judged decision (stripped) at each landing, where each proposal stands, and in each verdict's own reach
  act      each act's judgment, onto the head with the actor apart (the dump's 'permits'), for every live seat and share
  pin      each first report judged again at its first pin, read in the rebuilt world the same way
Also, for each, a state that differs and whose removal alone changes it with rulings, unnamed in the state's mark
(reported apart: the text promises that only of the decision). Returns a list of findings; counts go into stats."""
import nest14 as N
VM=N.VM; VD=N.VD; ORACLE=N.ORACLE; bits=VM.bits; UNK=VM.UNK
def ctxs(m,R,c):
    out=[]
    for j in sorted(m.valid):
        if not (R>>j)&1: continue
        p=m.E[j].body['proposal']
        if p is not None and m.E[p] is not None and m.E[p].kind=='proposal':
            r=m.reach[j]&~(1<<j); h=m.E[j].body['height']
            out.append(('maker',p,r,h,VD.maker(m,j))); out.append(('decided',p,r,h,None))
    for n,cb in sorted(m.blocks.items()):
        if (R>>n)&1 and m.E[n].body['proposal'] is not None and n in [x.at for x in m.path(c)]:
            out.append(('maker',m.E[n].body['proposal'],cb.reach&~(1<<n),None,VD.maker(m,n)))
    props=[p for p in bits(R) if m.E[p].kind=='proposal']
    for p in props: out.append(('decided',p,R,None,None))
    for v in [j for j in bits(R) if m.E[j].kind=='verdict']:
        m.true(v)
        if v in m.ownctx: p,r,ch,below=m.ownctx[v]; out.append(('decided',p,r,below,None))
    ac=VD.actors(m,R,c)
    for p in props:
        X=m.E[p].body['commons']
        if X=='charter' or X not in c.pins: continue
        for u in ac:
            if m.could_report(u,R,c,X): out.append(('act',p,R,len(m.chain(R,X,c)[0]),m.vo(m.grants[u]['path'][0])))
    return list(dict.fromkeys(out))
def judge(M,kind,p,r,h,o): return M.judge(p,r,M.line(r),h,o,kind=='decided')
def pins(M,R,c):
    out={}
    for X in c.pins:
        for h,b in enumerate(M.chain(R,X,c)[0][1:],1):
            for j,J in M.pin_judgments(M.reports(b,h,R,X,c),X,h,c):
                if J not in (None,'held'): out[(X,h,b,j)]=J
    return out
def check(m,R,c,stats):
    S=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n)
    out=[]; C=ctxs(m,R,c); J0={x:judge(m,*x) for x in C}; P0=pins(m,R,c)
    S('extra judgments',len(J0)); S('extra judgments that differ',sum(J['open']!=J['bare'] for J in J0.values())); S('extra pin re-judgments',len(P0))
    S('extra pin re-judgments that differ',sum(J['open']!=J['bare'] for J in P0.values()))
    rul=[k for k in bits(R) if m.E[k].kind=='ruling' and m.E[k].body['say'] in('waive','set-aside')]
    for k in rul:
        W3=ORACLE.worlds(m,VM.Model,muted={k})
        if W3 is None: continue
        for x,J in J0.items():
            kind,p,r,h,o=x
            if not (r>>k)&1: continue
            S('extra removals '+kind)
            Js=[judge(W,*x) for W in W3]
            if J['open']!=J['bare'] and k not in J['mark'] and any(y['open']!=J['open'] for y in Js):
                out.append(('unnamed: '+kind,(p,r,h,o),k,J['open'],J['bare'],sorted(J['mark'])))
            for i,(st,bare,mk,_) in J['states'].items():
                if st!=bare and k not in mk and any(i in y['states'] and y['states'][i][0]!=st for y in Js): S('state-level unnamed (not promised) '+kind)
        if P0:
            Ps=[pins(W,R,W.line(R)) for W in W3]
            for key,J in P0.items():
                S('extra removals pin')
                if J['open']!=J['bare'] and k not in J['mark'] and any(key in P and P[key]['open']!=J['open'] for P in Ps):
                    out.append(('unnamed: pin re-judgment',key,k,J['open'],J['bare'],sorted(J['mark'])))
    return out
