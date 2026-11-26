"""Checks what docs/judging.md promises: named scenarios, then random worlds with adversarial keys, against a second,
plain computation of states, counts and rules that shares nothing with the model but its levels and its manifests."""
import functools, importlib.util, itertools, os, random, sys
import model
from model import ALL, D, Ev, G, Model, bits, inr, ob, oid, root_of
HERE=os.path.dirname(os.path.abspath(__file__))
def _load(name,path):
    spec=importlib.util.spec_from_file_location(name,path); m=importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
_keep=sys.modules.get('model'); sys.modules['model']=model.B
BS=_load('blocks_sim',os.path.join(HERE,'..','blocks','sim.py'))
if _keep is not None: sys.modules['model']=_keep
EVERY=('order','propose','rule','waive','set-aside','oblige','vouch','evidence/test','evidence/review','narrow/test')
NOWAIVE=tuple(a for a in EVERY if a!='waive')
S=lambda n: ('seat',G,n)
def genesis(seats,rules,obliges=(),roots=None,more=()):
    g={'seat/'+n:('seat','k'+n,tuple(a)) for n,a in seats.items()}
    g['commons/main']=('commons',)
    g.update({'rule/'+X:('rule',r) for X,r in rules.items()})
    g.update({'root/'+n:('root',) for n in (seats if roots is None else roots)})
    g.update({'oblige/%d'%i:('oblige',d) for i,d in enumerate(obliges)}); g.update(dict(more))
    return g
# ---- a small hand-driven world, for scenarios
class Book:
    def __init__(s,g,M=Model): s.m=M(g,[]); s.last={}
    def all(s): return [i for i,e in enumerate(s.m.E) if e is not None]
    def put(s,u,kind,body,seen=None):
        m=s.m; t=s.last.get(u); seen=s.all() if seen is None else seen
        i=m.admit(Ev(kind,u,m.E[t].seq+1 if t is not None else 0,t,[j for j in seen if j!=t],body))
        if i is not None: s.last[u]=i
        return i
    def R(s): return sum(1<<i for i in s.all())
    def ch(s): return s.m.line(s.R())
    def head(s,X='main'):
        """The head of a commons, as a base: a valid block event, or genesis."""
        m=s.m; b=m.chain(s.R(),X,s.ch())[0][-1]
        return G if b==G else min(j for j in m.valid if m.valid[j][0]==b)
    def propose(s,u,change,X='main',seen=None,**kw):
        m=s.m; R=s.R() if seen is None else functools.reduce(lambda x,y: x|y,[m.reach[j] for j in seen],0)
        if X!='charter' and 'base' not in kw: kw['base']=root_of(m.manifest(m.chain(R,X,m.line(R))[0][-1]))
        return s.put(u,'proposal',dict(commons=X,change=tuple(change),**kw),seen)
    def say(s,u,p,say,**kw): return s.put(u,'ruling',dict(target=p,say=say,**kw))
    def evidence(s,u,d,result,p,slices=(),base=None,heads=(),kind=None,unpinned=False,seen=None):
        m=s.m; X=m.E[p].body['commons'] if p is not None else 'main'
        base=(s.ch().at if X=='charter' else s.head(X)) if base is None else base
        M=m.mani(base,X); V=(X,model.apply(M,m.E[p].body['change']) if p is not None else M,dict({X:M},**{Y:m.mani(j,Y) for Y,j in heads}))
        sl=tuple((of,lo,hi,v,m.rr(m.get(V,of),lo,hi,v)) for of,lo,hi,v in slices)
        return s.put(u,'evidence',dict(ob=oid(d),result=result,kind=kind or D(d)['kinds'][0],p=p,base=base,heads=tuple(heads),slices=sl,unpinned=unpinned,commons=X),seen)
    def land(s,u,p=None,change=None,X='main',seen=None):
        m=s.m; R=s.R() if seen is None else functools.reduce(lambda x,y: x|y,[m.reach[j] for j in seen],0); ch=m.line(R)
        change=m.E[p].body['change'] if change is None else tuple(change)
        if X=='charter':
            new=model.apply(ch.state,change)
            return s.put(u,'block',dict(commons='charter',prev=ch.at,change=change,root=root_of(new),proposal=p,pins={Y:m.chain(R,Y,ch)[0][-1] for Y in ch.pins}),seen)
        c=m.chain(R,X,ch)[0]; new=model.apply(m.manifest(c[-1]),change)
        return s.put(u,'block',dict(commons=X,height=len(c),prev=c[-1],change=change,root=root_of(new),outside=None,proposal=p),seen)
    def judge(s,p,**kw): return s.m.judge(p,s.R(),**kw)
    def state(s,p,d): return s.judge(p)['states'].get(oid(d),(None,None,set(),[]))
    def status(s,i):
        m=s.m; return m.status(s.R(),m.E[i].body['commons'],m.valid[i][0],s.ch()) if i in m.valid else None
