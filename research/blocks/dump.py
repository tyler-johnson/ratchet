"""Worlds as JSON, and what the model says of them. Usage: dump.py <worlds> <seed> <worlds file> [answers file]"""
import json, random, sys
import sim
from model import G, Model, bits, root_of, block_id
def plain(v): return sorted(v.items(),key=repr) if isinstance(v,dict) else v
def lie(W):
    """A well-formed event with something wrong in it, or something a careful member wouldn't write."""
    r,m=W.r,W.m; c=r.choice(m.leaves()); A=m.on(c); gs,_=W.live(c); u=r.choice(gs); ids=list(bits(A)); k=r.random()
    if not ids: return
    def get(kind,X=None):
        o=[j for j in ids if m.E[j].kind==kind and (X is None or m.E[j].body['commons']==X)]
        return r.choice(o) if o else None
    if k<.3:                                              # a proposal pushed through by everyone, then its block, with a lie
        st=c.state; q=r.choice(['drop','foreign','lock','noprop','side','seat','noorder','bad','twice'])
        ended=lambda ref: ('ended',ref,tuple((m.E[j].under,j) for j in r.sample(ids,min(3,len(ids)))))
        x=r.choice(W.names); cur=st.get('seat/'+x); other=r.choice(list(m.grants))
        ch={'drop':(('commons/main',('commons',),None),),'foreign':(('seat/'+x,cur,('seat','z',('order','propose','rule'))),('ended/'+x,st.get('ended/'+x),ended(other))),
            'lock':(('rule/charter',st.get('rule/charter'),('rule',r.randint(2,6))),),'noprop':tuple(('seat/'+y,st['seat/'+y],('seat','y',('order','rule'))) for y in W.names if 'seat/'+y in st),
            'noorder':tuple(('seat/'+y,st['seat/'+y],('seat','y',('propose','rule'))) for y in W.names if 'seat/'+y in st),
            'side':(('commons/side',st.get('commons/side'),('commons',)),),'seat':(('seat/'+x,cur,cur),),'bad':((r.choice(['rule/x','seat/q','commons/q','ended/q']),None,('odd',)),),'twice':(('seat/'+x,cur,None),('ended/'+x,st.get('ended/'+x),ended(c.live.get(x,other))))}[q]
        pr=W.put(u,'proposal',dict(commons='charter',change=ch),K=A)
        if pr is None: return
        for g in c.live.values(): W.put(g,'ruling',dict(target=pr,say='approve'),K=m.on(c))
        K=m.on(c); new=m.apply(c.state,ch)
        if new is None: new=dict(c.state)
        pins={k2[8:]:(m.chain(K,k2[8:],c)[0][-1] if k2[8:] in c.pins else G) for k2 in new if k2.startswith('commons/')}
        b=dict(commons='charter',prev=c.at,change=ch,root=root_of(new),proposal=pr,pins=pins); g=r.choice(list(c.live.values()))
        W.put(g,'block',b,K=K); return
    if k<.75:                                             # a block with one field wrong
        j=get('block')
        if j is None or r.random()<.5:
            X=r.choice(['charter','main']); pr=get('proposal',X); b=W.body(X,A,pr,m.E[pr].body['change'] if pr is not None else ()) if X!='charter' or pr is None or True else None
            if b is None: b=W.body('charter',A,None,())
        else: b=m.E[j].body
        b=dict(b); f=r.choice([x for x in b if x!='commons'])
        if f=='proposal': b[f]=r.choice([get('proposal'),None,get('ruling')])
        elif f=='root': b[f]='no'
        elif f=='change': q=get('proposal'); b[f]=m.E[q].body['change'] if q is not None else ()
        elif f=='pins':
            p=dict(b[f]); o=[m.valid[j][0] for j in m.valid]+[G,'none']; w=r.choice(['swap','drop','add'])
            if w=='swap' and p: p[r.choice(list(p))]=r.choice(o)
            elif w=='drop' and p: del p[r.choice(list(p))]
            else: p['nowhere']=G
            b[f]=p
        elif f=='height': b[f]+=r.choice([-1,1])
        elif f=='prev': b[f]=r.choice([c.at]+[x.at for x in m.path(c)]) if b['commons']=='charter' else r.choice([m.valid[j][0] for j in m.valid]+[G])
        W.put(u,'block',b,K=A if r.random()<.7 else m.reach[r.choice(ids)],fork=r.random()<.3)
        return
    if k<.9:                                              # a revocation by whoever, honoring whatever
        j=get('share')
        if j is not None: W.put(r.choice(list(m.grants)),'unshare',dict(of=j,honor={r.choice(gs):r.choice(ids) for _ in range(3)}),K=A)
        return
    t=get('proposal')
    if t is not None: W.put(u,'ruling',dict(target=t,say=r.choice(['approve','veto'])),K=A)
