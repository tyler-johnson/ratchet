"""Bare, checked against the world where every waiver and set-aside does nothing (judging section 4). The judging model's
bare results are computed in a mode with rulings inert; this builds that world instead, from the same events, and judges
it with rulings, as the model judges anything. Each event is admitted again in order. A waiver or set-aside stays an
event and does nothing. A charter block that is no longer a charter block there, its decision closed or its change no
longer applying, stands as a checkpoint at its place with its pins, and the seats it set have no authority: their events
count for nothing. Every event says what it said, about what it read: evidence it can hold as made is made on the version
its at names in that world, derived there; a pin of a commons that world's charter lacks is none.

That world can't hold every event honestly. Evidence whose at names a block of another commons that isn't one there (the
block its event reports, by its id, on the chain there in the evidence's reach or with a report valid there), or a
charter block that holds otherwise there a name in a range the evidence is judged by, read what the rulings changed: what
it would have said there, nobody can know. Its own test of that, made here from the two worlds and not the model's, is
placed(). Where some evidence can't be placed, five worlds are built: the evidence left out; read by range on that
world's version; made on every version that agrees with what it read of what that world holds as made, the charter and
what isn't a block there matching anything, but a proposed version still holding what its change sets and removes; and
each of those two with its result turned over. A value is known only
where all five give it. Then every
known bare value the model gives, each judgment's bare result and states, each block's bare status and chain and each
event's bare level, must be known here and the same; a value the model gives as unknown and this finds known is counted,
never a mismatch. And every waiver or set-aside whose removal alone changes a result in any of its worlds must be named
in its mark. A verdict signs the outcome: where it was true with rulings, in each world built it signs what that world
computes in its own reach, open or closed, as verdicts section 4 counts it bare by the bare result in its own reach,
whatever it signed; its block, rule and version must still be that world's. So a ruling in a verdict's own reach that
closed it there is one whose removal alone changes a result (A268). One false with rulings is as made, judged in that
world; where it was false only by its result and that world's judged decision in its own reach isn't the one with rulings,
or false with rulings by its block, rule or version and those are that world's in its own reach, nobody knows what it
would have signed, so the worlds are built again with each such verdict's result turned over (A275, A279). On the verdicts
model it compares, besides, every proposal's bare certificate for each certified term of the bare rule, each act's bare
answer for every live seat and share, and each first report's and charter block's judgment with its maker apart, as
blocks are judged (P150). A block valid only bare, on an unknown bare line, is a status the model holds as unknown.

    python3 oracle.py 1200 1           # worlds for rulings below and worlds for rulings on the charter, in turn
    python3 oracle.py 1200 1 verdicts  # worlds with verdicts among rulings, and worlds for marks at a pin"""
import os, sys, random
from model import B, Ev, G, bits, root_of, apply, inr, oid, D, UNK, UNKLINE, fits, agrees
def defs(m0):
    """Every obligation definition the model's events and charters hold, by id."""
    if not hasattr(m0,'_defs'):
        out={}
        for c in [m0.root]+list(m0.blocks.values()):
            for n,v in c.state.items():
                if n.startswith('oblige/'): out[oid(v[1])]=v[1]
        for e in m0.E:
            if e is None: continue
            if e.kind=='proposal': out.update((oid(d),d) for d in e.body.get('obliges',()))
            if e.kind=='obligation': out[oid(e.body['def'])]=e.body['def']
        m0._defs=out
    return m0._defs