T=ob('main','',None,('test',)); REV=ob('main','',None,('review',),apart=('author',))
def scenarios(M=Model):
    out=[]; Book=lambda g,K=globals()['Book']: K(g,M)
    def ok(name,v): out.append((name,bool(v)))
    s0,s1,s2=S('s0'),S('s1'),S('s2')
    seats={'s0':EVERY,'s1':EVERY,'s2':EVERY}
    # A53: pass at v1 read only a; fail at v2 read a and c; v3 changes c. The fail goes stale, and the pass must not return
    b=Book(genesis(seats,{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p1=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'pass',p1,[(None,'a','a\0','full')])
    p2=b.propose(s0,[('a',None,1),('c',None,1)]); b.evidence(s1,T,'fail',p2,[(None,'a','a\0','full'),(None,'c','c\0','full')])
    p3=b.propose(s0,[('a',None,1),('c',None,2)])
    ok('A53 pass, fail, unrelated edit: unmet',b.state(p3,T)[0]=='unmet' and b.state(p1,T)[0]=='met' and b.state(p2,T)[0]=='refuted')
    # A50: a listing of b..c sees an added entry b1
    b=Book(genesis(seats,{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p1=b.propose(s0,[('b',None,1)]); b.evidence(s1,T,'pass',p1,[(None,'b','c','names')])
    p2=b.propose(s0,[('b',None,1),('b1',None,1)]); p3=b.propose(s0,[('b',None,2)]); p4=b.propose(s0,[('b',None,1),('d',None,1)])
    ok('A50 added entry in a listed range: stale',b.state(p2,T)[0]=='unmet' and b.state(p3,T)[0]=='met' and b.state(p4,T)[0]=='met')
    # A54: a fail fixed by an addition goes stale
    p5=b.propose(s0,[('b',None,1),('b2',None,7)]); b.evidence(s1,T,'fail',p5,[(None,'b','c','full')])
    p6=b.propose(s0,[('b',None,1),('b2',None,7),('b3',None,1)])
    ok('A54 a fail fixed by an addition goes stale',b.state(p6,T)[0]=='unmet' and b.state(p5,T)[0]=='refuted')
    # without a grant to narrow, evidence counts only on its own version
    nar={'s0':EVERY,'s1':[a for a in EVERY if a!='narrow/test']}
    b=Book(genesis(nar,{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p1=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'pass',p1,[(None,'a','a\0','full')]); p2=b.propose(s0,[('a',None,1),('z',None,1)])
    ok('no narrowing: inputs are everything',b.state(p1,T)[0]=='met' and b.state(p2,T)[0]=='unmet')
    # unpinned never carries
    b=Book(genesis(seats,{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p1=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'pass',p1,[(None,'a','a\0','full')],unpinned=True); p2=b.propose(s0,[('a',None,1),('z',None,1)])
    ok('unpinned never carries',b.state(p1,T)[0]=='met' and b.state(p2,T)[0]=='unmet')
    # a floor: a review that read less than it must doesn't count, even on its own version
    F=ob('main','',None,('test',),floor=((None,'a','c','full'),))
    b=Book(genesis(seats,{'charter':('count','approve',ALL,1,()),'main':('met',)},[F]))
    p1=b.propose(s0,[('a',None,1)]); b.evidence(s1,F,'pass',p1,[(None,'a','b','full')]); x=b.state(p1,F)[0]
    b.evidence(s2,F,'pass',p1,[(None,'a','b','full'),(None,'b','d','full')])
    ok('floor: less than it is not counted',x=='unmet' and b.state(p1,F)[0]=='met')
    # A57, A58, A59, A60: disputed, set aside with a mark, a set-aside that changes nothing, and the mark ending
    b=Book(genesis(seats,{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p1=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'pass',p1,[(None,'a','a\0','full')]); f=b.evidence(s2,T,'fail',p1,[(None,'a','a\0','full')])
    d1=b.state(p1,T)[0]; x=b.say(s0,f,'set-aside',reason=1); st=b.state(p1,T); j=b.judge(p1)
    ok('A57 pass and fail on one version: disputed',d1=='disputed')
    ok('A58 a set-aside is marked',st[0]=='met' and st[1]=='disputed' and x in st[2] and j['open'] and not j['bare'] and x in j['mark'])
    p2=b.propose(s0,[('q',None,1)]); b.evidence(s1,T,'pass',p2,[(None,'q','q\0','full')])
    ok('A59 a set-aside that changes nothing: no mark',b.state(p2,T)[0]=='met' and not b.state(p2,T)[2])
    b2=Book(genesis(seats,{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p1=b2.propose(s0,[('a',None,1)]); f=b2.evidence(s2,T,'fail',p1,[(None,'a','b','full')]); b2.say(s0,f,'set-aside'); b2.evidence(s1,T,'pass',p1,[(None,'a','b','full')])
    m1=b2.state(p1,T); p2=b2.propose(s0,[('a',None,2)]); b2.evidence(s1,T,'pass',p2,[(None,'a','b','full')])
    ok('A60 later evidence ends the mark',m1[2] and b2.state(p2,T)[0]=='met' and not b2.state(p2,T)[2])
    # A61: a pass set aside to block, marked the same way
    b=Book(genesis(seats,{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p1=b.propose(s0,[('a',None,1)]); q=b.evidence(s1,T,'pass',p1,[(None,'a','b','full')]); x=b.say(s2,q,'set-aside'); st=b.state(p1,T)
    ok('A61 a pass set aside to block: marked',st[0]=='unmet' and st[1]=='met' and x in st[2])
    # waive: marked, at full only
    b=Book(genesis(seats,{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p1=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'fail',p1,[(None,'a','b','full')]); w=b.say(s2,p1,'waive',ob=oid(T)); st=b.state(p1,T)
    ok('waive: waived, marked refuted',st[0]=='waived' and st[1]=='refuted' and w in st[2] and b.judge(p1)['open'])
    # A11: one seat, many keys: one voice
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':('count','approve',ALL,1,()),'main':('count','approve',ALL,2,())}))
    sh=[b.put(s1,'share',dict(acts=('rule',),may=False,max=None,at=None)) for _ in range(4)]
    p=b.propose(s0,[('a',None,1)])
    for k in sh: b.say(k,p,'approve')
    x=b.judge(p)['open']; b.say(s2,p,'approve')
    ok('A11 one seat with many keys is one voice',not x and b.judge(p)['open'])
    # vetoes are scoped by the rule, and a subject's veto can be set apart
    r=('all',('count','approve',ALL,1,()),('none','veto',('s1','s2'),('subjects',)))
    b=Book(genesis(seats,{'charter':r,'main':r}))
    p=b.propose(s0,[('a',None,1)]); b.say(s0,p,'approve'); b.say(s2,p,'veto'); x=b.judge(p)['open']; b.say(s1,p,'veto')
    ok('a veto counts only where the rule says',x and not b.judge(p)['open'])
    q=b.propose(s0,[('seat/s1',('seat','ks1',tuple(EVERY)),None)],X='charter'); b.say(s0,q,'approve'); b.say(s1,q,'veto')
    ok('a subject set apart',b.judge(q)['open'])
    # A51 and A55: a landing with more than the proposal; a check added by one proposal binds another's landing
    St=ob('main','c','d',('test',),standing=True)
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':('count','approve',ALL,1,()),'main':('count','approve',ALL,1,())}))
    p=b.propose(s0,[('a',None,1)]); b.say(s1,p,'approve'); bl=b.land(s0,p,change=[('a',None,1),('b',None,1)])
    ok('A51 more than the proposal: unmatched',bl is not None and b.status(bl)=='unmatched')
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':('count','approve',ALL,1,()),'main':('all',('met',),('count','approve',ALL,1,()))}))
    p1=b.propose(s0,[('a',None,1)],obliges=(St,)); p2=b.propose(s1,[('c',None,5)]); b.say(s1,p1,'approve'); b.say(s0,p2,'approve')
    b.evidence(s1,St,'pass',p1,[(None,'c','d','full')]); x=b.judge(p2)['open']; l1=b.land(s0,p1); l2=b.land(s0,p2)
    ok('A55 a standing check binds the other landing',x and b.status(l1)=='matched' and b.status(l2)=='unmatched')
    # A141: at a landing, standing obligations come only from proposals named by matched blocks below it. A second report
    # of b1 whose reach holds b2 above, its first report revoked, is judged as of the block before: b2's gate doesn't bind
    St2=ob('main','c','z',('test',),standing=True); R1=('all',('met',),('count','approve',ALL,1,()))
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':('count','approve',ALL,1,()),'main':R1})); k=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p1=b.propose(s1,[('c',None,1)]); b.say(s1,p1,'approve'); r1=b.land(k,p1)
    p3=b.propose(s1,[('x',None,1)],obliges=(St2,)); b.say(s1,p3,'approve'); b.evidence(s2,St2,'pass',p3,[(None,'',None,'full')]); b2=b.land(s0,p3)
    j=b.put(s1,'block',dict(b.m.E[r1].body)); b.put(s0,'unshare',dict(of=k,honor={}))
    ok('A141 standing obligations at a landing come only from blocks below it',j in b.m.valid and b.m.valid[j][1] and b.status(j)=='matched' and b.status(b2)=='matched')
    # A46: the base moved, nothing the evidence read changed: matched
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':('count','approve',ALL,1,()),'main':('all',('met',),('count','approve',ALL,1,()))},[T]))
    p1=b.propose(s0,[('a',None,1)]); p2=b.propose(s1,[('x',None,1)]); b.say(s1,p1,'approve'); b.say(s0,p2,'approve')
    b.evidence(s1,T,'pass',p1,[(None,'a','b','full')]); b.evidence(s0,T,'pass',p2,[(None,'x','y','full')]); l1=b.land(s0,p1); l2=b.land(s0,p2)
    ok('A46 base moved, nothing read changed: matched',b.status(l1)=='matched' and b.status(l2)=='matched')
    # obligations only accumulate: removing the charter's entry doesn't free a proposal made before
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':('count','approve',ALL,1,()),'main':('met',)},[T]))
    p=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'fail',p,[(None,'a','b','full')])
    c=b.propose(s0,[('oblige/0',('oblige',T),None)],X='charter'); b.say(s1,c,'approve'); cb=b.land(s0,c,X='charter'); q=b.propose(s0,[('a',None,1)])
    ok('nothing removes an obligation',cb in b.m.blocks and b.state(p,T)[0]=='refuted' and not b.judge(p)['open'] and b.judge(q)['open'])
    # backdating a proposal to an old electorate gains nothing
    r=('share','approve',ALL,2,3,())
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':r,'main':r},roots=['s0','s1','s2']))
    early=b.put(s1,'share',dict(acts=EVERY,may=False,max=None,at=None)); adm=[]
    for n in ('s3','s4','s5'):
        c=b.propose(s0,[('seat/'+n,None,('seat','k'+n,EVERY)),('root/'+n,None,('root',))],X='charter')
        for u in list(b.ch().live.values()): b.say(u,c,'approve')
        adm.append(b.land(s0,c,X='charter'))
    late=b.put(early,'proposal',dict(commons='main',change=(('a',None,1),),base=root_of({})),seen=[])
    for u in (s0,s1): b.say(u,late,'approve')
    ok('backdating picks no electorate',all(x in b.m.blocks for x in adm) and not b.judge(late)['open'])
    C1=('count','approve',ALL,1,()); ruled=lambda **k: genesis(seats,dict({'charter':C1,'main':('met',)},**k),[T])
    # floors are covered together, and a gap isn't covered
    F=ob('main','',None,('test',),floor=((None,'a','d','full'),))
    b=Book(genesis(seats,{'charter':C1,'main':('met',)},[F])); p=b.propose(s0,[('a',None,1)])
    b.evidence(s1,F,'pass',p,[(None,'a','b','full'),(None,'c','d','full')]); x=b.state(p,F)[0]; b.evidence(s2,F,'pass',p,[(None,'a','b','full'),(None,'b','c','full'),(None,'c','e','full')])
    ok('a floor with a gap is not covered',x=='unmet' and b.state(p,F)[0]=='met')
    # only the obligation's kinds, seats and commons count, and only under a grant for the kind
    Sc=ob('main','',None,('test',),scope=('s1','s2'))
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'s2':[a for a in EVERY if a!='evidence/test']},{'charter':C1,'main':('met',)},[Sc,T],more={'commons/side':('commons',)}))
    p=b.propose(s0,[('a',None,1)]); b.evidence(s0,Sc,'pass',p,[(None,'a','b','full')]); b.evidence(s1,Sc,'pass',p,[(None,'a','b','full')],kind='review')
    b.evidence(s2,T,'pass',p,[(None,'a','b','full')])
    side=b.put(s1,'evidence',dict(ob=oid(T),result='pass',kind='test',p=None,base=G,heads=(),slices=((None,'q','r','full',b.m.rr({},'q','r','full')),),unpinned=False,commons='side'))
    q=b.propose(s0,[('q',None,1)])
    ok('only its kinds, seats, grants and commons count',b.state(p,Sc)[0]=='unmet' and b.state(p,T)[0]=='unmet' and side is not None and b.state(q,T)[0]=='unmet')
    # malformed evidence and rulings aren't events
    bad_root=b.put(s1,'evidence',dict(ob=oid(T),result='pass',kind='test',p=p,base=G,heads=(),slices=((None,'a','b','full','nope'),),unpinned=False,commons='main'))
    e=b.evidence(s1,T,'fail',p,[(None,'a','b','full')]); x=b.say(s0,e,'set-aside'); y=b.say(s0,x,'set-aside')
    ok('wrong slice roots, and set-asides of set-asides, are not events',bad_root is None and x is not None and y is None)
    # a revoked session's set-aside, cited: of a pass it still closes, of a fail it no longer opens
    def revoked(target_result,say='set-aside',rule=('met',),cite=s2):
        b=Book(genesis(seats,{'charter':C1,'main':rule},[T])); k=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None))
        p=b.propose(s1,[('a',None,1)]); e=b.evidence(s1,T,target_result,p,[(None,'a','b','full')]) if target_result else None
        x=b.say(k,e if say=='set-aside' else p,say); b.say(cite,b.propose(cite,[('z',None,1)]),'approve'); b.put(s0,'unshare',dict(of=k,honor={}),seen=[])
        return b,p,x
    b,p,x=revoked('pass'); y=b.m.level(x,b.R())
    ok('a revoked set-aside of a pass still closes',y==1 and b.state(p,T)[0]=='unmet')
    b,p,x=revoked('fail')
    ok('a revoked set-aside of a fail no longer opens',b.m.level(x,b.R())==1 and b.state(p,T)[0]=='refuted')
    b,p,x=revoked(None,'veto',('all',C1,('none','veto',ALL,()))); b.say(s1,p,'approve')
    ok('a revoked veto that was cited still stands',b.m.level(x,b.R())==1 and not b.judge(p)['open'])
    weak={'s0':EVERY,'s1':EVERY,'s2':('propose',)}
    b=Book(genesis(weak,{'charter':C1,'main':('all',C1,('none','veto',ALL,()))})); k=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p=b.propose(s1,[('a',None,1)]); b.say(k,p,'veto'); b.propose(s2,[('z',None,1)]); b.put(s0,'unshare',dict(of=k,honor={}),seen=[]); b.say(s1,p,'approve')
    ok('citing lends no power',b.judge(p)['open'])
    # a share of nobody opens nothing
    b=Book(genesis(seats,{'charter':C1,'main':('share','approve',('s9',None),1,2,())})); p=b.propose(s0,[('a',None,1)]); b.say(s0,p,'approve')
    ok('a share of nobody opens nothing',not b.judge(p)['open'])
    # those who left stay in the electorate, and neither they nor newcomers vote
    four={'s%d'%i:EVERY for i in range(4)}
    b=Book(genesis(four,{'charter':C1,'main':('share','approve',ALL,2,3,())}))
    p=b.propose(s0,[('a',None,1)]); b.say(s0,p,'approve'); b.say(s1,p,'approve'); b.say(S('s2'),p,'approve')
    for n in ('s2','s3'):
        c=b.propose(s0,[('seat/'+n,('seat','k'+n,EVERY),None),('root/'+n,('root',),None)],X='charter'); b.say(s0,c,'approve'); b.land(s0,c,X='charter')
    ok('those who left stay in the electorate and their votes go',len(b.ch().live)==2 and not b.judge(p)['open'])
    b=Book(genesis(seats,{'charter':C1,'main':('count','approve',ALL,2,())}))
    p=b.propose(s0,[('a',None,1)]); b.say(s0,p,'approve')
    c=b.propose(s0,[('seat/s5',None,('seat','ks5',EVERY)),('root/s5',None,('root',))],X='charter'); b.say(s0,c,'approve'); cb=b.land(s0,c,X='charter')
    b.say(('seat',cb,'s5'),p,'approve')
    ok('a newcomer does not vote on what was proposed before',cb in b.m.blocks and not b.judge(p)['open'])
    # sponsors are the seats whose counted rulings made a seat; a vouch never sets anyone apart
    b=Book(genesis(seats,{'charter':('by','s0','approve'),'main':('count','approve',ALL,1,())},roots=['s1']))
    c=b.propose(s0,[('seat/s5',None,('seat','ks5',EVERY))],X='charter'); b.say(s0,c,'approve'); b.say(s1,c,'veto'); cb=b.land(s0,c,X='charter')
    p=b.propose(s0,[('a',None,1)]); b.say(('seat',cb,'s5'),p,'approve')
    ok('a veto sponsors nobody',cb in b.m.blocks and not b.judge(p)['open'])
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('count','approve',ALL,1,('author','sponsors'))},roots=['s0']))
    b.put(s0,'vouch',dict(seat=s1)); p=b.propose(s1,[('a',None,1)]); b.say(s0,p,'approve')
    ok('a vouch never sets anyone apart',b.judge(p)['open'])
    # adoption: a charter whose rule could open nothing is refused; entrenching one region is not
    def adopt(change,g=None):
        b=Book(g or genesis(seats,{'charter':C1,'main':C1})); c=b.propose(s0,change,X='charter'); b.say(s0,c,'approve'); return b.land(s0,c,X='charter') in b.m.blocks
    R0=('rule',C1)
    ok('a rule nobody can meet is refused',not adopt([('rule/charter',R0,('rule',('changes','',None,('count','approve',ALL,5,()))))]))
    ok('a share of nobody is refused',not adopt([('rule/charter',R0,('rule',('share','approve',('s9',None),1,2,())))]))
    ok('one region entrenched is adopted',adopt([('rule/charter',R0,('rule',('all',C1,('changes','rule/','rule0',('count','approve',ALL,5,())))))]))
    O=ob('charter','',None,('review',)); one={'s0':EVERY,'s1':NOWAIVE,'s2':NOWAIVE}; two={'s0':EVERY,'s1':EVERY,'s2':NOWAIVE}
    b=Book(genesis(two,{'charter':('all',('met',),C1),'main':C1},[O])); c=b.propose(s0,[('seat/s1',b.ch().state['seat/s1'],('seat','ks1',NOWAIVE))],X='charter'); b.say(s0,c,'approve'); b.say(s0,c,'waive',ob=oid(O))
    ok('a charter obligation needs two voices that may waive it',not Book(genesis(one,{'charter':C1,'main':C1},[O])).m.fit and b.m.fit and b.land(s0,c,X='charter') is None)
    # lifting frees what is proposed after, never what was before
    St=ob('main','',None,('test',),standing=True,q='lift')
    b=Book(genesis(seats,{'charter':C1,'main':('met',)})); b.put(s0,'obligation',{'target':None,'def':St}); p1=b.propose(s0,[('a',None,1)])
    c=b.propose(s0,[('lifted/'+oid(St),None,('lifted',))],X='charter'); b.say(s0,c,'approve'); b.land(s0,c,X='charter'); p2=b.propose(s0,[('a',None,1)])
    ok('lifting frees only what comes after',not b.judge(p1)['open'] and b.judge(p2)['open'])
    # nothing a key adds binds the charter, so a key granted oblige can't freeze it
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'s2':('propose','rule','oblige')},{'charter':('all',('met',),C1),'main':C1}))
    X=ob('charter','',None,('nobody',),standing=True); y=b.put(s2,'obligation',{'target':None,'def':X})
    c=b.propose(s0,[('note',None,('note',))],X='charter'); b.say(s0,c,'approve'); z=b.put(s2,'obligation',{'target':c,'def':ob('charter','',None,('nobody',))})
    ok('no key can oblige the charter',y is None and z is None and b.judge(c)['open'])
    # ---- draft 1's attacks, each now holding
    r=('all',('count','approve',ALL,1,()),('none','veto',ALL,('subjects',)))
    b=Book(genesis(seats,{'charter':C1,'main':r})); d=b.propose(s0,[('a',None,1),('seat/s2',None,'junk')]); b.say(s1,d,'approve'); b.say(s2,d,'veto')
    ok('D1.1 a name on main makes nobody a subject',not b.judge(d)['open'])
    A,Cc=S('A'),S('C'); rc=('all',C1,('changes','root/','root0',('count','approve',ALL,2,())))
    b=Book(genesis({'A':EVERY,'C':EVERY},{'charter':rc,'main':('count','approve',ALL,3,())})); syb=[]
    def ch_(change):
        a=b.ch().live['A']; q=b.propose(a,change,X='charter'); b.say(a,q,'approve'); return b.land(a,q,X='charter')
    for i in range(3):
        n='syb%d'%i; syb.append(('seat',ch_([('seat/'+n,None,('seat','k'+n,EVERY))]),n)); ch_([('seat/A',b.ch().state['seat/A'],('seat','kA%d'%i,EVERY))])
    E,roots=b.m.graph(b.R(),b.ch()); p=b.propose(b.ch().live['A'],[('a',None,1)])
    for x in [b.ch().live['A']]+syb[:2]: b.say(x,p,'approve')
    ok('D1.2 rotating between admissions makes no voices',b.m.count(E,roots,{b.m.vo(b.ch().live['A'])}|set(syb))==1 and not b.judge(p)['open'])
    T2=ob('main','',None,('test',),t=2,apart=('author',)); co=('count','approve',ALL,1,('author',))
    b=Book(genesis(seats,{'charter':co,'main':('all',('met',),co)},[T2])); p=b.propose(s0,[('a',None,1)]); b.say(s2,p,'approve'); b.evidence(s1,T2,'pass',p,[(None,'a','a\0','full')])
    q=b.propose(s1,[('seat/s1',b.ch().state['seat/s1'],('seat','ks1-new',EVERY))],X='charter'); b.say(s2,q,'approve'); b.land(s1,q,X='charter'); b.evidence(b.ch().live['s1'],T2,'pass',p,[(None,'a','a\0','full')])
    ok('D1.12 a rotated reviewer counts once',b.state(p,T2)[0]=='unmet')
    b=Book(genesis(seats,{'charter':C1,'main':('count','approve',ALL,2,())})); p=b.propose(s0,[('a',None,1)]); b.say(s1,p,'approve')
    q=b.propose(s0,[('seat/s1',b.ch().state['seat/s1'],('seat','ks1-new',EVERY))],X='charter'); b.say(s0,q,'approve'); b.land(s0,q,X='charter'); x=b.judge(p)['open']; b.say(s0,p,'approve')
    ok('a rotation keeps its votes in flight',not x and b.judge(p)['open'])
    St=ob('main','',None,('nobody',),standing=True,q='security review'); L='lifted/'+oid(St)
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('met',)})); b.put(s0,'obligation',{'target':None,'def':St})
    c=b.propose(s0,[(L,None,('lifted',))],X='charter'); b.say(s0,c,'approve'); b.land(s0,c,X='charter'); idle=b.put(s1,'share',dict(acts=EVERY,may=False,max=None,at=None)); window=b.all()
    c=b.propose(s0,[(L,('lifted',),None)],X='charter'); b.say(s0,c,'approve'); b.land(s0,c,X='charter')
    late=b.put(idle,'proposal',dict(commons='main',change=(('a',None,1),),base=root_of({})),seen=window)
    ok('D1.3 backdating into a lifted window escapes nothing',late is not None and not b.judge(late)['open'])
    acts=tuple(a for a in EVERY if a not in('narrow/test',)); Cm=('all',('met',),C1)
    def adopts(d):
        b=Book(genesis({'s0':acts,'s1':acts,'s2':acts},{'charter':Cm,'main':Cm})); c=b.propose(s0,[('oblige/x',None,('oblige',d))],X='charter'); b.say(s0,c,'approve'); return b.land(s0,c,X='charter') in b.m.blocks
    ok('D1.4 a floor on what isn\'t read, or reads of what doesn\'t exist, are refused',not adopts(ob('charter','',None,('test',),floor=(('main','','b','full'),))) and not adopts(ob('charter','',None,('test',),reads=('nosuch',))) and adopts(ob('charter','',None,('test',),reads=('main',),floor=(('main','','b','full'),))))
    a5=lambda rev: tuple(a for a in EVERY if a not in('waive','narrow/test','oblige') and (rev or a!='evidence/review'))
    b=Book(genesis({'s0':a5(False),'s1':a5(True),'s2':a5(False)},{'charter':Cm,'main':Cm})); St=ob('charter','',None,('review',),standing=True,q='charter review')
    p=b.propose(s0,[('note',None,1)],X='charter',obliges=(St,)); b.say(s0,p,'approve'); b.evidence(s1,St,'pass',p,()); b.land(s0,p,X='charter')
    q=b.propose(s0,[('seat/s1',b.ch().state['seat/s1'],None),('root/s1',('root',),None)],X='charter'); b.say(s0,q,'approve'); y=b.land(s0,q,X='charter')
    n=b.propose(s2,[('note',1,2)],X='charter')
    for u in b.ch().live.values(): b.say(u,n,'approve')
    ok('D1.5 a proposal\'s standing obligation can\'t freeze the charter',y in b.m.blocks and b.judge(n)['open'])
    b=Book(genesis(seats,{'charter':C1,'main':('met',)},[T])); p1=b.propose(s0,[('a',None,1)]); e=b.evidence(s1,T,'pass',p1,[(None,'a','a\0','full')]); x=b.state(p1,T)[0]
    c=b.propose(s0,[('seat/s1',b.ch().state['seat/s1'],None),('root/s1',('root',),None),('ended/s1',None,('ended',s1,((s1,e),)))],X='charter'); b.say(s0,c,'approve'); b.land(s0,c,X='charter')
    p2=b.propose(s0,[('a',None,1),('z',None,1)])
    ok('D1.6 a removed seat\'s pass meets nothing',x=='met' and b.state(p1,T)[0]=='unmet' and b.state(p2,T)[0]=='unmet')
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('met',)})); St=ob('main','b','c',('test',),standing=True,q='policy')
    pol=b.propose(s0,[('a',None,1)],obliges=(St,)); tw=b.propose(s1,[('a',None,1)]); b.land(s1,tw); later=b.propose(s1,[('b',None,1)])
    ok('D1.7 only the proposals a block names add standing obligations',b.m.done(pol,'main',b.R(),b.ch()) and oid(St) not in b.judge(later)['states'])
    f=S('f'); b=Book(genesis({'f':EVERY},{'charter':('by','f','approve'),'main':('share','approve',ALL,2,3,())})); mem=[]
    for i in range(5):
        n='m%d'%i; q=b.propose(f,[('seat/'+n,None,('seat','k'+n,EVERY))],X='charter'); b.say(f,q,'approve'); mem.append(('seat',b.land(f,q,X='charter'),n))
    p=b.propose(mem[4],[('a',None,1)]); b.say(mem[3],p,'approve')
    ok('D1.8 with one root, one member is the whole electorate, as stated',b.judge(p)['open'])
    def removed(two):
        b=Book(genesis({'a':EVERY,'b':EVERY,'c':EVERY},{'charter':C1,'main':('count','approve',ALL,2,())},roots=['a','b'])); sy=[]
        for n in ('x','y'):
            q=b.propose(S('b'),[('seat/'+n,None,('seat','k'+n,EVERY))],X='charter'); b.say(S('b'),q,'approve'); sy.append(('seat',b.land(S('b'),q,X='charter'),n))
        for y_ in sy: b.put(S('a'),'vouch',dict(seat=y_))
        for chg in ([[('root/a',('root',),None)],[('seat/a',b.ch().state['seat/a'],None)]] if two else [[('root/a',('root',),None),('seat/a',b.ch().state['seat/a'],None)]]):
            q=b.propose(S('b'),chg,X='charter'); b.say(S('b'),q,'approve'); b.land(S('b'),q,X='charter')
        E,roots=b.m.graph(b.R(),b.ch()); return S('a') not in roots and b.m.count(E,roots,set(sy))==1
    ok('D1.9 a removed root is no root',removed(False) and removed(True))
    b=Book(genesis(seats,{'charter':C1,'main':('met',)},[T])); p1=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'fail',p1,[(None,'a','a\0','full')])
    p2=b.propose(s0,[('a',None,1),('z',None,1)]); x=b.state(p2,T)[0]; b.evidence(s2,T,'pass',p2,[(None,'a','a\0','full')])
    ok('D1.10 a fresh pass disputes a carried fail and silences nothing',x=='refuted' and b.state(p2,T)[0]=='disputed')
    r0,r1=S('r0'),S('r1'); b=Book(genesis({'r0':EVERY,'r1':tuple(a for a in EVERY if a!='rule')},{'charter':C1,'main':('share','approve',ALL,2,3,())},roots=['r0','r1'])); mem=[]
    for n in ('m0','m1'):
        q=b.propose(r0,[('seat/'+n,None,('seat','k'+n,EVERY))],X='charter'); b.say(r0,q,'approve'); mem.append(('seat',b.land(r0,q,X='charter'),n))
    p=b.propose(mem[0],[('a',None,1)]); b.say(mem[0],p,'approve'); x=b.judge(p)['open']; b.put(r1,'vouch',dict(seat=mem[1]))
    ok('D1.11 a vouch can raise an electorate, as stated',x and not b.judge(p)['open'])
    b=Book(genesis(seats,{'charter':C1,'main':('met',)},[T])); p=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'pass',p,())
    ok('narrowed evidence that names no slices is judged by everything',b.state(p,T)[0]=='met' and b.state(b.propose(s0,[('q',None,1)]),T)[0]=='unmet')
    b=Book(genesis(seats,{'charter':C1,'main':('met',)},[T])); p=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'pass',p,[(None,'a','b','full')]); l=b.land(s0,p)
    ok('a carried-out proposal keeps its states on its base',b.status(l)=='matched' and b.state(p,T)[0]=='met' and not b.judge(p)['open'])
    b=Book(genesis(seats,{'charter':C1,'main':('met',)})); p=b.propose(s0,[('a',None,1)]); b.put(s1,'obligation',{'target':p,'def':ob('main','x','y',('nobody',))}); b.put(s1,'obligation',{'target':p,'def':ob('main','a','b',('nobody',),q='2')})
    ok('an obligation event binds only within its region',len(b.judge(p)['states'])==1)
    A,X_=S('A'),S('x'); rc=('all',C1,('changes','root/','root0',('count','approve',ALL,2,())))
    b=Book(genesis({'A':EVERY,'C':EVERY,'x':EVERY},{'charter':rc,'main':C1},roots=['A','C','x']))
    q=b.propose(A,[('seat/x',b.ch().state['seat/x'],None)],X='charter'); b.say(A,q,'approve'); y=b.land(A,q,X='charter')
    q=b.propose(A,[('seat/x',b.ch().state['seat/x'],None),('root/x',('root',),None)],X='charter'); b.say(A,q,'approve'); z=b.land(A,q,X='charter')
    ok('a root/ entry outlives no seat',y is None and z is None)
    # adoption reads sponsorship at admission and roots, never vouches, so no later revocation can lock the charter
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'s3':EVERY},{'charter':('by','s3','approve'),'main':C1},roots=['s0','s1']))
    q=b.propose(S('s3'),[('seat/s2',None,('seat','ks2',EVERY))],X='charter'); b.say(S('s3'),q,'approve'); c2=b.land(S('s3'),q,X='charter')
    b.put(s1,'vouch',dict(seat=('seat',c2,'s2'))); q=b.propose(S('s3'),[('rule/charter',b.ch().state['rule/charter'],('rule',('count','approve',('s2','s3'),1,())))],X='charter'); b.say(S('s3'),q,'approve')
    ok('adoption counts no vouch',c2 in b.m.blocks and b.land(S('s3'),q,X='charter') is None)
    # a seat that has ended neither votes nor meets anything, even while others' paths still reach it
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('count','approve',ALL,2,())},[T],roots=['s0','s1']))
    q=b.propose(s0,[('seat/s2',None,('seat','ks2',EVERY))],X='charter'); b.say(s0,q,'approve'); c2=b.land(s0,q,X='charter'); s2n=('seat',c2,'s2')
    p=b.propose(s0,[('a',None,1)]); b.say(s1,p,'approve'); b.say(s2n,p,'approve'); b.evidence(s2n,T,'pass',p,[(None,'a','b','full')]); x=b.judge(p)['open']
    q=b.propose(s0,[('seat/s2',b.ch().state['seat/s2'],None)],X='charter'); b.say(s0,q,'approve'); b.land(s0,q,X='charter')
    ok('an ended seat neither votes nor meets',x and b.state(p,T)[0]=='unmet' and not b.judge(p)['open'])
    # closing waivers don't apply, closing obligations bind
    def session(act,make):
        b=Book(genesis(seats,{'charter':C1,'main':('met',)},[T])); k=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None)); p=b.propose(s1,[('a',None,1)])
        x=make(b,k,p); b.propose(s2,[('z',None,1)]); b.put(s0,'unshare',dict(of=k,honor={}),seen=[]); return b,p,x
    b,p,x=session('waive',lambda b,k,p: b.say(k,p,'waive',ob=oid(T)))
    ok('a revoked waiver, though cited, waives nothing',b.m.level(x,b.R())==1 and b.state(p,T)[0]=='unmet')
    O2=ob('main','a','b',('nobody',),q='late')
    b,p,x=session('oblige',lambda b,k,p: b.put(k,'obligation',{'target':p,'def':O2}))
    ok('a revoked obligation, cited, still binds',b.m.level(x,b.R())==1 and oid(O2) in b.judge(p)['states'])
    ok('a named obligation can\'t stand',b.put(s1,'obligation',{'target':p,'def':ob('main','a','b',('test',),standing=True)}) is None)
    # a rotation sponsors nobody; a vouch reaches the voice, whichever key it named
    b=Book(genesis({'s0':EVERY,'s3':EVERY},{'charter':C1,'main':C1},roots=['s0']))
    q=b.propose(s0,[('seat/s3',b.ch().state['seat/s3'],('seat','ks3n',EVERY))],X='charter'); b.say(s0,q,'approve'); b.land(s0,q,X='charter')
    p=b.propose(s0,[('a',None,1)]); b.say(b.ch().live['s3'],p,'approve')
    ok('a rotation sponsors nobody',not b.judge(p)['open'])
    b=Book(genesis({'s0':EVERY,'s3':EVERY},{'charter':C1,'main':('count','approve',('s3',None),1,())},roots=['s0']))
    q=b.propose(s0,[('seat/s3',b.ch().state['seat/s3'],('seat','ks3n',EVERY))],X='charter'); b.say(s0,q,'approve'); b.land(s0,q,X='charter')
    b.put(s0,'vouch',dict(seat=b.ch().live['s3'])); p=b.propose(s0,[('a',None,1)]); b.say(b.ch().live['s3'],p,'approve')
    ok('a vouch reaches the voice',b.judge(p)['open'])
    # adoption: a waiver can get past any obligation
    def adopt2(acts):
        b=Book(genesis({n:acts for n in seats},{'charter':('all',('met',),C1),'main':C1})); c=b.propose(s0,[('oblige/x',None,('oblige',ob('charter','',None,('nobody',))))],X='charter'); b.say(s0,c,'approve')
        return b.land(s0,c,X='charter') in b.m.blocks
    ok('adoption counts waivers',adopt2(EVERY) and not adopt2(NOWAIVE))
    # ---- draft 2's attacks, each now holding or stated
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'s2':tuple(a for a in EVERY if a!='narrow/test')},{'charter':C1,'main':('met',)},[T]))
    p1=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'fail',p1,[(None,'a','a\0','full')]); p2=b.propose(s0,[('a',None,1),('z',None,1)])
    b.evidence(s2,T,'pass',p2,[(None,'a','a\0','full')]); b.evidence(s2,T,'pass',p1,[(None,'a','a\0','full')]); st=b.state(p2,T); bl=b.land(s0,p2)
    ok('D2.1 no pass, made anywhere, silences a fail',st[0]=='disputed' and b.status(bl)=='unmatched')
    NO=('count','approve',ALL,99,())
    def adopt3(rule):
        b=Book(genesis(seats,{'charter':C1,'main':C1})); c=b.propose(s0,[('rule/charter',('rule',C1),('rule',rule))],X='charter'); b.say(s0,c,'approve'); return b.land(s0,c,X='charter') in b.m.blocks
    ok('D2.2 a rule that allows only changes adoption refuses is refused',not adopt3(('all',('changes','','root/zz',NO),('changes','root/zz\0',None,NO))) and not adopt3(('all',('changes','','ended/zz',NO),('changes','ended/zz\0',None,NO))) and adopt3(('all',('changes','','note',NO),('changes','note\0',None,NO))))
    ok('D2.4 a none on a counted action is refused',not adopt3(('all',C1,('none','approve',ALL,()))) and adopt3(('all',('count','approve',('s0','s1'),1,()),('none','approve',('s2',None),()))))
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':('by','s0','approve'),'main':('by','s0','approve')})); k=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None)); b.propose(s0,[('w',None,1)],X='main')
    last=b.last[s0]; e=b.m.E[last]; tw=b.m.admit(Ev('proposal',s0,e.seq,e.prev,[j for j in b.all() if j not in(last,e.prev)],dict(commons='main',change=(('q',None,1),),base=root_of({}))))
    q=b.propose(s1,[('note',None,1)],X='charter'); b.say(s0,q,'approve'); x=b.judge(q)['open']; b.say(k,q,'approve')
    ok('D2.3 a branched seat freezes a rule that needs it, and a share made before still serves, as stated',tw is not None and not x and b.judge(q)['open'])
    adv=('all',C1,('changes','seat/','seat0',('none','veto','subjects',())))
    b=Book(genesis(seats,{'charter':adv,'main':C1})); add=b.propose(s0,[('seat/s3',None,('seat','ks3',EVERY))],X='charter')
    rm=b.propose(s0,[('seat/s2',b.ch().state['seat/s2'],None),('root/s2',('root',),None)],X='charter'); rm1=b.propose(s0,[('seat/s1',b.ch().state['seat/s1'],None),('root/s1',('root',),None)],X='charter')
    for q in (add,rm,rm1): b.say(s0,q,'approve'); b.say(s2,q,'veto')
    ok('D2.5 only the subject vetoes changes to its own entry',b.judge(add)['open'] and not b.judge(rm)['open'] and b.judge(rm1)['open'])
    b=Book(genesis(seats,{'charter':C1,'main':('met',)},[T])); B_=[(None,'b','b\0','full')]; p=b.propose(s0,[('a',None,1)]); b.evidence(s1,T,'fail',p,B_)
    fix=b.propose(s0,[('b',None,1)]); b.evidence(s1,T,'pass',fix,B_); b.land(s0,fix); h=len(b.m.chain(b.R(),'main',b.ch())[0]); b.evidence(s1,T,'pass',p,B_,base=b.head())
    at=b.m.judge(p,b.R(),below=h)['states'][oid(T)][0]; bl=b.land(s0,p)
    c=b.propose(s0,[('seat/s1',b.ch().state['seat/s1'],None),('root/s1',('root',),None)],X='charter'); b.say(s0,c,'approve'); b.land(s0,c,X='charter')
    ok('D2.6 a landed proposal keeps the states it landed with',at=='met' and b.status(bl)=='matched' and b.state(p,T)[0]=='met' and not b.judge(p)['open'])
    # ---- draft 3's attacks
    base_=tuple(a for a in EVERY if a not in('waive','set-aside')); O=ob('charter','',None,('review',)); Cm=('all',('met',),C1)
    g=genesis({'s0':base_,'s1':base_,'s2':base_+('narrow/review',)},{'charter':Cm,'main':Cm},[O])
    b=Book(g); x=b.m.fit
    b2=Book(genesis({'s0':base_,'s1':base_},{'charter':C1,'main':Cm})); add=b2.propose(s0,[('oblige/r',None,('oblige',O))],X='charter'); b2.say(s0,add,'approve')
    ok('D3.1 a charter obligation nobody may set aside or waive is refused, at genesis too',not x and b2.land(s0,add,X='charter') is None)
    g=genesis({'s0':EVERY,'s1':base_+('waive',),'s2':base_+('narrow/review',)},{'charter':Cm,'main':Cm},[O]); b=Book(g)
    p=b.propose(s0,[('note0',None,1)],X='charter'); b.evidence(s2,O,'fail',p,()); f=b.evidence(s2,O,'fail',p,[('charter','note0','note0\0','full')])
    q=b.propose(s0,[('note',None,1)],X='charter')
    for u in b.ch().live.values(): b.say(u,q,'approve'); b.evidence(u,O,'pass',q,())
    y=b.state(q,O)[0]; z=b.say(s0,f,'set-aside'); j=b.judge(q)
    ok('D3.1 a slice-less fail is judged by everything; one that carries is cleared by a marked set-aside',y=='disputed' and j['open'] and z in j['mark'])
    ENT=('all',C1,('changes','rule/','rule0',('none','approve',ALL,())))
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':ENT,'main':C1})); q=b.propose(s0,[('note',None,1)],X='charter'); b.say(s1,q,'approve'); gl=b.land(s0,q,X='charter')
    ok('D3.4 a none inside one region binds only there, at genesis too',adopt3(ENT) and b.m.fit and gl in b.m.blocks)
    ok('D6 a none with apart forbids only those it would count',adopt3(('all',C1,('none','approve',ALL,('author',)))) and not adopt3(('all',C1,('none','approve',ALL,()))))
    r=('all',C1,('changes','seat/','seat0',('count','approve','subjects',1,()))); b=Book(genesis(seats,{'charter':r,'main':C1}))
    add=b.propose(s0,[('seat/s5',None,('seat','ks5',EVERY))],X='charter'); b.say(s0,add,'approve')
    r2=('all',C1,('changes','seat/','seat0',('none','veto','subjects',()))); b2=Book(genesis(seats,{'charter':r2,'main':C1}))
    add2=b2.propose(s0,[('seat/s5',None,('seat','ks5',EVERY))],X='charter'); b2.say(s0,add2,'approve')
    ok('D3.5 an admission has no subject: counting subjects forbids it, vetoing by subjects does not, as stated',not b.judge(add)['open'] and b2.judge(add2)['open'])
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'sx':EVERY},{'charter':C1,'main':('met',)},[T],roots=['s0','s1']))
    p=b.propose(s0,[('a',None,1)]); b.evidence(S('sx'),T,'fail',p,()); b.evidence(S('sx'),T,'fail',p,[(None,'a','b','full')]); q=b.propose(s1,[('a',None,1),('zz',None,9)]); b.evidence(s1,T,'pass',q,())
    ok('D3.3 a voice that could count for nothing refutes nothing',b.state(p,T)[0]=='unmet' and b.state(q,T)[0]=='met')
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('met',)},[T],roots=['s0','s1']))
    q=b.propose(s0,[('seat/s2',None,('seat','ks2',EVERY))],X='charter'); b.say(s0,q,'approve'); s2n=('seat',b.land(s0,q,X='charter'),'s2')
    p=b.propose(s0,[('a',None,1)]); b.evidence(s2n,T,'fail',p,[(None,'a','b','full')]); x=b.state(p,T)[0]
    sh=b.put(s2n,'share',dict(acts=('evidence/test','narrow/test'),may=False,max=None,at=None)); old=b.all()
    q=b.propose(s1,[('note',None,1)],X='charter'); b.say(s1,q,'approve'); b.land(s1,q,X='charter')
    q=b.propose(s1,[('root/s0',('root',),None)],X='charter'); b.say(s1,q,'approve'); b.land(s1,q,X='charter')
    p2=b.propose(s1,[('a',None,2)]); late=b.put(sh,'evidence',dict(ob=oid(T),result='fail',kind='test',p=None,base=G,heads=(),slices=((None,'x','x\0','full',b.m.rr({},'x','x\0','full')),),unpinned=False,commons='main'),seen=old)
    ok('a fail stays heard where a charter block reached it, and a backdated one is not',x=='refuted' and b.state(p,T)[0]=='refuted' and late is not None and b.state(p2,T)[0]=='unmet')
    b=Book(genesis({'s0':EVERY,'sx':EVERY},{'charter':C1,'main':('met',)},[T],roots=['s0'])); p=b.propose(s0,[('a',None,1)]); b.evidence(S('sx'),T,'fail',p,[(None,'a','b','full')])
    x=b.state(p,T)[0]; b.put(s0,'vouch',dict(seat=S('sx')))
    ok('a fail is heard once its voice could count',x=='unmet' and b.state(p,T)[0]=='refuted')
    b=Book(genesis({'s0':EVERY,'s1':EVERY,'s2':EVERY},{'charter':C1,'main':('met',)},[T])); k=b.put(s2,'share',dict(acts=('evidence/test','narrow/test'),may=False,max=None,at=None))
    p=b.propose(s0,[('a',None,1)]); f=b.evidence(k,T,'fail',p,[(None,'a','b','full')]); b.propose(s1,[('z',None,1)]); b.put(s2,'unshare',dict(of=k,honor={}),seen=[])
    q=b.propose(s0,[('a',None,1),('y',None,1)]); b.evidence(s1,T,'pass',q,[(None,'y','z','full')])
    ok('A62 a revoked session\'s cited fail still closes where its slices hold',b.m.level(f,b.R())==1 and b.state(p,T)[0]=='refuted' and b.state(q,T)[0]=='disputed')
    # ---- draft 4's attacks and the comparison's cases
    base_=tuple(a for a in EVERY if a not in('waive','set-aside')); O=ob('charter','',None,('review',)); Cm=('all',('met',),C1); SL=[('charter','',None,'names')]
    ok('D4.1 one voice that may waive can be the attacker or dead: refused',not Book(genesis({'s0':base_,'s1':base_,'s2':base_+('waive','narrow/review')},{'charter':Cm,'main':Cm},[O])).m.fit)
    b=Book(genesis({'s0':base_+('waive',),'s1':base_+('waive',),'s2':base_+('waive','narrow/review')},{'charter':Cm,'main':Cm},[O]))
    m=b.m; x=b.put(s0,'proposal',dict(commons='main',change=(('q',None,1),),base=root_of({}))); e=m.E[x]
    m.admit(Ev('proposal',s0,e.seq,e.prev,[j for j in b.all() if j!=x],dict(commons='main',change=(('r',None,1),),base=root_of({}))))
    p=b.propose(s1,[('note0',None,1)],X='charter'); b.evidence(s2,O,'fail',p,SL); q=b.propose(s1,[('note',None,1)],X='charter')
    for u in (s1,s2): b.say(u,q,'approve')
    b.say(s0,q,'waive',ob=oid(O)); y=b.judge(q)['open']; w=b.say(s1,q,'waive',ob=oid(O)); j=b.judge(q)
    ok('D4.1 the attacker holding a fail and a branched waiver: a second voice clears it, marked',not y and j['open'] and w in j['mark'])
    d=ob('main','',None,('test',),apart=('author',)); b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('met',)},[d],roots=['s0']))
    q=b.propose(s0,[('seat/s5',None,('seat','k5',EVERY))],X='charter'); b.say(s0,q,'approve'); s5=('seat',b.land(s0,q,X='charter'),'s5')
    p=b.propose(s0,[('a',None,1)]); b.evidence(s5,d,'fail',p,[(None,'a','b','full')]); p1=b.propose(S('s1'),[('a',None,1)])
    ok('E1 could count is judged with the obligation\'s apart out of the graph',b.state(p,d)[0]=='unmet' and b.state(p1,d)[0]=='refuted')
    ok('E3 a genesis with an ended/ entry is no ledger',not Book(genesis(seats,{'charter':C1,'main':('met',)},more={'ended/s9':('ended',S('s9'),())})).m.fit)
    d=ob('main','',None,('test',),q='only'); b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':('met',)}))
    p=b.propose(s0,[('a',None,1)]); k=b.put(s0,'share',dict(acts=('evidence/test',),may=True,max=None,at=None)); f=b.evidence(k,d,'fail',p,seen=[p,k])
    b.put(s1,'ruling',dict(target=p,say='approve'),seen=[f]); b.put(s0,'obligation',{'target':p,'def':d},seen=[p]); b.put(s0,'unshare',dict(of=k,honor={}),seen=[p])
    ok('D9 a citer that never saw the obligation cites nothing',b.m.level(f,b.R())==0)
    b=Book(genesis({'s0':EVERY,'s1':EVERY},{'charter':C1,'main':C1})); ch_=(('a',None,1),); k=b.put(s0,'share',dict(acts=('order',),may=True,max=None,at=None))
    r0=b.land(k,None,change=ch_); p=b.propose(s1,ch_,base=root_of({})); b.say(s1,p,'approve'); b.put(s0,'unshare',dict(of=k,honor={})); r1=b.land(s0,p)
    ok('a block whose only first report names the proposal carries it out, though it had seen another report',b.status(r1)=='matched' and not b.judge(p)['open'] and b.m.landed(p,b.R(),b.ch()) is not None)
    # ---- draft 5's attacks
    r0,r1=S('r0'),S('r1')
    def strand(checkpoint):
        b=Book(genesis({'r0':EVERY,'r1':EVERY},{'charter':C1,'main':('met',)},[T],roots=['r0','r1']))
        q=b.propose(r1,[('seat/H',None,('seat','kH',EVERY))],X='charter'); b.say(r1,q,'approve'); H=('seat',b.land(r1,q,X='charter'),'H')
        p=b.propose(r0,[('a',None,1)]); b.evidence(H,T,'fail',p,()); b.evidence(r0,T,'pass',p,())
        if checkpoint: b.land(r0,None,change=(),X='charter')
        q=b.propose(r0,[('seat/r1',b.ch().state['seat/r1'],None),('root/r1',('root',),None)],X='charter'); b.say(r0,q,'approve'); b.land(r0,q,X='charter')
        return b.state(p,T)[0],b.status(b.land(r0,p))
    ok('D5.1 a fail is heard under the charter before the first block that reached it',strand(False)==('disputed','unmatched') and strand(True)==('disputed','unmatched'))
    base_=tuple(a for a in EVERY if a not in('waive','set-aside')); O=ob('charter','',None,('review',)); Cm=('all',('met',),C1)
    b=Book(genesis({'s0':base_+('waive',),'s1':base_,'s2':base_+('waive','narrow/review')},{'charter':Cm,'main':Cm},[O])); m=b.m
    x=b.put(s0,'proposal',dict(commons='main',change=(('q',None,1),),base=root_of({}))); e=m.E[x]
    m.admit(Ev('proposal',s0,e.seq,e.prev,[j for j in b.all() if j!=x],dict(commons='main',change=(('r',None,1),),base=root_of({}))))
    p=b.propose(s1,[('note0',None,1)],X='charter'); b.evidence(s2,O,'fail',p,[('charter','',None,'names')]); q=b.propose(s1,[('note',None,1)],X='charter')
    for u in b.ch().live.values(): b.say(u,q,'approve')
    b.say(s0,q,'waive',ob=oid(O))
    ok('D5.2 one branched waiver and one hostile freeze charter evidence, as stated',m.fit and not b.judge(q)['open'])
    b=Book(genesis(seats,{'charter':C1,'main':('met',)},[T])); p=b.propose(s0,[('a',None,1)]); e1=b.evidence(s1,T,'pass',p,[(None,'a','b','full')]); before=b.all()
    r1=b.land(s0,p,seen=before); e2=b.evidence(s2,T,'pass',p,[(None,'a','b','full')],base=G,seen=before); r2=b.land(s1,p,seen=before+[e2])
    st=b.state(p,T)
    ok('D2 a landed proposal keeps the judgment of its lowest first report',b.m.valid[r1][0]==b.m.valid[r2][0] and b.status(r1)=='matched' and st[3]==[e1])
    b=Book(genesis({n:base_ for n in seats},{'charter':('all',('met',),C1),'main':C1},[O],more={'sealed':('sealed',)}))
    ok('E2 a sealed charter skips the two-waiver check',b.m.fit and not Book(genesis({n:base_ for n in seats},{'charter':C1,'main':C1},[O])).m.fit)
    return out