def world(seed,M=Model):
    r=random.Random(seed); W=sim.World(r,M); dirty=r.random()<.6; ev=[]; real=W.m.admit
    def keep(e): ev.append(e); return real(e)
    W.m.admit=keep
    for _ in range(r.randint(8,45)): W.step(dirty)
    if r.random()<.7:
        for _ in range(12): W.naughty()
    if r.random()<.7:
        for _ in range(8): lie(W)
    if r.random()<.5:                                     # things that aren't events
        for _ in range(4):
            if not ev: break
            e=r.choice(ev); x=r.choice(['gap','cross','start','cite'])
            f=type(e)(e.kind,e.under,e.seq,e.prev,e.seen,e.body)
            if x=='gap': f.seq+=r.choice([1,-1,3])
            elif x=='cross': f.prev=r.randrange(len(ev)); f.seq=ev[f.prev].seq+1
            elif x=='start': f.prev=None
            else: f.seen=tuple(set(f.seen)|{r.randrange(len(ev)) for _ in range(3)})
            W.m.admit(f)
    m=W.m; live=[i for i,e in enumerate(m.E) if e is not None]
    # what a block's root should be, where its block before is known, so another implementation can make real roots
    news=[]
    for e in ev:
        if e.kind!='block': news.append(None); continue
        b=e.body
        if b['commons']=='charter': before=m.root.state if b['prev']==G else (m.blocks[b['prev']].state if b['prev'] in m.blocks else None)
        else: before=m.manifest(b['prev']) if b['prev']==G or b['prev'] in m.body else None
        new=None if before is None else m.apply(before,b['change'])
        news.append(None if new is None else dict(ok=root_of(new)==b['root'],new=sorted(new.items(),key=repr)))
    qs=[dict(line=c.at) for c in m.leaves()[:5]]+[dict(heads=[i]) for i in r.sample(live,min(3,len(live)))]+[dict(heads=sorted(r.sample(live,min(2,len(live))))) for _ in range(3)]
    return m,dict(blocks={str(j):[m.valid[j][0]] for j in m.valid},genesis=m.gen,events=[dict(kind=e.kind,under=e.under,seq=e.seq,prev=e.prev,seen=e.seen,body={k:plain(v) for k,v in e.body.items()},root=r_,bid=block_id(e.body) if e.kind=='block' and e.body.get('commons')!='charter' else None) for e,r_ in zip(ev,news)],queries=qs)
def answers(m,w):
    out=[]
    for q in w['queries']:
        if 'line' in q: c=m.root if q['line']==G else m.blocks[q['line']]; R=m.on(c)
        else:
            R=0
            for i in q['heads']: R|=m.reach[i]
            c=m.line(R)
            if c is None: out.append(None); continue
        out.append(dict(charter=[x.at for x in m.path(c)],chains={x:m.chain(R,x,c)[0] for x in c.pins},halted={x:m.chain(R,x,c)[1] for x in c.pins},levels={str(i):m.level(i,R,c) for i in bits(R)},
            status={x:{b:m.status(R,x,b,c) for b in m.chain(R,x,c)[0][1:]} for x in c.pins},open=[i for i in bits(R) if m.E[i].kind=='proposal' and m.open(i,R,c)]))
    return dict(refused=[i for i,e in enumerate(m.E) if e is None],leaves=sorted([c.at for c in m.leaves()],key=str),queries=out)
if __name__=='__main__':
    ws=[world(int(sys.argv[2])*1000003+i) for i in range(int(sys.argv[1]))]
    with open(sys.argv[3],'w') as f: f.write('[\n'+',\n'.join(json.dumps(w,separators=(',',':')) for _,w in ws)+'\n]\n')
    if len(sys.argv)>4:
        with open(sys.argv[4],'w') as f: f.write('[\n'+',\n'.join(json.dumps(answers(m,w),separators=(',',':')) for m,w in ws)+'\n]\n')
    print(sum(len(w['events']) for _,w in ws),'events',sum(e is None for m,_ in ws for e in m.E),'refused')