def world_of(M):
    class World(M):
        """M with some rulings doing nothing, and charter blocks forced to checkpoints where they no longer are blocks."""
        def __init__(s,g,m0,inert,muted,way,vway='made'):
            s.m0=m0; s.force={}; s.ghost=set(); s.way=way; s.vway=vway; s.either=set(); s.unplaced=set(); M.__init__(s,g,[],**({'kernels':m0.kernels} if hasattr(m0,'kernels') else {})); s.inert=inert; s.muted=frozenset(muted)
        def true(s,j):
            """A verdict here, in a world with verdicts: it signs the outcome, so where it was true with rulings it may have
            signed either result, and here signs what this world computes in its own reach (verdicts section 4). Its block,
            rule and version must still be this world's there. One false with rulings is as it was made, judged here; but
            where it was false only by its result and this world's judged decision in its own reach is not the one with
            rulings, or false with rulings by its block, rule or version and those are this world's there, nobody knows
            what it would have signed: then the worlds are built twice, it as made and turned over (P137, P141). One
            unknown with rulings, held, stays so."""
            if s.BARE: return s.ruled_call(s.true,j)
            if j in s.truth: return s.truth[j]
            t0=s.m0.true(j)
            if t0 is None: s.truth[j]=t0; return t0
            b=s.E[j].body; keep=b['result']
            if t0 is False:
                t=M.true(s,j)
                if s.tbr.get(j) and (not s.m0.tbr.get(j) or s.ownruled[j]!=s.m0.ownruled[j]):      # P137, P141
                    s.either.add(j)
                    if s.vway=='over': b['result']={'open':'closed','closed':'open'}[keep]; s.truth.pop(j,None); t=M.true(s,j)
                return t
            for res in ('open','closed'):
                b['result']=res; s.truth.pop(j,None)
                if M.true(s,j): return True
            b['result']=keep; return s.truth[j]
        def forced_block(s,n):
            ch=s.line(s.reach[n]&~(1<<n)); c=B.Charter(); c.at=n; c.up=ch; c.height=ch.height+1; c.state=ch.state; c.live=dict(ch.live)
            c.pins={X:v for X,v in s.E[n].body['pins'].items() if 'commons/'+X in c.state}; c.reach=s.reach[n]; c.ends={}; c.named=[]; c.sponsors={}; c.inforce=True; c.change=False
            for name,to in s.force[n]:
                ref=('seat',n,name); s.grants[ref]=dict(acts=set(to[2]),may=True,max=None,at=None,path=(ref,),sound=True); s.ghost.add(ref); s.voices.pop(ref,None)
            return c
        def may_pin(s,*a): return True                                             # pins stand as they are
        def _full(s,i,R,ch,weak): return False if s.grants[s.E[i].under]['path'][0] in s.ghost else super()._full(i,R,ch,weak)
        def _level(s,i,R,ch): return 0 if s.grants[s.E[i].under]['path'][0] in s.ghost else super()._level(i,R,ch)
        def charter_block(s,n):
            if n in s.force: return s.forced_block(n)
            if s.grants[s.E[n].under]['path'][0] in s.ghost: return None                # its maker has no authority here
            b=s.E[n].body; ch=s.line(s.reach[n]&~(1<<n)); new=None if ch is None else s.apply(ch.state,b['change'])
            if new is None: return super().charter_block(n)
            keep=b['pins']; b['pins']={X:v for X,v in keep.items() if 'commons/'+X in new}   # pins stand, of the commons it has
            try: return super().charter_block(n)
            finally: b['pins']=keep
        def here(s,n,Y,j):
            """Whether a block of a commons other than the charter that evidence's at names is one here: the block the
            event it names reports, by its id, where in the evidence's own reach it is on the chain here or a report of it
            is valid here; genesis unless the charter in force in the evidence's own reach has that commons with rulings
            and not here."""
            R=s.reach[n]; c=s.line(R)
            if j!=G:
                bid=B.block_id(s.E[j].body)
                if c is not None and Y in c.pins and bid in s.chain(R,Y,c)[0]: return True
                return any(i in s.valid and s.valid[i][0]==bid for i in bits(R))
            c0=s.m0.line(s.m0.reach[n])
            return c is not None and ('commons/'+Y in c.state or 'commons/'+Y not in c0.state)
        def mani_of(s,n):
            """The manifests evidence n's at names here: a block of another commons by the block its event reports, where
            that block is one here."""
            def f(j,X):
                if X=='charter' or j==G: return s.mani(j,X)
                e=s.E[j]
                return s.manifest(B.block_id(e.body)) if e is not None and e.kind=='block' and e.body['commons']==X and s.here(n,X,j) else None
            return f
        def placed(s,n):
            """Whether this world can hold evidence as it was made: its at names a version here (every block of another
            commons it names is one here, and its change applies to its base here), and no slice it is judged by, of the
            charter block its at names, has in its range a name whose entry the charter there holds otherwise here (for a
            names slice, a name one holds and the other doesn't)."""
            e=s.E[n]; b=e.body; p=b['p']; X=s.m0.E[p].body['commons'] if p is not None else b.get('commons'); at={X:b['base']}
            for Y,j in b['heads']: at[Y]=j
            for Y,j in at.items():
                if Y!='charter' and not s.here(n,Y,j): return False
            if s.derive_at(n,s.mani_of(n)) is None: return False
            if 'charter' not in at: return True
            j=at['charter']; A=s.m0.gen if j==G else s.m0.blocks[j].state; Bm=s.gen if j==G else s.blocks[j].state
            d=defs(s.m0).get(b['ob'])
            sl=[x[:4] for x in b['slices']] if 'narrow/'+b['kind'] in s.m0.grants[e.under]['acts'] and b['slices'] else [(None,'',None,'full')]+[(Y,'',None,'full') for Y in (D(d)['reads'] if d else ())]
            for of,lo,hi,view in sl:
                if (of if of is not None else X)!='charter': continue
                diff=set(A)^set(Bm) if view=='names' else {k for k in set(A)|set(Bm) if A.get(k)!=Bm.get(k)}
                if any(inr(k,lo,hi) for k in diff): return False
            return True
        def at_of(s,n):
            """Evidence's version in this world: where this world can hold it as it was made, the version its at names
            here, derived in this world (its slices' roots were checked where it was made, and an event stays one). Where it
            can't, the way this world was built says: left out; read by range on what its at names here; or made on every
            version that agrees with what it read of what this world holds as made, the charter and what isn't a block here
            matching anything; its result as made or turned over. With no version here it counts for nothing."""
            if n not in s.m0.ats: return super().at_of(n)
            if s.placed(n): V=s.derive_at(n,s.mani_of(n)); s.ats[n]=V; return V
            s.unplaced.add(n)
            if s.way=='out': s.ats[n]=NONE; return NONE
            if s.way.endswith('over'): b=s.E[n].body; b['result']={'pass':'fail','fail':'pass'}.get(b['result'],b['result'])
            if s.way.startswith('every'):
                b=s.E[n].body; p=b['p']; X=s.m0.E[p].body['commons'] if p is not None else b.get('commons'); dt={'charter'}
                for Y,j in ((X,b['base']),)+tuple(b['heads']):
                    if Y!='charter' and not s.here(n,Y,j): dt.add(Y)
                if X in dt: dt.add(None)
                V=Loose(s.m0.ats[n]); V.doubt=frozenset(dt); s.ats[n]=V
                if None in dt and p is not None: V.fixed={nm:to for nm,_,to in s.m0.E[p].body['change']}   # its change is made, on whatever base
                return V
            V=s.derive_at(n,s.mani_of(n)); s.ats[n]=V if V is not None else NONE; return s.ats[n]
        def made(s,j,V):
            A=s.ats.get(j)
            if isinstance(A,Loose):                                                      # made on every version that agrees
                dt=A.doubt
                return A[0]==V[0] and (fits(V[1],A.fixed) if None in dt else root_of(A[1])==root_of(V[1])) and all(Y in dt or Y in V[2] and root_of(M)==root_of(V[2][Y]) for Y,M in A[2].items())
            return super().made(j,V)
        def match(s,j,sl,V):
            A=s.ats.get(j); da=getattr(A,'doubt',()); dv=getattr(V,'doubt',())
            if not da and not dv: return super().match(j,sl,V)
            return A is not None and all(agrees(of,lo,hi,v,A,da,getattr(A,'fixed',{}),V,dv,getattr(V,'fixed',{}),s.get,s.rr) for of,lo,hi,v in sl)
    return World
