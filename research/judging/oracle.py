"""Bare, checked against the world where every waiver and set-aside does nothing (judging section 4). The judging model's
bare results are computed in a mode with rulings inert; this builds that world instead, from the same events, and judges
it with rulings, as the model judges anything. Each event is admitted again in order. A waiver or set-aside stays an
event and does nothing. A charter block that is no longer a charter block there, its decision closed or its change no
longer applying, stands as a checkpoint at its place with its pins, and the seats it set have no authority: their events
count for nothing. Every event says what it said, about what it read: evidence was made on the version its at names, as
it was made; a pin of a commons that world's charter lacks is none.

That world can't hold every event honestly. Evidence whose at names a block of another commons that isn't one there, or a
charter block that holds otherwise there a name in a range the evidence is judged by, read what the rulings changed: what
it would have said there, nobody can know. Its own test of that, made here from the two worlds and not the model's, is
placed(). Where some evidence can't be placed, five worlds are built: the evidence left out, read by range on that
world's version, made on every version, and each of those two with its result turned over; a value is known only where
all five give it. Then every
known bare value the model gives, each judgment's bare result and states, each block's bare status and chain and each
event's bare level, must be known here and the same; a value the model gives as unknown and this finds known is counted,
never a mismatch. And every waiver or set-aside whose removal alone changes a result in any of its worlds must be named
in its mark. A world that holds verdicts isn't compared: a verdict counts bare by the bare result in its own reach,
whatever it signed (verdicts section 4), which no world with rulings inert can say.

    python3 oracle.py 1200 1      # worlds for rulings below and worlds for rulings on the charter, in turn"""
import os, sys, random
from model import B, Ev, G, bits, root_of, apply, inr, oid, D, UNK, UNKLINE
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
        def __init__(s,g,m0,inert,muted,way):
            s.m0=m0; s.force={}; s.ghost=set(); s.way=way; s.unplaced=set(); M.__init__(s,g,[]); s.inert=inert; s.muted=frozenset(muted)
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
        def placed(s,n):
            """Whether this world can hold evidence as it was made: every block of another commons its at names is one
            here, and no slice it is judged by, of a charter block its at names, has in its range a name whose entry the
            charter there holds otherwise here (for a names slice, a name one holds and the other doesn't)."""
            e=s.E[n]; b=e.body; p=b['p']; X=s.m0.E[p].body['commons'] if p is not None else b.get('commons'); at={X:b['base']}
            for Y,j in b['heads']: at[Y]=j
            for Y,j in at.items():
                if Y!='charter' and j!=G and j not in s.valid: return False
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
            """Evidence's version in this world: as it was made, where this world can hold it. Where it can't, the way this
            world was built says: left out, or read by range on what its at names here (its slices' roots were checked
            where it was made, and an event stays one), its result as made or turned over. With no version here it counts
            for nothing."""
            if n not in s.m0.ats: return super().at_of(n)
            if s.placed(n): s.ats[n]=s.m0.ats[n]; return s.ats[n]
            s.unplaced.add(n)
            if s.way=='out': s.ats[n]=NONE; return NONE
            if s.way.endswith('over'): b=s.E[n].body; b['result']={'pass':'fail','fail':'pass'}.get(b['result'],b['result'])
            if s.way.startswith('every'): s.ats[n]=s.m0.ats[n]; return s.ats[n]
            V=s.derive_at(n,s.mani); s.ats[n]=V if V is not None else NONE; return s.ats[n]
        def made(s,j,V):
            if s.way.startswith('every') and j in s.unplaced: return True                # made on whatever version is judged
            return super().made(j,V)
    return World
NONE=(None,None,{})                                                                # no version: never of an obligation's commons
WAYS=('out','by-range','by-range-over','everywhere','everywhere-over')
def rebuild(m0,M,inert=False,muted=(),way='out'):
    """The world from m0's events, admitted again in order. None if some event that was one isn't one there."""
    m=world_of(M)(m0.gen,m0,inert,muted,way); m.body.update(m0.body)                 # a block id names its body, a fact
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
        if m.admit(e2) is None: return None
    return m
def worlds(m0,M,inert=False,muted=()):
    """The worlds bare can be: one, where every event can be held as made; else one for each way."""
    w=rebuild(m0,M,inert,muted,'out')
    if w is None: return None
    if not w.unplaced: return [w]
    out=[w]
    for way in WAYS[1:]:
        x=rebuild(m0,M,inert,muted,way)
        if x is None: return None
        out.append(x)
    return out
def known(vals):
    """What the worlds give: their value where all agree, else UNK."""
    return vals[0] if all(v==vals[0] for v in vals[1:]) else UNK
def compare(m,R,c,contexts,M,stats,bad,w,removals=True,verdicts=False):
    S=lambda k,v=True: stats.__setitem__(k,stats.get(k,0)+bool(v)); N=lambda k,n: stats.__setitem__(k,stats.get(k,0)+n)
    if not verdicts and any(e is not None and e.kind=='verdict' for e in m.E):     # bare currency isn't an inert world's
        S('worlds with verdicts, not compared'); return
    Ws=worlds(m,M,inert=True)
    if Ws is None: bad.append((w,'an event is not one with rulings inert')); return
    S('worlds'); S('worlds with evidence that can\'t be placed',len(Ws)>1); N('evidence that can\'t be placed',len(Ws[0].unplaced))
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
        for bid in (Ws[0].chain(R,X,cs[0])[0][1:] if mc is UNK else mc[0][1:]):
            cmp('status',m.bstatus(R,X,bid,c),[x.status(R,X,bid,c2) for x,c2 in zip(Ws,cs)])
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
    for w in range(N):
        r=random.Random(seed*7477+w); b=(sim.below_world if w%2 else sim.charter_world)(Rec,r); m=b.m
        if not m.fit: continue
        compare(m,b.R(),b.ch(),sim.contexts,model.Model,stats,bad,w)
    for k,v in sorted(stats.items()): print('  %-48s %d'%(k,v))
    print(len(bad),'mismatches'); [print(x) for x in bad[:12]]
