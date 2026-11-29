"""Round 13's nesting fuzzer: draft 13's nest13 (f4's cancel kit at random depth under random layers), with what it
didn't reach:
  pin     the report now leaves out the certified-rule charter block for real (nest13's report was by the seat that made
          it, so it always reached it: 0 re-judgments); the kit sits in the re-judgment's own state and in the verdict's
          own reach
  line    a charter block landed only by a waiver (the line differs bare) and, at random, after it a charter change
          reviewed by everything (unknown in force bare: the bare line goes unknown), placed before the main chain, before
          the pin's charter block, or just before the target
  fork    a checkpoint by a fifth seat on the charter block before the last, the line then going on past the fork
          (a checkpoint on the last block, made after the fork): the oracle and the kernel read every leaf
  late    a charter verdict made after its proposal landed, with a set-aside in its own reach made under a share
          revoked before the tip (a landed judged decision's here side)
  rev     the kit's share revoked at a random point (before or after the pin, the verdict, the landing)
The oracle (research/judging/oracle.py compare) runs at every leaf of the charter tree; check13.py adds single removals
against judgments with the maker apart, judged decisions, acts and pin re-judgments. Usage: nest14.py <worlds> <seed>"""
import os, sys, random, time
if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))
HERE=os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0,HERE)
import dump as VD                                         # first: every model records what it was offered
import model as VM, sim as VS
JS0=VS.JS0; ORACLE=JS0.ORACLE; G=VM.G; ob=VM.ob; oid=VM.J.oid; ALL=VM.ALL; bits=VM.bits; UNK=VM.UNK; UNKLINE=VM.UNKLINE
S=VS.S; s0,s1,s2,s3,s4=[S('s%d'%i) for i in range(5)]; cert=VS.cert
C1=('count','approve',ALL,1,())
RV=ob('charter','',None,kinds=('review',)); T=ob('main','',None,kinds=('test',))
SEATS={'s%d'%i:VS.EVERY+('narrow/review',) for i in range(5)}
MAIN=('any',cert(1,('met',)),('all',('by','s0','approve'),('met',)))
CERTMAIN=('all',cert(1,('met',)),('met',))
class Book(VS.Book):
    """Events in hide are on another branch of the charter tree: nothing after reaches them."""
    def __init__(s,*a): super().__init__(*a); s.hide=set()
    def all(s): return [i for i,e in enumerate(s.m.E) if e is not None and i not in s.hide]
def cland(b,u,q,seen=None):
    m=b.m; R=b.R(); ch=m.line(R); change=m.E[q].body['change']; new=VM.apply(ch.state,change)
    pins={Y:m.chain(R,Y,ch)[0][-1] for Y in ch.pins if 'commons/'+Y in new}
    return b.put(u,'block',dict(commons='charter',prev=ch.at,change=change,root=VM.root_of(new),proposal=q,pins=pins),seen)
def checkpoint(b,u,c,seen=None):
    m=b.m; R=b.R(); pins={Y:m.chain(R,Y,c)[0][-1] for Y in c.pins} if c is m.line(R) else dict(c.pins)
    return b.put(u,'block',dict(commons='charter',prev=c.at,change=(),root=VM.root_of(c.state),proposal=None,pins=pins),seen)
def share(b,u): return b.put(u,'share',dict(acts=VS.EVERY+('narrow/review',),may=False,max=None,at=None))
def revoke(b,kk,u): b.put(u,'unshare',dict(of=kk,honor={}),seen=[]); b.say(s1,b.propose(s1,[('zz%d'%len(b.m.E),None,1)]),'note')
def kit(b,r,q,d,base,X,kk,log,tag):
    """f4's kit on obligation d of q, whose change is base: x and y cancel."""
    v=(lambda: ('note',1)) if X=='charter' else (lambda: 1); name=base[0][0]
    q2=b.propose(s3,list(base)+[('b9'+tag,None,v())],X=X); r_=b.propose(s1,list(base)+[('c9'+tag,None,v())],X=X)
    k1=b.evidence(s1,d,'pass',q,[(None,name,name+'\0','full')])
    c=b.evidence(s3,d,'pass',q2,[(None,name,name+'\0','full')]); f=b.evidence(s0,d,'fail',r_,[(None,'c9'+tag,'c9'+tag+'\0','full')])
    ux=kk if r.random()<.3 else s0; uy=kk if r.random()<.7 else s2
    x=b.say(ux,k1,'set-aside') if r.random()<.92 else None
    y=b.say(uy,f,'set-aside') if r.random()<.92 else None
    if r.random()<.1: b.evidence(s2,d,'pass',q,[(None,name,name+'\0','full')])
    log.append((tag,'kit',x,y))