NONE=(None,None,{})                                                                # no version: never of an obligation's commons
class Loose(tuple):
    """A version as evidence was made, with the parts this world can't hold as made (doubt) matching anything, but a
    proposed version in doubt still holds what its change fixes (fixed)."""
    doubt=frozenset(); fixed={}
WAYS=('out','by-range','by-range-over','everywhere','everywhere-over')
def rebuild(m0,M,inert=False,muted=(),way='out',vway='made'):
    """The world from m0's events, admitted again in order. None if some event that was one isn't one there."""
    m=world_of(M)(m0.gen,m0,inert,muted,way,vway); m.body.update(m0.body)                 # a block id names its body, a fact
    for k,e in enumerate(m0.log):
        if m0.E[k] is None: m.E.append(None); m.reach.append(0); continue          # not an event with rulings: none bare
        e2=Ev(e.kind,e.under,e.seq,e.prev,e.seen,dict(e.body))
        if e.kind=='block' and e.body['commons']=='charter':
            pv=e.body['prev']; st=m.gen if pv==G else m.blocks[pv].state if pv in m.blocks else None
            new=None if st is None else apply(st,e.body['change'])
            if new is not None:
                e2.body['root']=root_of(new); n=m.admit(e2)
                if n is not None: continue
                m.E.pop(); m.reach.pop()
                for name,_,to in e.body['change']:
                    if name.startswith('seat/') and to is not None: m.voices.pop(('seat',k,name[5:]),None)
            m.force[k]=[(name[5:],to) for name,_,to in e.body['change'] if name.startswith('seat/') and to is not None]
            e2=Ev(e.kind,e.under,e.seq,e.prev,e.seen,dict(e.body,change=(),proposal=None,root=root_of(st if st is not None else {})))
        n=m.admit(e2)
        if n is None: return None
        if e.kind=='verdict': m.true(n)                                            # it signs what this world computes, before anything reads it
    return m