# ---- a second computation: states, counts and rules from the text, comparing manifests and not roots
def capture(E,roots,S,gone):
    """The fewest seats that cut every path from a root to S, by brute force."""
    nodes=sorted(({x for e in E for x in e}|set(roots)|set(S))-gone,key=repr); S=set(S)-gone
    adj={}
    for a,b in E: adj.setdefault(a,[]).append(b)
    for k in range(len(nodes)+1):
        for C in itertools.combinations(nodes,k):
            C=set(C)|gone; seen={x for x in roots if x not in C}; q=list(seen)
            for u in q:
                for w in adj.get(u,()):
                    if w not in C and w not in seen: seen.add(w); q.append(w)
            if not seen&S: return k
def acts2(r):
    if r[0] in('all','any'): return set().union(*[acts2(x) for x in r[1:]])
    return acts2(r[3]) if r[0]=='changes' else {r[2]} if r[0]=='by' else {r[1]} if r[0] in('count','share') else set()
class Plain:
    """States, obligations and rules read again off the text, for one model's events."""
    def __init__(s,m):
        s.m=m; s.memo={}; s.cont={}
        for n in sorted(m.blocks,key=lambda n: m.blocks[n].height):                 # rotations, oldest first
            c=m.blocks[n]
            for name,frm,to in m.E[n].body['change']:
                if name.startswith('seat/') and frm is not None and to is not None and name[5:] in c.up.live: s.cont[('seat',n,name[5:])]=c.up.live[name[5:]]
    def voice(s,x):
        while x in s.cont: x=s.cont[x]
        return x
    def seat(s,j): return s.voice(s.m.grants[s.m.E[j].under]['path'][0])
    def living(s,c): return {s.voice(x) for x in c.live.values()}
    def made_at(s,p): return s.m.line(s.m.reach[p])
    def roots(s,c): return {s.voice(x) for nm,x in c.live.items() if 'root/'+nm in c.state}
    def graph(s,R,ch):
        m=s.m
        return s.admission(ch)|{(s.seat(j),s.voice(m.E[j].body['seat'])) for j in bits(R) if m.E[j].kind=='vouch' and m.level(j,R,ch)==2},s.roots(ch)
    def admission(s,ch):
        m=s.m; E=set()
        for c in m.path(ch):
            if c.up is None or not m.E[c.at].body['change']: continue
            p=m.E[c.at].body['proposal']; r=c.reach&~(1<<c.at); L=s.living(s.made_at(p))&s.living(c.up)
            sp={s.seat(j) for j in bits(r) if m.E[j].kind=='ruling' and m.E[j].body['target']==p and m.E[j].body['say'] in acts2(c.up.state['rule/charter'][1])
                and m.level(j,r,c.up)==2 and s.seat(j) in L}
            E|={(a,('seat',c.at,n[5:])) for n,_,to in m.E[c.at].body['change'] if n.startswith('seat/') and to is not None and ('seat',c.at,n[5:]) not in s.cont for a in sp}
        return E
    def count(s,E,roots,S,gone):
        key=(frozenset(E),frozenset(roots),frozenset(S),frozenset(gone))
        if key not in s.memo: s.memo[key]=capture(E,roots,S,frozenset(gone))
        return s.memo[key]
    def apart(s,fl,p,ch,E):
        a=s.seat(p); out={a} if {'author','sponsors'}&set(fl) else set()
        if 'sponsors' in fl: out|={x for x,y in s.admission(ch) if y==a}
        if 'subjects' in fl and s.m.E[p].body['commons']=='charter':
            for n,_,_ in s.m.E[p].body['change']:
                for L in (ch.live,s.made_at(p).live):
                    if n.startswith('seat/') and n[5:] in L: out.add(s.voice(L[n[5:]]))
        return out
    def version(s,p,R,ch,below):
        m=s.m; b=m.E[p].body; X=b['commons']
        if X=='charter': M=dict(ch.state)
        elif X not in ch.pins: return None
        elif below is not None: M=m.manifest(m.chain(R,X,ch)[0][below-1])
        else:
            M=[m.manifest(x) for x in m.chain(R,X,ch)[0] if root_of(m.manifest(x))==b['base']]
            if not M: return None
            M=M[-1]
        prop=dict(M)
        for n,f,t in b['change']:
            if prop.get(n)!=f: return None
            if t is None: prop.pop(n)
            else: prop[n]=t
        return X,prop,dict({X:M},**({} if X=='charter' else {'charter':ch.state}),**{Y:m.manifest(m.chain(R,Y,ch)[0][-1]) for Y in ch.pins if Y!=X})
    def obligations(s,p,R,ch,below=None):
        m=s.m; b=m.E[p].body; X=b['commons']; chP=s.made_at(p); out={}
        hits=lambda d: D(d)['commons']==X and any(inr(n,D(d)['lo'],D(d)['hi']) for n,_,_ in b['change'])
        span=[]; c=ch
        while True:
            span.append(c)
            if c is chP: break
            c=c.up
        free=lambda d: all('lifted/'+oid(d) in c.state for c in span)
        for c in span: out.update({oid(v[1]):v[1] for n,v in c.state.items() if n.startswith('oblige/') and hits(v[1])})
        out.update({oid(d):d for d in b.get('obliges',())})
        if X=='charter': return out
        for j in bits(R):
            e=m.E[j]
            if e.kind=='obligation' and m.level(j,R,ch)>0:
                d=e.body['def']
                if hits(d) and (e.body['target']==p or e.body['target'] is None and not free(d)): out[oid(d)]=d
        done=[m.E[k].body['proposal'] for h,x in enumerate(m.chain(R,X,ch)[0][1:below],1) if m.status(R,X,x,ch)=='matched' for k in m.reports(x,h,R,X,ch)] if X in ch.pins else []
        for q in done:
            if q is None: continue
            for d in m.E[q].body.get('obliges',()):
                if D(d)['standing'] and hits(d) and not free(d): out[oid(d)]=d
        return out
    def state(s,d,p,R,ch,V,aside,waived):
        m=s.m; x=D(d); E,roots=s.graph(R,ch); gone=s.apart(x['apart'],p,ch,E); ev=[]
        get=lambda W,of: W[1] if of is None else W[2].get(of)
        cut=lambda M,lo,hi,v: {n:(y if v=='full' else 1) for n,y in M.items() if inr(n,lo,hi)}
        for j in bits(R):
            e=m.E[j]; b=e.body
            if e.kind!='evidence' or b['ob']!=oid(d) or j in aside or b['kind'] not in x['kinds'] or m.ats[j][0]!=x['commons']: continue
            if not inr(m.grants[e.under]['path'][0][2],*x['scope']) or s.seat(j) in gone: continue
            l=m.level(j,R,ch)
            firsts=[c for c in m.path(ch)[1:] if (c.reach>>j)&1]
            heard=lambda: any(s.count(*s.graph(X,c),{s.seat(j)},gone)>0 for X,c in [(R,ch)]+[(f_.reach&~(1<<f_.at),f_.up) for f_ in firsts[:1]])
            if not(b['result']=='pass' and l==2 and s.seat(j) in s.living(ch) or b['result']=='fail' and l>0 and heard()): continue
            sl=[q[:4] for q in b['slices']] if 'narrow/'+b['kind'] in m.grants[e.under]['acts'] and b['slices'] else [(None,'',None,'full')]+[(Y,'',None,'full') for Y in x['reads']]
            if any(get(m.ats[j],of) is None for of,_,_,_ in sl): continue
            ok=True
            for of,lo,hi,v in x['floor']:
                iv=[(a,z) for o,a,z,w in sl if o==of and (w=='full' or v=='names')]
                if not all(any(inr(q,a,z) for a,z in iv) for q in [lo]+[z for a,z in iv if z is not None and inr(z,lo,hi)]): ok=False
            if ok: ev.append((j,sl))
        res=lambda j: m.E[j].body['result']
        carry=lambda j,sl,W: not m.E[j].body.get('unpinned') and all(get(W,of) is not None and cut(get(m.ats[j],of),lo,hi,v)==cut(get(W,of),lo,hi,v) for of,lo,hi,v in sl)
        on=lambda j,W: m.ats[j][0]==W[0] and m.ats[j][1]==W[1] and all(W[2].get(Y)==M for Y,M in m.ats[j][2].items())
        silenced=lambda j,sl: res(j)=='pass' and any(res(k)=='fail' and (carry(j,sl,m.ats[k]) or carry(k,sk,m.ats[j])) for k,sk in ev)
        cur=[j for j,sl in ev if on(j,V) or carry(j,sl,V) and not silenced(j,sl)]
        if waived: return 'waived',cur
        P=[j for j in cur if res(j)=='pass']; F=[j for j in cur if res(j)=='fail']
        if P and F: return 'disputed',cur
        if F: return 'refuted',cur
        return ('met' if s.count(E,roots,{s.seat(j) for j in P},gone)>=x['t'] else 'unmet'),cur
    def asides(s,R,ch):
        m=s.m; out={}
        for j in bits(R):
            e=m.E[j]
            if e.kind=='ruling' and e.body['say']=='set-aside':
                t=m.E[e.body['target']]; l=m.level(j,R,ch)
                if l==2 or l==1 and t.kind=='evidence' and t.body['result']=='pass': out.setdefault(e.body['target'],set()).add(j)
        return out
    def yes(s,p,R,ch,a):
        m=s.m; L=s.living(s.made_at(p))&s.living(ch)
        return {s.seat(j) for j in bits(R) if m.E[j].kind=='ruling' and m.E[j].body['target']==p and m.E[j].body['say']==a and m.level(j,R,ch)==2 and s.seat(j) in L}
    def holds(s,r,p,R,ch,st,ruled):
        m=s.m; E,roots=s.graph(R,ch); f=lambda x: s.holds(x,p,R,ch,st,ruled)
        if r[0]=='all': return all(f(x) for x in r[1:])
        if r[0]=='any': return any(f(x) for x in r[1:])
        if r[0]=='met': return all(v[0 if ruled else 1] in('met','waived') for v in st.values())
        if r[0]=='changes': return f(r[3]) if any(inr(n,r[1],r[2]) for n,_,_ in m.E[p].body['change']) else True
        if r[0]=='by': return r[1] in ch.live and s.voice(ch.live[r[1]]) in s.yes(p,R,ch,r[2])
        sc=r[2]; gone=s.apart(r[-1],p,ch,E); subj=s.apart(('subjects',),p,ch,E)
        ins=lambda x: s.voice(x) in subj if sc=='subjects' else inr(x[2],*sc)
        if r[0]=='none':
            A=s.asides(R,ch) if ruled else {}
            return all(not(m.E[j].kind=='ruling' and m.E[j].body['target']==p and m.E[j].body['say']==r[1]) or j in A or not ins(m.grants[m.E[j].under]['path'][0]) or s.seat(j) in gone or m.level(j,R,ch)==0 for j in bits(R))
        y=s.count(E,roots,{x for x in s.yes(p,R,ch,r[1]) if ins(x)},gone)
        if r[0]=='count': return y>=r[3]
        el={s.voice(x) for L in (s.made_at(p).live,ch.live) for x in L.values() if ins(x) and 'rule' in m.grants[x]['acts']}
        return y>0 and r[4]*y>=r[3]*s.count(E,roots|s.roots(s.made_at(p)),el,gone)
    def judge(s,p,R,ch,below=None):
        m=s.m; X=m.E[p].body['commons']
        if below is None:
            if X=='charter': mine=[(c.reach&~(1<<c.at),c.up,None) for c in m.path(ch)[1:] if m.E[c.at].body['proposal']==p]
            else: mine=[(m.reach[k]&~(1<<k),m.line(m.reach[k]&~(1<<k)),h) for h,x in enumerate(m.chain(R,X,ch)[0][1:],1) if m.status(R,X,x,ch)=='matched' for k in sorted(m.reports(x,h,R,X,ch)) if m.E[k].body['proposal']==p] if X in ch.pins else []
            if mine: return s.judge(p,*mine[0])[0],False,False
        rule=ch.state.get('rule/'+X); V=s.version(p,R,ch,below)
        if V is None: return {},False,False
        A=s.asides(R,ch); st={}
        for i,d in s.obligations(p,R,ch,below).items():
            w=any(m.E[j].kind=='ruling' and m.E[j].body['say']=='waive' and m.E[j].body['target']==p and m.E[j].body['ob']==i and m.level(j,R,ch)==2 for j in bits(R))
            st[i]=(s.state(d,p,R,ch,V,set(A),w)[0],s.state(d,p,R,ch,V,set(),False)[0])
        if rule is None or m.level(p,R,ch)<2 or m.done(p,X,R,ch,below): return st,False,False
        return st,s.holds(rule[1],p,R,ch,st,True),s.holds(rule[1],p,R,ch,st,False)
