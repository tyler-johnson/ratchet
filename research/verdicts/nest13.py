"""Nesting fuzzer for draft 13's closure (P152): f4's cancel kit (two set-asides on one obligation that cancel: a pass on
the proposal set aside by x; a pass on another proposal carrying by one slice; a fail on a third that can't bear on the
proposal but silences that pass, set aside by y) placed at random depth under random layers, and the oracle run on every
world: each waiver or set-aside whose removal alone flips a differing result must be in its mark.

Layers, innermost first, over the proposal the kit decides:
  below   the proposal obliges a standing SO on the next one's name and is landed; the next is bound by SO (no pass)
          where the block is matched, so the kit decides the block, and the block the next decision
  verdict the proposal opens only by a verdict (no s0 approval): a judge signs it, the kit's share is revoked, and a
          fresh pass meets T, so the kit decides only the verdict's own reach
  charter (outermost only) the kit sits on a charter proposal's review; its block, landed by s0 or by a seat only a
          waiver set (not in force bare), adds an obligation that binds the target; or under a certified charter rule
          the kit is in a charter verdict's own reach
  pin     (outermost main layer only) the last block's report leaves out an honest change to a certified rule, and a
          later charter block pins it: its re-judgment there opens only by a verdict whose own reach holds the kit
The target p differs by its own waiver (or a set-aside), and reads the outermost main block, the charter block, or
holds the kit itself. Usage: nest13.py <worlds> <seed>"""
import os, sys, random, time
if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))
HERE=os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0,HERE)
import model as VM, sim as VS
JS0=VS.JS0; ORACLE=JS0.ORACLE; G=VM.G; ob=VM.ob; oid=VM.J.oid; ALL=VM.ALL
S=VS.S; s0,s1,s2,s3=[S('s%d'%i) for i in range(4)]; cert=VS.cert
C1=('count','approve',ALL,1,())
RV=ob('charter','',None,kinds=('review',)); T=ob('main','',None,kinds=('test',))
SEATS={'s%d'%i:VS.EVERY+('narrow/review',) for i in range(4)}
MAIN=('any',cert(1,('met',)),('all',('by','s0','approve'),('met',)))
CERTMAIN=('all',cert(1,('met',)),('met',))
def cland(b,u,q):
    m=b.m; R=b.R(); ch=m.line(R); change=m.E[q].body['change']; new=VM.apply(ch.state,change)
    pins={Y:m.chain(R,Y,ch)[0][-1] for Y in ch.pins if 'commons/'+Y in new}
    return b.put(u,'block',dict(commons='charter',prev=ch.at,change=change,root=VM.root_of(new),proposal=q,pins=pins))
def share(b,u): return b.put(u,'share',dict(acts=VS.EVERY+('narrow/review',),may=False,max=None,at=None))
def revoke(b,kk,u): b.put(u,'unshare',dict(of=kk,honor={}),seen=[]); b.say(s1,b.propose(s1,[('zz%d'%len(b.m.E),None,1)]),'note')
def kit(b,r,q,d,base,X,kk,log,tag):
    """f4's kit on obligation d of q, whose change is base: x and y cancel. Who makes which, and whether both are there,
    is random."""
    v=(lambda: ('note',1)) if X=='charter' else (lambda: 1); name=base[0][0]
    q2=b.propose(s3,list(base)+[('b9'+tag,None,v())],X=X); r_=b.propose(s1,list(base)+[('c9'+tag,None,v())],X=X)
    k1=b.evidence(s1,d,'pass',q,[(None,name,name+'\0','full')])
    c=b.evidence(s3,d,'pass',q2,[(None,name,name+'\0','full')]); f=b.evidence(s0,d,'fail',r_,[(None,'c9'+tag,'c9'+tag+'\0','full')])
    ux=kk if r.random()<.3 else s0; uy=kk if r.random()<.7 else s2
    x=b.say(ux,k1,'set-aside') if r.random()<.92 else None
    y=b.say(uy,f,'set-aside') if r.random()<.92 else None
    if r.random()<.1: b.evidence(s2,d,'pass',q,[(None,name,name+'\0','full')])            # a second pass: nothing cancels
    log.append((tag,'kit',x,y))