def worlds(m0,M,inert=False,muted=()):
    """The worlds bare can be: one, where every event can be held as made; else one for each way. Where some verdict false
    with rulings only by its result has another judged decision in its own reach in one of them, or one false with rulings
    by its block, rule or version has them there, each again with every such verdict's result turned over."""
    out=[]
    for vway in ('made','over'):
        for way in WAYS:
            x=rebuild(m0,M,inert,muted,way,vway)
            if x is None: return None
            out.append(x)
            if not out[0].unplaced: break
        if not any(x.either for x in out): break
    return out
def known(vals):
    """What the worlds give: their value where all agree, else UNK."""
    return vals[0] if all(v==vals[0] for v in vals[1:]) else UNK
def verdicts_extra(m,R,c,Ws,cs,cmp,S):
    """On the verdicts model, what the judgments above don't hold: for every proposal in R, its bare certificate, the
    verdicts counted bare for each certified term of the bare rule, null (unknown) where the bare line is unknown or any
    verdict of that term has unknown currency (proofs section 3, P146); each act's bare answer, for every live seat and
    share; and the judgment of each first report and charter block in R with its maker apart, as blocks are judged."""
    def terms(r):
        if r[0] in('all','any'): return [y for x in r[1:] for y in terms(x)]
        if r[0]=='changes': return terms(r[3])
        return [r]+terms(r[4]) if r[0]=='certified' else []
    t=m.twin(c); props=[p for p in bits(R) if m.E[p].kind=='proposal']
    for p in props:
        X=m.E[p].body['commons']; br=None if t is UNKLINE else m.bare_call(m.rules,p,t)   # every rule on the bare span (P251)
        if br is not None:
            wr=[W.rules(p,cw) for W,cw in zip(Ws,cs)]
            if any(r_!=br for r_ in wr): cmp('rule',br,wr); continue                  # the bare charter is each world's
            for i,term in enumerate([y for r_ in br for y in terms(r_[1])]):
                x=m.bare_certified(term,p,R,c,None,None)
                cmp('certificate',UNK if x is UNK else sorted(x),[sorted(W.judges(term,p,R,cw,None,None)[2]) for W,cw in zip(Ws,cs)])
        if X!='charter' and X in c.pins:
            for u in [x for x in c.live.values()]+[j for j in bits(R) if m.E[j].kind=='share' and j in m.grants]:
                cmp('permit',m.bare_permits(p,R,u),[False if u in W.ghost or u not in W.grants else W.permits(p,R,u) for W in Ws])
    ctx=[(m.E[j].body['proposal'],m.reach[j]&~(1<<j),m.E[j].body['height'],j) for j in sorted(m.valid) if (R>>j)&1 and m.E[j].body['proposal'] is not None and m.E[m.E[j].body['proposal']].kind=='proposal']
    ctx+=[(m.E[n].body['proposal'],cb.reach&~(1<<n),None,n) for n,cb in sorted(m.blocks.items()) if (R>>n)&1 and m.E[n].body['proposal'] is not None]
    for p,r,h,j in ctx:
        o=m.vo(m.seat_of(j)); cmp('judgment with its maker apart',m.judge(p,r,m.line(r),h,o)['bare'],[W.judge(p,r,W.line(r),h,o)['open'] for W in Ws])