def line_layer(b,r,log,unknown,cv=False):
    """A charter block landed only by a waiver of its review; then, at random, a change reviewed by everything."""
    q=b.propose(s1,[('w%d'%len(b.m.E),None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV))
    if cv: b.verdict(s3,q)
    c=cland(b,s0,q)
    log.append(('line',c,w))
    if unknown:
        q2=b.propose(s1,[('u%d'%len(b.m.E),None,('note',1))],X='charter'); b.say(s1,q2,'approve'); b.evidence(s3,RV,'pass',q2,[])
        if cv: b.verdict(s3,q2)
        c2=cland(b,s0,q2)
        log.append(('unknown',c2))
def build(r,opts=None):
    o=dict(pinfix=r.random()<.9,line=r.choice((None,None,'first','pin','last')),unknown=r.random()<.45,fork=r.random()<.3,late=r.random()<.3,revat=r.choice(('kit','after')),both=r.random()<.5)
    if opts: o.update(opts)
    log=[]; layers=[]
    n=r.choice((0,1,1,2,2,3))
    for _ in range(n): layers.append(r.choice(('below','below','verdict')))
    top=r.choice(('direct','charter','charter','pin','pin')) if layers or r.random()<.5 else r.choice(('direct','charter'))
    if 'layers' in o: layers=list(o['layers'])
    if 'top' in o: top=o['top']
    if top=='pin' and not layers: layers=['below']
    cverdict=top=='charter' and r.random()<.5
    if 'cverdict' in o: cverdict=o['cverdict']
    crule=('all',cert(1,C1),('met',)) if cverdict else ('all',C1,('met',))
    b=Book(JS0.genesis(SEATS,{'charter':crule,'main':MAIN},[RV,T]),JS0.recorded(VM.Model))
    kk=share(b,s0); revoked=[False]
    def rev(force=False):
        if not revoked[0] and (force or r.random()<.8): revoke(b,kk,s0); revoked[0]=True
    if o['line']=='first': line_layer(b,r,log,o['unknown'],cverdict)
    prev=None
    def main_q(name,obliges=(),approve=True):
        q=b.propose(s2,[(name,None,1)],obliges=obliges)
        if approve: b.say(s0,q,'approve')
        return q
    for i,kind in enumerate(layers):
        name='a%d'%i; nxt='a%d'%(i+1)
        SO=ob('main',nxt,nxt+'\0',kinds=('review',),standing=True,q='so%d'%i)
        pin_here=(top=='pin' and i==len(layers)-1)
        q=main_q(name,(SO,),approve=(kind!='verdict' and not (pin_here and r.random()<.5))); b.evidence(s3,SO,'pass',q,[])
        if prev is None: kit(b,r,q,T,[(name,None,1)],'main',kk,log,'k%d'%i)
        else: b.evidence(s1,T,'pass',q,[])
        if kind=='verdict':
            v=b.verdict(s3,q); log.append(('verdict',q,v)); rev(); b.evidence(s1,T,'pass',q,[])
        if pin_here:
            before=b.all()
            if kind!='verdict':
                v=b.verdict(s3,q); log.append(('verdict',q,v))
            if o['revat']=='kit': rev()
            if r.random()<.5: b.evidence(s1,T,'pass',q,[])
            if o['line']=='pin': line_layer(b,r,log,o['unknown'])
            qx=b.propose(s1,[('rule/main',b.ch().state['rule/main'],('rule',CERTMAIN))],X='charter'); b.say(s1,qx,'approve')
            b.evidence(s3,RV,'pass',qx,[(None,'rule/main','rule/main\0','full')]); cx=cland(b,s1 if o['pinfix'] else s0,qx)
            l=b.land(s0,q,seen=before)
            if o['revat']=='after': rev()
            qn=b.propose(s1,[('n1',None,('note',1))],X='charter'); b.say(s1,qn,'approve'); b.evidence(s3,RV,'pass',qn,[(None,'n1','n1\0','full')]); cp=cland(b,s2,qn)
            log.append(('pin',l,cx,cp))
        else:
            l=b.land(s0,q); log.append(('below',l))
        prev=(q,SO,nxt)
    O=ob('main','',None,kinds=('review',),q='own')
    pname=prev[2] if prev else 'a0'
    if top=='charter':
        seat=s0
        if o.get('seat5',r.random()<.4):
            q0=b.propose(s0,[('seat/s5',None,('seat','ks5',VS.EVERY+('narrow/review',)))],X='charter'); b.say(s1,q0,'approve'); w0=b.say(s2,q0,'waive',ob=oid(RV))
            if cverdict: b.verdict(s3,q0)
            c0=cland(b,s0,q0); seat=('seat',c0,'s5'); log.append(('seat',c0,w0))
        chg=[('rule/main',b.ch().state['rule/main'],('rule',('met',)))]
        qc=b.propose(s2,chg,X='charter'); b.say(s1,qc,'approve')
        kit(b,r,qc,RV,chg,'charter',kk,log,'kc')
        if cverdict and (not o['late'] or o.get('both')):
            v=b.verdict(s3,qc); log.append(('cverdict',qc,v)); rev(); b.evidence(s1,RV,'pass',qc,[(None,'rule/main','rule/main\0','full')])
        elif r.random()<.5: rev()
        cb=cland(b,seat,qc); log.append(('charter',cb))
        if cverdict and o['late']:                                                       # judged decision landed in its own reach
            kl=share(b,s1); yl=b.say(kl,b.evidence(s0,RV,'fail',qc,[]),'set-aside')
            v=b.verdict(s3,qc); log.append(('lateverdict',qc,v,yl)); revoke(b,kl,s1)
    if o['line']=='last': line_layer(b,r,log,o['unknown'],cverdict)
    if o['fork']:                                                                     # a rival on the block before the last
        ch=b.ch(); path=b.m.path(ch)
        if len(path)>=2:
            base=path[-2]; before=[i for i in b.all() if not (b.m.reach[i]>>ch.at)&1 and i!=ch.at]
            f=checkpoint(b,s4,base,seen=before)
            if f is not None:
                b.hide.add(f); log.append(('fork',f,base.at))
                if o.get('after',r.random()<.7): c3=checkpoint(b,s0,b.ch()); log.append(('after fork',c3))
    p=b.propose(s1,[(pname,None,1)],obliges=(O,))
    if top!='charter' or r.random()<.2: b.say(s0,p,'approve')
    if not layers and top=='direct': kit(b,r,p,T,[(pname,None,1)],'main',kk,log,'kp')
    else: b.evidence(s1,T,'pass',p,[])
    rev()
    if r.random()<.8: b.say(s3,p,'waive',ob=oid(O))
    else: ko=b.evidence(s2,O,'pass',p,[]); b.say(s3,ko,'set-aside')
    if b.ch().state['rule/main'][1]==CERTMAIN: b.verdict(s2,p)
    return b,p,dict(layers=layers,top=top,cverdict=cverdict,log=log,opts=o)
def leaves(m):
    """Every leaf of the charter tree, with everything judged on its line."""
    return [(m.on(c),c) for c in m.leaves()]
def heads(m,seed):
    """Two sets of two random events' reaches, as dump.py's head queries: earlier views, judged there."""
    r=random.Random(seed); live=[i for i,e in enumerate(m.E) if e is not None]; out=[]
    for _ in range(2):
        R=0
        for i in r.sample(live,min(2,len(live))): R|=m.reach[i]
        c=m.line(R)
        if c is not None and c is not UNKLINE: out.append((R,c))
    return out
def run(N,seed,extra=None):
    stats={}; bad=[]; t=time.time(); shapes={}
    for w in range(N):
        r=random.Random(seed*15485863+w)
        try: b,p,info=build(r)
        except Exception as e: stats['build errors']=stats.get('build errors',0)+1; continue
        m=b.m
        if not m.fit: continue
        o=info['opts']; k=(len(info['layers']),info['top'],o['line'],o['unknown'] and bool(o['line']),o['fork'])
        shapes[k]=shapes.get(k,0)+1
        stats['pin re-judgments']=stats.get('pin re-judgments',0)
        for R,c in (heads(m,w) if os.environ.get('HEADS') else leaves(m)):
            stats['leaves']=stats.get('leaves',0)+1
            for X in c.pins:
                for h,bb in enumerate(m.chain(R,X,c)[0][1:],1):
                    js=m.pin_judgments(m.reports(bb,h,R,X,c),X,h,c); stats['pin re-judgments']+=len(js)
            stats['leaves whose bare line is unknown']=stats.get('leaves whose bare line is unknown',0)+(m.twin(c) is UNKLINE)
            bb=[]; ORACLE.compare(m,R,c,JS0.contexts,VM.Model,stats,bb,w)
            for x in bb: bad.append((w,k,x))
            if extra: bad+=[(w,k,x) for x in extra(m,R,c,stats)]
    for k,v in sorted(stats.items()): print('  %-60s %d'%(k,v))
    print('  shapes',len(shapes),'depths',{d:sum(v for k,v in shapes.items() if k[0]==d) for d in range(4)},'tops',{t_:sum(v for k,v in shapes.items() if k[1]==t_) for t_ in ('direct','charter','pin')},
          'line',{l:sum(v for k,v in shapes.items() if k[2]==l) for l in (None,'first','pin','last')},'unknown',sum(v for k,v in shapes.items() if k[3]),'fork',sum(v for k,v in shapes.items() if k[4]))
    print(len(bad),'mismatches in',N,'worlds, %.0fs'%(time.time()-t)); [print(x) for x in bad[:20]]
    return bad
if __name__=='__main__':
    ex=None
    if os.environ.get('EXT'):
        import check13; ex=check13.check
    run(int(sys.argv[1]) if len(sys.argv)>1 else 100,int(sys.argv[2]) if len(sys.argv)>2 else 1,ex)