# ---- random worlds
NAMES=('a','b','b1','b2','c','x','y')
def check_of(d,V):
    """What an honest key's check finds on a version, and the slices it read."""
    x=D(d); X,prop,cur=V
    if 'review' in x['kinds']: return int(root_of(prop),16)%5!=0,[(None,'',None,'full')]
    if x['q']=='side': return cur.get('side',{}).get('a',0)+prop.get('x',0)<=5,[(None,'x','x\0','full'),('side','a','a\0','full')]
    sl=[(None,'a','a\0','full'),(None,'b','c','names')]; v=prop.get('a',0)
    for n in sorted(prop):
        if inr(n,'b','c'): sl.append((None,n,n+'\0','full')); v+=prop[n]
    return v<=6,sl
def rand_ob(r,X='main'):
    if X=='charter': return ob('charter','rule/','rule0',('review',),t=r.choice([1,1,2]),apart=r.choice([(),('author',)]))
    k=r.random()
    if k<.3: return ob('main','',None,('test',),floor=r.choice([(),((None,'a','c','full'),),((None,'b','c','names'),)]),t=r.choice([1,1,2]))
    if k<.5: return ob('main','',None,('review',),apart=('author',))
    if k<.7: return ob('main','x','y\0',('test',),reads=('side',),q='side')
    lo,hi=r.choice(['','b','c']),r.choice([None,'c','x'])
    return ob('main',lo,hi if hi is None or hi>lo else None,('test',),standing=r.random()<.6,q='p%d'%r.randint(0,3))