def build(r):
    log=[]; layers=[]
    n=r.choice((0,1,1,2,2,3))
    for _ in range(n): layers.append(r.choice(('below','below','verdict')))
    top=r.choice(('direct','direct','charter','charter','pin')) if layers or r.random()<.5 else r.choice(('direct','charter'))
    cverdict=top=='charter' and r.random()<.4
    crule=('all',cert(1,C1),('met',)) if cverdict else ('all',C1,('met',))
    b=VS.Book(JS0.genesis(SEATS,{'charter':crule,'main':MAIN},[RV,T]),JS0.recorded(VM.Model))
    kk=share(b,s0); revoked=[False]
    def rev():
        if not revoked[0] and r.random()<.8: revoke(b,kk,s0); revoked[0]=True
    prev=None                                                                       # (proposal, its SO) the next layer reads
    cnt=[0]
    def main_q(name,obliges=(),approve=True):
        q=b.propose(s2,[(name,None,1)],obliges=obliges)
        if approve: b.say(s0,q,'approve')
        return q
    chain=[]
    if layers:                                                                      # the main chain, innermost first
        for i,kind in enumerate(layers):
            name='a%d'%i; nxt='a%d'%(i+1)
            SO=ob('main',nxt,nxt+'\0',kinds=('review',),standing=True,q='so%d'%i)
            q=main_q(name,(SO,),approve=(kind!='verdict')); b.evidence(s3,SO,'pass',q,[])
            if prev is None: kit(b,r,q,T,[(name,None,1)],'main',kk,log,'k%d'%i)           # the kit at the bottom
            else: b.evidence(s1,T,'pass',q,[])
            if kind=='verdict':
                v=b.verdict(s3,q); log.append(('verdict',q,v)); rev(); b.evidence(s1,T,'pass',q,[])
            pin_here=(top=='pin' and i==len(layers)-1)
            if pin_here:
                before=b.all()
                if kind!='verdict':
                    v=b.verdict(s3,q); log.append(('verdict',q,v))
                rev(); b.evidence(s1,T,'pass',q,[])
                qx=b.propose(s1,[('rule/main',b.ch().state['rule/main'],('rule',CERTMAIN))],X='charter'); b.say(s1,qx,'approve')
                b.evidence(s3,RV,'pass',qx,[(None,'rule/main','rule/main\0','full')]); cx=cland(b,s0,qx)
                l=b.land(s0,q,seen=before)
                qn=b.propose(s1,[('n1',None,('note',1))],X='charter'); b.say(s1,qn,'approve'); b.evidence(s3,RV,'pass',qn,[(None,'n1','n1\0','full')]); cp=cland(b,s0,qn)
                log.append(('pin',l,cx,cp))
            else:
                l=b.land(s0,q); log.append(('below',l))
            prev=(q,SO,nxt); chain.append(l)
    O=ob('main','',None,kinds=('review',),q='own')
    pname=prev[2] if prev else 'a0'
    if top=='charter':                                                              # the kit on a charter proposal
        seat=s0
        if r.random()<.4:                                                           # its maker a seat only a waiver set
            q0=b.propose(s0,[('seat/s5',None,('seat','ks5',VS.EVERY+('narrow/review',)))],X='charter'); b.say(s1,q0,'approve'); w0=b.say(s2,q0,'waive',ob=oid(RV)); c0=cland(b,s0,q0); seat=('seat',c0,'s5'); log.append(('seat',c0,w0))
        chg=[('rule/main',b.ch().state['rule/main'],('rule',('met',)))]               # under met, p needs no approval
        qc=b.propose(s2,chg,X='charter'); b.say(s1,qc,'approve')
        kit(b,r,qc,RV,chg,'charter',kk,log,'kc')
        if cverdict:
            v=b.verdict(s3,qc); log.append(('cverdict',qc,v)); rev(); b.evidence(s1,RV,'pass',qc,[(None,'rule/main','rule/main\0','full')])
        elif r.random()<.5: rev()
        cb=cland(b,seat,qc); log.append(('charter',cb))
    # the target
    p=b.propose(s1,[(pname,None,1)],obliges=(O,))
    if top!='charter' or r.random()<.2: b.say(s0,p,'approve')
    if not layers and top=='direct': kit(b,r,p,T,[(pname,None,1)],'main',kk,log,'kp')
    else: b.evidence(s1,T,'pass',p,[])
    rev()
    if r.random()<.8: w=b.say(s3,p,'waive',ob=oid(O))
    else: ko=b.evidence(s2,O,'pass',p,[]); b.say(s3,ko,'set-aside')
    if b.ch().state['rule/main'][1]==CERTMAIN: b.verdict(s2,p)
    return b,p,dict(layers=layers,top=top,cverdict=cverdict,log=log)
def run(N,seed):
    stats={}; bad=[]; t=time.time(); shapes={}
    for w in range(N):
        r=random.Random(seed*15485863+w)
        try: b,p,info=build(r)
        except Exception as e: stats['build errors']=stats.get('build errors',0)+1; continue
        m=b.m
        if not m.fit: continue
        k=(tuple(info['layers']),info['top'],info['cverdict']); shapes[k]=shapes.get(k,0)+1
        J=m.judge(p,b.R(),None,None,None)
        stats['targets differing']=stats.get('targets differing',0)+(J['open']!=J['bare'])
        bb=[]; ORACLE.compare(m,b.R(),b.ch(),JS0.contexts,VM.Model,stats,bb,w)
        for x in bb: bad.append((w,info['layers'],info['top'],info['cverdict'],x))
    for k,v in sorted(stats.items()): print('  %-60s %d'%(k,v))
    print('  shapes',len(shapes),'depth counts',{d:sum(v for k,v in shapes.items() if len(k[0])==d) for d in range(4)},'tops',{t_:sum(v for k,v in shapes.items() if k[1]==t_) for t_ in ('direct','charter','pin')})
    print(len(bad),'mismatches in',N,'worlds, %.0fs'%(time.time()-t)); [print(x) for x in bad[:12]]
if __name__=='__main__': run(int(sys.argv[1]) if len(sys.argv)>1 else 100,int(sys.argv[2]) if len(sys.argv)>2 else 1)