def compare(m,R,c,contexts,M,stats,bad,w,removals=True):
    S=lambda k,v=True: stats.__setitem__(k,stats.get(k,0)+bool(v)); N=lambda k,n: stats.__setitem__(k,stats.get(k,0)+n)
    S('worlds with verdicts',any(e is not None and e.kind=='verdict' for e in m.E))
    Ws=worlds(m,M,inert=True)
    if Ws is None: bad.append((w,'an event is not one with rulings inert')); return
    S('worlds'); S('worlds with evidence that can\'t be placed',len(Ws[0].unplaced)>0); N('verdicts false only by their result, signing as made and turned over',len(set().union(*[x.either for x in Ws]))); N('evidence that can\'t be placed',len(Ws[0].unplaced))
    N('charter blocks forced to checkpoints',len(Ws[0].force)); t=m.twin(c); S('worlds whose charter line differs bare',t is not c); S('worlds whose bare line is unknown',t is UNKLINE)
    N('charter blocks not known in force bare',sum(m.inforce(x) is not True for x in m.path(c)[1:]))
    def cmp(what,mine,vals):
        """The model's bare value against the worlds'."""
        o=known(vals)
        if mine is UNK:
            S(what+', unknown'); S(what+', unknown but every world agrees',o is not UNK); return
        S(what)
        if o is UNK: bad.append((w,'the model knows a bare '+what+' the worlds differ on',mine,vals))
        elif mine!=o: bad.append((w,'a bare '+what+' differs',mine,o))
    cs=[x.line(R) for x in Ws]
    for X in c.pins:
        mc=m.bare_chain(R,X,c); cmp('chain',mc,[x.chain(R,X,c2) for x,c2 in zip(Ws,cs)])
        for bid in (Ws[0].chain(R,X,cs[0])[0][1:] if mc is UNK else mc[0][1:]):     # a block valid only bare, on an unknown line: the model holds no body
            cmp('status',m.bstatus(R,X,bid,c) if bid in m.body else UNK,[x.status(R,X,bid,c2) if bid in x.body else 'no block' for x,c2 in zip(Ws,cs)])
    for i in bits(R):
        bl=m.bare_level(i,R,c); cmp('level',bl,[x.level(i,R,c2) for x,c2 in zip(Ws,cs)])
        S('levels that differ bare',bl is not UNK and bl!=m.level(i,R,c))
    rul=[k for k in bits(R) if m.E[k].kind=='ruling' and m.E[k].body['say'] in('waive','set-aside')]
    ctxs=contexts(m,R,c); Js=[]
    for ctx in ctxs:
        p,RR,ch,h=ctx[:4]; J=m.judge(p,RR,ch,h); J2=[x.judge(p,RR,x.line(RR),h) for x in Ws]; S('judgments'); Js.append(J)
        S('judgments whose line differs bare',m.twin(ch) is not ch); S('judgments a ruling changed',J['open']!=J['bare'])
        S('judgments a ruling changed, the line differing bare',J['open']!=J['bare'] and m.twin(ch) is not ch)
        S('bare states that differ from the states',any(v[0]!=v[1] for v in J['states'].values()))
        cmp('result',J['bare'],[x['open'] for x in J2])
        if J['bare'] is UNK and not J['mark']: bad.append((w,'an unknown bare result names no ruling',ctx[:4]))
        if any(v[1] is UNK and not v[2] for v in J['states'].values()): bad.append((w,'an unknown bare state names no ruling',ctx[:4]))
        if m.twin(ch) is UNKLINE: cmp('state',UNK,[0]); continue
        for i in sorted(set(J['states'])|{i for x in J2 for i in x['states']}):
            v=J['states'].get(i); cmp('state',None if v is None else v[1],[x['states'][i][0] if i in x['states'] else None for x in J2])
    if hasattr(m,'judges'): verdicts_extra(m,R,c,Ws,cs,cmp,S)
    if not removals: return
    for k in rul:                                                                  # a ruling whose removal alone flips a result is named
        W3=worlds(m,M,muted={k})
        if W3 is None: bad.append((w,'an event is not one with a ruling inert',k)); continue
        for ctx,J in zip(ctxs,Js):
            p,RR,ch,h=ctx[:4]
            if not (RR>>k)&1: continue
            S('single removals'); flips=[x.judge(p,RR,x.line(RR),h)['open']!=J['open'] for x in W3]
            if any(flips) and J['open']!=J['bare'] and k not in J['mark']: bad.append((w,'a ruling that flips the result is not in the mark',ctx[:4],k))
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))
    import model, sim
    class Rec(model.Model):
        def admit(s,e):
            if not hasattr(s,'log'): s.log=[]
            s.log.append(e); return super().admit(e)
    N=int(sys.argv[1]) if len(sys.argv)>1 else 200; seed=int(sys.argv[2]) if len(sys.argv)>2 else 1; stats={}; bad=[]
    if sys.argv[3:4]==['verdicts']:                                              # worlds with verdicts, on the verdicts model
        import importlib.util
        VD=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','verdicts')
        def load(name,path,as_model=None):
            spec=importlib.util.spec_from_file_location(name,path); mod=importlib.util.module_from_spec(spec); keep=sys.modules.get('model')
            if as_model is not None: sys.modules['model']=as_model
            try: spec.loader.exec_module(mod)
            finally: sys.modules['model']=keep
            return mod
        VM=load('verdicts_model',os.path.join(VD,'model.py')); VS=load('verdicts_sim',os.path.join(VD,'sim.py'),VM)
        class VRec(VM.Model):
            def admit(s,e):
                if not hasattr(s,'log'): s.log=[]
                s.log.append(e); return super().admit(e)
        for w in range(N):
            r=random.Random(seed*7489+w); b=(VS.marked if w%3==2 else VS.ruled)(VRec,r); m=b.m
            if not m.fit: continue
            stats['verdicts']=stats.get('verdicts',0)+sum(e is not None and e.kind=='verdict' for e in m.E)
            compare(m,b.R(),b.ch(),sim.contexts,VM.Model,stats,bad,w)
    else:
      for w in range(N):
        r=random.Random(seed*7477+w); b=(sim.below_world if w%2 else sim.charter_world)(Rec,r); m=b.m
        if not m.fit: continue
        compare(m,b.R(),b.ch(),sim.contexts,model.Model,stats,bad,w)
    for k,v in sorted(stats.items()): print('  %-48s %d'%(k,v))
    print(len(bad),'mismatches'); [print(x) for x in bad[:12]]