def rand_rule(r,X):
    sc=r.choice([ALL,ALL,('s0','s2'),('s1',None)]); ap=r.choice([(),(),('author',),('author','sponsors'),('subjects',)])
    k=r.random(); met=('met',)
    if X=='charter' and k<.12: return ('count','approve',ALL,r.choice([5,6]),())                 # one nobody can meet
    if k<.2: return ('all',met,('count','approve',sc,r.randint(1,2),ap))
    if k<.35: return ('any',met,('by',r.choice(['s0','s1']),'approve'))
    if k<.5: return ('all',met,('share','approve',ALL,r.choice([1,2]),3,()),('none','veto',sc,ap))
    if k<.65: return ('all',('count','approve',sc,1,()),('none','veto',ALL,('subjects',)))
    if k<.8: return ('all',met,('changes','seat/','seat0',('count','approve',ALL,2,())),('count','approve',ALL,1,ap))
    if k<.9: return met if X!='charter' else ('all',met,('count','approve',ALL,1,()))
    if k<.92: return ('all',met,('count','approve',ALL,1,()),('none','veto',sc,()))
    if k<.95: return ('all',('count','approve',ALL,1,ap),('changes',*r.choice([('rule/','rule0'),('seat/','seat0'),('a','c')]),('none','approve',sc,r.choice([(),('author',)]))),('none','approve',('s3',None),('author',)))
    return ('all',('count','approve',ALL,1,ap),('changes','seat/','seat0',('none','veto','subjects',())),('changes','root/','root0',('count','approve','subjects',1,())))
class World(BS.World):
    def __init__(s,r,M=Model):
        s.r=r; n=r.randint(2,4); s.names=['s%d'%i for i in range(n)]; s.spare=['s%d'%i for i in range(n,n+2)]
        acts=lambda i: EVERY if i==0 else tuple(a for a in EVERY if a in('propose','rule') or r.random()<.75)
        roots=[x for x in s.names if x=='s0' or r.random()<.6]
        s.gen=genesis({x:acts(i) for i,x in enumerate(s.names)},{X:rand_rule(r,X) if X!='charter' or r.random()<.8 else ('count','approve',ALL,1,()) for X in ('charter','main','side')},
                      [rand_ob(r) for _ in range(r.randint(0,3))]+([rand_ob(r,'charter')] if r.random()<.3 else []),roots,{'commons/side':('commons',)})
        if not M(s.gen,[]).fit: s.gen['rule/charter']=('rule',('count','approve',ALL,1,()))
        if not M(s.gen,[]).fit: s.gen={k:v for k,v in s.gen.items() if not k.startswith('oblige/')}
        if r.random()<.03: s.gen[r.choice(['ended/zz','root/zz'])]=('ended',('seat',G,'zz'),()) if r.random()<.5 else ('root',)   # a genesis nobody can adopt
        s.m=M(s.gen,[]); s.know={}; s.n=0; s.honest={}; s.lies=set()
    def charter_change(s,ch,K,u=None):
        r=s.r; st=ch.state; x=r.choice(s.names+s.spare); k=r.random(); cur=st.get('seat/'+x); out=[]
        if k<.3:
            s.n+=1; out=[('seat/'+x,cur,('seat','k%d%s'%(s.n,x),tuple(a for a in EVERY if a in('propose','rule') or r.random()<.7)))]
            if r.random()<.4: out.append(('root/'+x,st.get('root/'+x),('root',)))
        elif k<.45 and cur is not None: out=[('seat/'+x,cur,None)]+([('root/'+x,('root',),None)] if 'root/'+x in st else [])
        elif k<.55 and cur is not None: out=[('root/'+x,st.get('root/'+x),None if 'root/'+x in st else ('root',))]
        elif k<.75: X=r.choice(['charter','main','side']); out=[('rule/'+X,st.get('rule/'+X),('rule',rand_rule(r,X)))]
        elif k<.85: o='oblige/%d'%r.randint(0,4); out=[(o,st.get(o),None if o in st and r.random()<.5 else ('oblige',rand_ob(r,r.choice(['main','main','charter']))))]
        elif k<.95: d=rand_ob(r); out=[('lifted/'+oid(d),st.get('lifted/'+oid(d)),('lifted',))]
        else: out=[('commons/side',st.get('commons/side'),('commons',))]
        if cur is not None and out[0][0]=='seat/'+x and r.random()<.4:
            honor={}
            for j in bits(K):
                if r.random()<.6: honor[s.m.E[j].under]=j
            out.append(('ended/'+x,st.get('ended/'+x),('ended',ch.live[x],tuple(sorted(honor.items(),key=repr)))))
        return tuple(c for c in out if c[1]!=c[2])
    def base(s,K,X):
        """A base for evidence: the head of a commons in K, as an event."""
        m=s.m; ch=m.line(K)
        if X=='charter': return ch.at
        if X not in ch.pins: return None
        b=m.chain(K,X,ch)[0][-1]
        return G if b==G else min((j for j in bits(K) if m.valid.get(j,(None,))[0]==b),default=None)
    def evidence(s,u,p,d,K,fork=False,honest=True,landed=False):
        """A key runs a check on a proposal's version, or on what it would land as, and says what it found."""
        r,m=s.r,s.m; X=m.E[p].body['commons'] if p is not None else 'main'
        if X!=D(d)['commons']: return None
        base=s.base(K,X); heads=tuple((Y,s.base(K,Y)) for Y in ('side',) if X=='main' and s.base(K,Y) is not None)
        if base is None: return None
        M=m.mani(base,X)
        if M is None: return None
        prop=model.apply(M,m.E[p].body['change']) if p is not None else M
        if prop is None: return None
        V=(X,prop,dict({X:M},**{Y:m.mani(j,Y) for Y,j in heads})); ok,sl=check_of(d,V); lie=None
        if not honest or r.random()<.12:
            lie=r.choice(['flip','short','unpinned','none'])
            if lie=='flip': ok=not ok
            if lie=='short': sl=sl[:1]
        kind=r.choice(D(d)['kinds']); res='unable' if r.random()<.04 else 'pass' if ok else 'fail'
        if r.random()<.06 and lie!='short': sl=[]                                   # names nothing: judged by everything
        sl=tuple((of,lo,hi,v,m.rr(m.get(V,of),lo,hi,v)) for of,lo,hi,v in sl if m.get(V,of) is not None)
        i=s.put(u,'evidence',dict(ob=oid(d),result=res,kind=kind,p=p,base=base,heads=heads,slices=sl,unpinned=lie=='unpinned',commons=X),K|(m.reach[base] if base!=G else 0),fork)
        if i is not None:
            if lie in(None,'unpinned','none'): s.honest[i]=d
            else: s.lies.add(i)
        return i
    def act(s,u,K,fork=False,honest=True):
        """One judging act by a grant: evidence, an obligation, a vouch, a waiver or a set-aside."""
        r,m=s.r,s.m; ch=m.line(K); props=[j for j in bits(K) if m.E[j].kind=='proposal']; k=r.random()
        if k<.45 and props:
            p=r.choice(props[-5:]); obs=list(m.obligations(p,K,ch).values())
            if obs: return s.evidence(u,p,r.choice(obs),K,fork,honest)
        elif k<.55 and props:
            p=r.choice(props[-5:]); d=rand_ob(r,m.E[p].body['commons'])
            return s.put(u,'obligation',{'target':None if D(d)['standing'] else p,'def':d},K,fork)
        elif k<.7:
            seats=[g for g in m.grants if isinstance(g,tuple) and (g[1]==G or (K>>g[1])&1)]
            if seats: return s.put(u,'vouch',dict(seat=r.choice(seats)),K,fork)
        elif k<.8 and props:
            p=r.choice(props[-5:]); obs=list(m.obligations(p,K,ch))
            if obs: return s.put(u,'ruling',dict(target=p,say='waive',ob=r.choice(obs)),K,fork)
        elif k<.92:
            t=[j for j in bits(K) if m.E[j].kind=='evidence' or m.E[j].kind=='ruling' and m.E[j].body['say']=='veto']
            if t: return s.put(u,'ruling',dict(target=r.choice(t[-6:]),say='set-aside',reason=1),K,fork)
        else:
            d=r.choice([v[1] for n,v in ch.state.items() if n.startswith('oblige/')] or [rand_ob(r)])
            if D(d)['commons']=='main': return s.evidence(u,None,d,K,fork,honest)
    def drive(s,c=None):
        r,m=s.r,s.m; c=c or s.main(); A=m.on(c); gs,seats=s.live(c); X=r.choice(['charter','main','main','main','side'])
        voice=lambda x: r.choice([g for g in gs if m.grants[g]['path'][0]==x])
        near=lambda: A if r.random()<.85 or not A else m.reach[r.choice(list(bits(A)))]
        u=voice(r.choice(seats)); K=s.join(u,near()); ch=m.line(K)
        if X!='charter' and X not in ch.pins: return
        if X=='charter': change=s.charter_change(ch,K)
        else:
            cur=m.manifest(m.chain(K,X,ch)[0][-1]); change=tuple(sorted({n:(n,cur.get(n),r.choice([None,1,2,3,4])) for n in r.sample(NAMES,r.choice([1,1,2]))}.values()))
            change=tuple(q for q in change if q[1]!=q[2])
        if not change: return
        extra=tuple(rand_ob(r,X) for _ in range(r.random()<.25)) if X!='side' else ()
        p=s.put(u,'proposal',dict(commons=X,change=change,obliges=extra,**({} if X=='charter' else {'base':root_of(m.manifest(m.chain(K,X,ch)[0][-1]))})))
        if p is None: return
        for _ in range(r.randint(0,4)):
            v=voice(r.choice(seats)); K=s.join(v,m.reach[p])
            if (K>>p)&1:
                obs=list(m.obligations(p,K,m.line(K)).values())
                if obs: s.evidence(v,p,r.choice(obs),K)
        for x in seats:
            if r.random()<.85: v=voice(x); s.join(v,m.reach[p],near() if r.random()<.5 else 0); s.put(v,'ruling',dict(target=p,say='approve' if r.random()<.93 else 'veto'))
        if r.random()<.15: v=voice(r.choice(seats)); s.act(v,s.join(v,m.reach[p]))
        done=False
        for x in r.sample(seats,len(seats)):
            if r.random()<.3 or done: continue
            v=voice(x); K=s.join(v,s.all_on(v,c) if r.random()<.9 else m.reach[p]); ch=m.line(K)
            if X!='charter' and r.random()<.8 and (K>>p)&1:            # an honest lander re-runs what doesn't hold where it lands
                h=len(m.chain(K,X,ch)[0]) if X in ch.pins else None
                for i,d in m.obligations(p,K,ch).items():
                    if h and m.judge(p,K,ch,h)['states'].get(i,('met',))[0]!='met': s.evidence(v,p,d,K,landed=True); K=s.join(v,K)
            b=s.body(X,K,p,change)
            if b is None: continue
            i=s.put(v,'block',b); done|=i is not None and (X=='charter' or i in m.valid)
            if done and X!='charter' and r.random()<.3:                  # a twin, and a second first report of the same block naming it
                K0=m.reach[i]&~(1<<i); w=voice(r.choice(seats)); q=s.put(w,'proposal',dict(commons=X,change=change,base=b.get('prev') and root_of(m.manifest(b['prev']))),K0,True)
                if q is not None:
                    for y in seats: s.put(voice(y),'ruling',dict(target=q,say='approve'),K0|m.reach[q],True)
                    o=voice(r.choice(seats)); s.put(o,'block',dict(b,proposal=q),K0|m.reach[q]|functools.reduce(lambda x,y: x|y,[m.reach[j] for j in bits(m.on(c)) if m.E[j].kind=='ruling' and m.E[j].body['target']==q],0),True)
    def step(s,bad=True):
        r=s.r
        if r.random()<.2:
            c=s.main(); gs,_=s.live(c); u=r.choice(gs); return s.act(u,s.join(u,s.need(u),s.m.on(c)))
        return super().step(bad)
    def naughty(s,who=None):
        r,m=s.r,s.m
        if r.random()<.5 or who is not None and not who: return super().naughty(who)
        gs=who if who is not None else list(m.grants); A=s.all()
        if not gs or not A: return
        u=r.choice(gs); K=s.need(u)
        for x in r.sample(list(bits(A)),min(4,bin(A).count('1'))):
            if m.line(K|m.reach[x]) is not None: K|=m.reach[x]
        if r.random()<.3:                                              # a landing with more than its proposal
            P=[j for j in bits(K) if m.E[j].kind=='proposal' and m.E[j].body['commons']=='main']
            ch=m.line(K)
            if P and 'main' in ch.pins:
                p=r.choice(P); q=dict((n,(n,f,t)) for n,f,t in m.E[p].body['change']); cur=m.manifest(m.chain(K,'main',ch)[0][-1])
                n=r.choice([x for x in NAMES if x not in q]); q[n]=(n,cur.get(n),9); b=s.body('main',K,p,tuple(sorted(q.values())))
                if b: s.put(u,'block',b,K,r.random()<.5)
            return
        s.act(u,K,r.random()<.7,honest=False)
RANK={'met':2,'waived':2,'unmet':1,'refuted':0,'disputed':0}
def contexts(m,R,c):
    """Every place a decision is judged: each proposal where we stand, each landing by its first reports, each charter block."""
    out=[(p,R,c,None) for p in bits(R) if m.E[p].kind=='proposal']
    for X in c.pins:
        for h,b in enumerate(m.chain(R,X,c)[0][1:],1):
            for j in m.reports(b,h,R,X,c):
                p=m.E[j].body['proposal']
                if p is not None and m.E[p].kind=='proposal': r=m.reach[j]&~(1<<j); out.append((p,r,m.line(r),h,j))
    for x in m.path(c)[1:]:
        p=m.E[x.at].body['proposal']
        if p is not None: out.append((p,x.reach&~(1<<x.at),x.up,None,x.at))
    return out
def check(M,worlds,seed,stats=None,stop=True,only=None):
    fails={}
    def bad(k,w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
    S=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n) if stats is not None else None
    for w in (only or range(worlds)):
        r=random.Random(seed*100003+w); W=World(r,M); dirty=r.random()<.6
        for _ in range(r.randint(10,40)): W.step(dirty)
        m=W.m; c=W.main() if r.random()<.7 else r.choice(m.leaves()); R=m.on(c); P=Plain(m); A=m.asides(R,c)
        S('events',sum(e is not None for e in m.E)); S('evidence',sum(e is not None and e.kind=='evidence' for e in m.E)); S('lies',len(W.lies))
        for ctx in contexts(m,R,c):
            p,RR,ch,h=ctx[:4]; J=m.judge(p,RR,ch,h); st,o,ob_=P.judge(p,RR,ch,h); S('judged')
            for v in J['states'].values(): S(v[0]); S('marked',v[0]!=v[1])
            # 1 the same states and decisions, read again off the text
            if {i:v[:2] for i,v in J['states'].items()}!=st: bad('states differ from the text',w)
            if (J['open'],J['bare'])!=(o,ob_): bad('decision differs from the text',w)
            if len(ctx)>4:
                j=ctx[4]
                if j in m.blocks and not J['open']: bad('a charter block whose decision was closed',w)
                if j in m.valid:
                    if m.valid[j][1]!=(J['open'] and m.E[j].body['change']==m.E[p].body['change']): bad('a landing matched against its decision',w)
                    if len({m.E[k].body['proposal'] for k in m.reports(m.valid[j][0],h,R,m.E[j].body['commons'],c)})>1: S('blocks with first reports naming two proposals')
                    if m.valid[j][1] and m.E[j].body['change']!=m.E[p].body['change']: bad('a landing with more than its proposal matched',w)
                    S('landings'); S('landings matched',m.valid[j][1])
            # 2 honest evidence that carries has the result its check would have there
            for i,(s1,b1,mk,cur) in J['states'].items():
                for j in cur:
                    if not m.made(j,J['V']):
                        S('carried')
                        if j in W.honest and check_of(W.honest[j],J['V'])[0]!=(m.E[j].body['result']=='pass'): bad('an honest result carried wrongly',w)
                        if j in W.lies: S('lies carried')
                # 3 whatever a ruling changes is marked, and names it
                AA=m.asides(RR,ch); rul=set().union(set(),*AA.values())|{x for x in bits(RR) if m.E[x].kind=='ruling' and m.E[x].body['say']=='waive' and m.E[x].body['target']==p}
                if s1!=b1 and not mk: bad('a state changed without a mark',w)
                if not mk<=rul: bad('a mark names what is not a ruling',w)
                if h is None and m.landed(p,RR,ch) is not None: continue      # judged as it landed, and checked there
                d=m.obligations(p,RR,ch)[i]
                for t,xs in AA.items():
                    if len(xs)==1 and m.E[t].kind=='evidence' and m.E[t].body['ob']==i and s1!='waived' and m.state(d,p,RR,ch,J['V'],set(AA)-{t},False)[0]!=s1 and xs[0] not in mk: bad('a set-aside that mattered is not named',w)
            if J['open']!=J['bare'] and not J['mark']: bad('a decision changed without a mark',w)
            S('decisions marked',J['open']!=J['bare'])
        # 4 counts are the fewest seats that capture
        E,roots=m.graph(R,c); seats=sorted({x for e in E for x in e}|set(roots)|set(c.live.values()),key=repr)
        if len(seats)<=9:
            for _ in range(4):
                X=set(r.sample(seats,r.randint(1,len(seats)))); g=frozenset(r.sample(seats,r.randint(0,1)))
                if m.count(E,roots,X,g)!=capture(E,roots,X,g): bad('a count is not the fewest seats that capture',w)
        # 4b a few seats vouching freely for each other and for anyone count for no more than themselves
        live=[g for g in c.live.values() if 'vouch' in m.grants[g]['acts'] and m.branch(g,R,c) is None]
        if live:
            C=set(r.sample(sorted(live,key=repr),min(len(live),r.randint(1,2)))); everyone=[g for g in m.grants if isinstance(g,tuple) and (g[1]==G or (R>>g[1])&1)]
            for _ in range(8): u=r.choice(sorted(C,key=repr)); W.put(u,'vouch',dict(seat=r.choice(everyone)))
            N=m.on(c); E2,roots2=m.graph(N,c); seen={x for x in roots2 if x not in C}; q=list(seen)
            for u in q:
                for a,b in E2:
                    if a==u and b not in C and b not in seen: seen.add(b); q.append(b)
            held=({x for e in E2 for x in e}|set(roots2))-seen
            S('cross-vouched')
            if m.count(E2,roots2,held)>len(C): bad('seats vouching for each other counted for more than themselves',w)
            R=N; E,roots=E2,roots2
        # 5 every key that has ended or been revoked, colluding, raises nothing: no state, no decision, no path
        gone=BS.ended(m,c,R); quiet=r.random()<.5; W.mute=quiet
        under=lambda g: any(q in gone for q in m.grants[g]['path'])
        if gone:
            S('attacked'); before={x[0]:m.judge(*x) for x in contexts(m,R,c) if len(x)==4}; n0=len(m.E)
            for _ in range(14): W.naughty([g for g in m.grants if under(g)])
            N=m.on(c); S('attacks',sum(e is not None for e in m.E[n0:]))
            if m.graph(N,c)[0]-m.graph(R,c)[0]: bad('an ended key added a path',w)
            for p,J in before.items():
                K=m.judge(p,N,c)
                if K['open'] and not J['open']: bad('an ended key opened a decision',w)
                if any(RANK[K['states'][i][0]]>RANK[v[0]] for i,v in J['states'].items() if i in K['states']): bad('an ended key raised a state',w)
                if set(J['states'])-set(K['states']):
                    bad('an obligation was removed',w)
                    if os.environ.get('DBG'): print('removed',p,m.E[p].body,[(i,J['states'][i][:2]) for i in set(J['states'])-set(K['states'])],[(j,m.E[j].kind,m.E[j].under,m.level(j,R,c),m.level(j,N,c)) for j in bits(N) if m.E[j].kind=='obligation'],'charter',[n for n in c.state if n.startswith(('oblige','lifted'))]); i0=list(set(J['states'])-set(K['states']))[0]
                    print('sources',[(n,x.at) for x in m.path(c) for n,v in x.state.items() if n.startswith('oblige/') and oid(v[1])==i0],[(j,m.E[j].body['target']) for j in bits(N) if m.E[j].kind=='obligation' and oid(m.E[j].body['def'])==i0],'chP',m.line(m.reach[p]).at,m.line(N).at,c.at,[x.at for x in m.path(c)])
            R=N
        # 6 a seat can't erase its own session's fail that another key who could have made it cited
        F=[(j,i,p) for p in bits(R) if m.E[p].kind=='proposal' for i,v in m.judge(p,R,c)['states'].items() if v[0] in('refuted','disputed') for j in v[3] if m.E[j].body['result']=='fail' and not isinstance(m.E[j].under,tuple)]
        if F:
            j,i,p=r.choice(F); seat=m.seat_of(j)
            cited=[k for k in bits(R) if k>j and (m.reach[k]>>j)&1 and m.seat_of(k)!=seat and m.full(k,R,c) and m.could(k,j)]
            if cited and all(m.grants[q]['at'] is None for q in m.grants[m.E[j].under]['path'][1:]):
                S('erasures tried')
                for _ in range(8): W.naughty([g for g in m.grants if m.grants[g]['path'][0]==seat])
                N=m.on(c)
                if m.level(j,N,c)==0: bad('a cited fail was erased',w)
                R=N
        # 7 the charter as last adopted: its live seats, all cooperating, can open something
        S('unfit genesis',not m.fit)
        if m.fit and 'sealed' not in c.state and all(m.branch(g,c.reach if c.up else 0,c) is None for g in c.live.values()):
            K0=c.reach if c.up else 0; ok=False; S('cooperated')
            for a in [g for g in c.live.values() if 'propose' in m.grants[g]['acts']]:
                for nm,v in (('note',('note',1)),('seat/zz',('seat','kzz',('propose','rule'))),('rule/side',('rule',('met',))),('root/zz',('root',)),('oblige/9',('oblige',T))):
                    q=W.put(a,'proposal',dict(commons='charter',change=((nm,c.state.get(nm),v),)),K0,True)
                    if q is None: continue
                    def barred(r_,g):                                          # a none on approve that binds this name forbids g
                        if r_[0] in('all','any'): return any(barred(x,g) for x in r_[1:])
                        if r_[0]=='changes': return inr(nm,r_[1],r_[2]) and barred(r_[3],g)
                        return r_[0]=='none' and r_[1]=='approve' and r_[2]!='subjects' and inr(g[2],*r_[2]) and not ('author' in r_[3] and m.vo(g)==m.vo(a))
                    for g in c.live.values():
                        if not barred(c.state['rule/charter'][1],g): W.put(g,'ruling',dict(target=q,say='approve'),K0|m.reach[q],True)
                        for k in ('review',):
                            if 'evidence/'+k in m.grants[g]['acts']:
                                for d in m.obligations(q,m.reach[q],c).values(): W.evidence(g,q,d,K0|m.reach[q],True)
                    K=K0
                    for e in range(len(m.E)):
                        if m.E[e] is not None and (m.reach[e]>>q)&1: K|=m.reach[e]
                    if m.line(K) is c and m.open(q,K,c): ok=True; break
                if ok: break
            if not ok:
                bad('nobody can change the charter',w)
                if os.environ.get('DBG'): print('rule',c.state['rule/charter'],'live',list(c.live.values()),'roots',m.roots(c),'graph',m.graph(K0,c),'obl',[v for n,v in c.state.items() if n.startswith('oblige/')],'acts',{g[2]:sorted(m.grants[g]['acts']) for g in c.live.values()},'could',m.could_open(c,K0&~(1<<c.at)) if c.up else None); print([(x.at,m.E[x.at].body['change'] if x.up else None,m.could_open(x,x.reach&~(1<<x.at)) if x.up else m.could_open(x,0),sorted(x.roots,key=repr),sorted(x.live.values()),x.sponsors if x.up else None) for x in m.path(c)])
        if stop and fails: break
    return fails
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order
    sc=scenarios(); print('scenarios: %d of %d hold'%(sum(v for _,v in sc),len(sc)),[n for n,v in sc if not v])
    st={}; f=check(Model,int(sys.argv[1]) if len(sys.argv)>1 else 100,int(sys.argv[2]) if len(sys.argv)>2 else 1,st,stop=False); f['worlds']=f.get('worlds',[])[:8]; print(f); print(st)
