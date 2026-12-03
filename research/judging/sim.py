"""Checks what docs/judging.md promises: named scenarios, then random worlds with adversarial keys, against a second,
plain computation of states, counts and rules that shares nothing with the model but its levels and its manifests."""
import functools, importlib.util, itertools, os, random, sys
import model
from model import ALL, D, Ev, G, Model, bits, inr, ob, oid, root_of, UNK, UNKLINE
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
    # ---- draft 7: bare, the blocks below are read bare too (section 4)
    s3=S('s3'); four={'s%d'%i:EVERY for i in range(4)}; SO=ob('main','b','c',kinds=('review',),standing=True); MET=('all',C1,('met',))
    def below(ruling,useless=False):
        """p1 lands, through a waiver of its own standing obligation, or is sunk by a set-aside of its pass; p2, later, in
        that obligation's region. Gives the book, p1's block, p2, its block and the ruling."""
        b=Book(genesis(four,{'charter':C1,'main':MET},[T])); p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); b.say(s1,p1,'approve')
        t=b.evidence(s3,T,'pass',p1,[]); x=None
        if ruling=='waive': x=b.say(s0,p1,'waive',ob=oid(SO))
        if ruling=='set-aside' or useless: b.evidence(s3,SO,'pass',p1,[],kind='review')
        if ruling=='set-aside': x=b.say(s0,t,'set-aside')
        l1=b.land(s0,p1); p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,T,'pass',p2,[]); l2=b.land(s0,p2)
        return b,l1,p2,l2,x
    b,l1,p2,l2,w=below('waive'); J=b.m.judge(p2,b.m.reach[l2]&~(1<<l2),None,1+1); st=J['states'].get(oid(SO))
    ok('A180 a waiver below that carried a standing obligation in: closed, open bare, marked by the waiver',w is not None and b.status(l1)=='matched' and b.m.bstatus(b.R(),'main',b.m.valid[l1][0],b.ch())=='unmatched'
       and not J['open'] and J['bare'] and J['mark']=={w} and st is not None and st[:3]==('unmet',None,{w}))
    ok('A180 its block: unmatched, matched bare, and without the waiver, matched with nothing marked',b.status(l2)=='unmatched' and b.m.bstatus(b.R(),'main',b.m.valid[l2][0],b.ch())=='matched'
       and (lambda b,l1,p2,l2,x: b.status(l2)=='matched' and not b.m.judge(p2,b.m.reach[l2]&~(1<<l2),None,2)['mark'])(*below(None)))
    b,l1,p2,l2,x=below('set-aside'); J=b.m.judge(p2,b.m.reach[l2]&~(1<<l2),None,2); st=J['states'].get(oid(SO))
    ok('A181 a set-aside below that kept a standing obligation out: open, closed bare, marked by the set-aside',x is not None and b.status(l1)=='unmatched' and b.status(l2)=='matched'
       and J['open'] and not J['bare'] and J['mark']=={x} and st is not None and st[:3]==(None,'unmet',{x}))
    b,l1,p2,l2,x=below(None,True); J=b.m.judge(p2,b.m.reach[l2]&~(1<<l2),None,2)
    ok('A184 a waiver below that changed nothing marks nothing',b.status(l2)=='unmatched' and not J['open'] and not J['bare'] and not J['mark'])
    b,l1,p2,l2,x=below('waive',True); J=b.m.judge(p2,b.m.reach[l2]&~(1<<l2),None,2)
    ok('A184 a waiver below whose block is matched bare too marks nothing above it',b.status(l1)=='matched' and b.m.bstatus(b.R(),'main',b.m.valid[l1][0],b.ch())=='matched' and not J['open'] and not J['bare'] and not J['mark'])
    b=Book(genesis(four,{'charter':C1,'main':MET},[T])); p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); b.say(s1,p1,'approve'); b.evidence(s3,T,'pass',p1,[])
    w=b.say(s0,p1,'waive',ob=oid(SO)); l1=b.land(s0,p1); p2=b.propose(s2,[('x',None,1)]); b.say(s1,p2,'approve'); t=b.evidence(s3,T,'pass',p2,[]); x=b.say(s0,t,'set-aside')
    l2=b.land(s0,p2); J=b.m.judge(p2,b.m.reach[l2]&~(1<<l2),None,2)
    ok('A184 a ruling below that the judgment doesn\'t read is not named in its mark',b.m.bstatus(b.R(),'main',b.m.valid[l1][0],b.ch())=='unmatched' and not J['open'] and J['bare'] and J['mark']=={x})
    b=Book(genesis(four,{'charter':C1,'main':MET},[T])); p1=b.propose(s1,[('a',None,1)]); b.say(s1,p1,'approve'); b.evidence(s3,T,'pass',p1,[])
    l1=b.land(s0,p1,change=[('a',None,1),('x',None,1)])
    ok('A180 a block making more than its proposal is unmatched bare too',b.status(l1)=='unmatched' and b.m.judge(p1,b.m.reach[l1]&~(1<<l1),None,1)['bare'] and b.m.bstatus(b.R(),'main',b.m.valid[l1][0],b.ch())=='unmatched')
    # A182: carried out once, bare: q makes p1's change without having seen p1's block; an unrelated block below differs too
    b=Book(genesis(four,{'charter':C1,'main':MET},[T])); p0=b.propose(s2,[('x',None,1)]); b.say(s1,p0,'approve'); t0=b.evidence(s3,T,'pass',p0,[]); x0=b.say(s0,t0,'set-aside'); b.land(s0,p0)
    p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); q=b.propose(s2,[('a',None,1)])
    b.say(s1,p1,'approve'); b.evidence(s3,T,'pass',p1,[]); w=b.say(s0,p1,'waive',ob=oid(SO)); b.say(s1,q,'approve'); b.evidence(s3,T,'pass',q,[]); keep=[j for j in b.all()]
    l1=b.land(s0,p1,seen=keep); J=b.judge(q)
    ok('A182 a proposal carried out only by a block a waiver matched: closed, open bare, marked by the waiver alone; the set-aside of a pass on another proposal, which can\'t reach its T, is no own ruling of it (P154)',b.status(l1)=='matched' and not J['open'] and J['bare'] and J['mark']=={w} and x0 is not None)
    O0=ob('main','',None,kinds=('review',),q='p0')
    b=Book(genesis(four,{'charter':C1,'main':MET},[T])); p0=b.propose(s2,[('x',None,1)],obliges=(O0,)); b.say(s1,p0,'approve'); b.evidence(s3,T,'pass',p0,[]); t0=b.evidence(s3,O0,'pass',p0,[]); x0=b.say(s0,t0,'set-aside'); l0=b.land(s0,p0)
    p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); q=b.propose(s2,[('a',None,1)])
    b.say(s1,p1,'approve'); b.evidence(s3,T,'pass',p1,[]); w=b.say(s0,p1,'waive',ob=oid(SO)); b.say(s1,q,'approve'); b.evidence(s3,T,'pass',q,[]); keep=[j for j in b.all()]
    l1=b.land(s0,p1,seen=keep); J=b.judge(q)
    ok('A182 the same with the unrelated block below differing by a set-aside on its own proposal\'s obligation, which q doesn\'t have: marked by the waiver alone',
       b.status(l0)=='unmatched' and b.m.bstatus(b.R(),'main',b.m.valid[l0][0],b.ch())=='matched' and b.status(l1)=='matched' and not J['open'] and J['bare'] and J['mark']=={w})
    # A183: a proposal landed only through a waiver, its obligation met after: closed as carried out; bare, open where it stands
    b=Book(genesis(four,{'charter':C1,'main':MET},[T])); p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); b.say(s1,p1,'approve'); b.evidence(s3,T,'pass',p1,[])
    w=b.say(s0,p1,'waive',ob=oid(SO)); l1=b.land(s0,p1); J0=b.judge(p1); b.evidence(s3,SO,'pass',p1,[],kind='review',base=G); J=b.judge(p1)
    ok('A183 landed only through a waiver: closed; bare, never carried out and judged where it stands, marked once that differs',b.status(l1)=='matched' and not J0['open'] and not J0['bare'] and not J0['mark']
       and not J['open'] and J['bare'] and J['mark']=={w} and (lambda L,H: {i:v[0] for i,v in J['states'].items()}=={i:v[0] for i,v in L['states'].items()} and {i:v[1] for i,v in J['states'].items()}=={i:v[1] for i,v in H['states'].items()})(b.m.judge(*b.m.landed(p1,b.R(),b.ch())),b.m.judge(p1,b.R(),b.ch(),None,True)))
    # ---- draft 8: bare through the charter, and the marks it showed missing
    RV=ob('charter','',None,kinds=('review',)); C2=('count','approve',ALL,2,()); five={**four}
    def via(change,ruling='waive',main=C2,obliges=()):
        """A charter change that lands only through a waiver of the charter's review, or a set-aside of its fail."""
        b=Book(genesis(four,{'charter':('all',C1,('met',)),'main':main},[RV]+list(obliges))); q=b.propose(s0,change(b.ch().state),X='charter'); b.say(s1,q,'approve'); x=None
        if ruling=='waive': x=b.say(s2,q,'waive',ob=oid(RV))
        elif ruling=='set-aside': b.evidence(s1,RV,'pass',q,[]); f=b.evidence(s3,RV,'fail',q,[]); x=b.say(s2,f,'set-aside')
        elif ruling=='pass': b.evidence(s3,RV,'pass',q,[])
        return b,q,b.land(s0,q,X='charter'),x
    b,q,cb,w=via(lambda st: [('rule/main',st['rule/main'],('rule',C1))]); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); J=b.judge(p); t=b.m.twin(b.ch())
    ok('A198 a charter change in force only through a waiver: not in force bare, so a proposal under its rule is open, closed bare, marked by the waiver',cb is not None and not t.inforce and t.state['rule/main']==('rule',C2)
       and J['open'] and not J['bare'] and J['mark']=={w} and via(lambda st: [('rule/main',st['rule/main'],('rule',C1))],None)[2] is None)
    b,q,cb,x=via(lambda st: [('rule/main',st['rule/main'],('rule',C1))],'set-aside'); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); J=b.judge(p)
    ok('A198 the same through a set-aside of the charter review\'s fail',cb is not None and J['open'] and not J['bare'] and J['mark']=={x})
    b,q,cb,_=via(lambda st: [('rule/main',st['rule/main'],('rule',C1))],'pass'); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); J=b.judge(p)
    ok('A198 and through a pass: in force bare, nothing marked',b.m.twin(b.ch()) is b.ch() and J['open'] and J['bare'] and not J['mark'])
    # A199: one-way obligations name their own rulings
    O=ob('main','b','c',kinds=('review',),standing=True)
    def oneway(w2_on):
        b=Book(genesis(four,{'charter':C1,'main':('all',C1,('met',))},[T])); p1=b.propose(s1,[('a',None,1)],obliges=(O,)); b.say(s1,p1,'approve'); b.evidence(s3,T,'pass',p1,[])
        w=b.say(s0,p1,'waive',ob=oid(O)); b.land(s0,p1); p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,T,'pass',p2,[])
        f=b.evidence(s2,T,'fail',p2,[]); S_=b.say(s0,f,'set-aside'); w2=b.say(s0,p2,'waive',ob=oid(O)) if w2_on else None
        return b,p2,w,S_,w2
    b,p2,w,S_,w2=oneway(True); J=b.judge(p2); st=J['states'][oid(O)]; b0,p0,_,_,_=oneway(False)
    ok('A199 an obligation binding only with rulings, waived for this proposal: its mark and the decision\'s name that waiver',st[:2]==('waived',None) and {w,w2}<=st[2]
       and J['open'] and not J['bare'] and {w,w2,S_}<=J['mark'] and not b0.judge(p0)['open'])
    # A200: carried out bare and not with rulings: bare, it keeps the judgment of the landing its bare statuses give
    Q2=ob('main','',None,kinds=('review',),standing=True,q='all')
    b=Book(genesis(four,{'charter':C1,'main':('all',C1,('met',))},[T])); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); P_=b.evidence(s3,T,'pass',p,[]); S_=b.say(s0,P_,'set-aside'); l=b.land(s0,p)
    q=b.propose(s2,[('b',None,1)],obliges=(Q2,)); b.say(s1,q,'approve'); P2=b.evidence(s3,T,'pass',q,[]); b.evidence(s2,Q2,'pass',q,[]); b.say(s0,P2,'set-aside'); l2=b.land(s0,q)
    J=b.judge(p); Lb=b.m.bare_call(b.m.landed_at,p,b.R(),b.m.twin(b.ch()))
    ok('A200 a landing only bare: bare it landed by its report, whose judgment it keeps, without the obligation of a block above',b.status(l)=='unmatched' and b.m.bstatus(b.R(),'main',b.m.valid[l][0],b.ch())=='matched'
       and b.m.landed_at(p,b.R(),b.ch()) is None and Lb==l and not J['bare'] and (oid(Q2) not in J['states'] or J['states'][oid(Q2)][1] is None) and J['states'][oid(T)][1]=='met')
    # A201: a seat made only through a waiver has no grant bare; A202: one removed only through a waiver stays
    b,q,cb,w=via(lambda st: [('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))]); s4=('seat',cb,'s4'); p=b.propose(s1,[('a',None,1)]); a=b.say(s4,p,'approve'); b.say(s1,p,'approve'); J=b.judge(p); R=b.R(); t=b.m.twin(b.ch())
    ok('A201 a seat set only through a waiver: its approval is full, none bare, and the decision it made is marked by the waiver',cb is not None and b.m.level(a,R,b.ch())==2 and b.m.bare_call(b.m.level,a,R,t)==0
       and J['open'] and not J['bare'] and J['mark']=={w})
    b,q,cb,w=via(lambda st: [('root/s3',('root',),None),('seat/s3',st['seat/s3'],None)]); p=b.propose(s1,[('a',None,1)]); a=b.say(s3,p,'approve'); b.say(s1,p,'approve'); J=b.judge(p); R=b.R(); t=b.m.twin(b.ch())
    ok('A202 a seat removed only through a waiver: live bare, its later approval full bare, and the decision marked by the waiver',cb is not None and b.m.level(a,R,b.ch())<2 and b.m.bare_call(b.m.level,a,R,t)==2
       and S('s3') in t.live.values() and not J['open'] and J['bare'] and J['mark']=={w})
    nr={'s%d'%i:EVERY+('narrow/review',) for i in range(4)}
    b=Book(genesis(nr,{'charter':('all',C1,('met',)),'main':C2},[RV])); q=b.propose(s0,[('rule/main',b.ch().state['rule/main'],('rule',C1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    q3=b.propose(s0,[('root/s3',('root',),None),('seat/s3',b.ch().state['seat/s3'],None)],X='charter'); b.say(s1,q3,'approve'); b.evidence(s2,RV,'pass',q3,[(None,'root/','root0','full'),(None,'seat/','seat0','full')])
    c3=b.land(s0,q3,X='charter'); t=b.m.twin(b.ch())
    ok('A202 a seat removed by a block in force bare, after one that isn\'t, is gone bare too; evidence read only what both lines share',None not in (cb,c3) and t is not b.ch() and t.inforce and S('s3') not in t.live.values() and S('s3') in t.up.live.values())
    # A203: a later change whose change no longer applies bare isn't in force bare, and the first change's waiver marks what follows
    b,q,cb,w=via(lambda st: [('rule/main',st['rule/main'],('rule',C1))]); q2=b.propose(s0,[('rule/main',('rule',C1),('rule',('by','s0','approve')))],X='charter'); b.say(s1,q2,'approve'); b.evidence(s3,RV,'pass',q2,[]); c2=b.land(s0,q2,X='charter')
    p=b.propose(s1,[('a',None,1)]); b.say(s0,p,'approve'); J=b.judge(p); t=b.m.twin(b.ch()); J2=b.m.judge(q2,b.m.reach[c2]&~(1<<c2),b.m.blocks[c2].up)
    ok('A203 a change built on one in force only through a waiver no longer applies bare: closed bare, so not in force bare, and the waiver marks it and what follows',c2 is not None and not t.inforce and t.state['rule/main']==('rule',C2)
       and J2['open'] and not J2['bare'] and J2['mark']=={w} and J['open'] and not J['bare'] and w in J['mark'])
    # A204: two rulings below that cancel in a block's status, bare and not, are each named where it decides a later one
    V=('all',C1,('none','veto',ALL,()),('met',))
    b=Book(genesis(four,{'charter':C1,'main':V},[])); p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); b.say(s1,p1,'approve'); e=b.evidence(s3,SO,'pass',p1,[],kind='review'); x1=b.say(s0,e,'set-aside')
    v=b.say(s2,p1,'veto'); x2=b.say(s0,v,'set-aside'); l1=b.land(s0,p1); p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); v2=b.say(s3,p2,'veto'); x3=b.say(s0,v2,'set-aside'); J=b.judge(p2)
    ok('A204 two rulings below that cancel in a block\'s status: unmatched both ways, and the later decision\'s mark names the set-aside that kept its obligation off',b.status(l1)=='unmatched'
       and b.m.bstatus(b.R(),'main',b.m.valid[l1][0],b.ch())=='unmatched' and J['open'] and not J['bare'] and {x1,x3}<=J['mark'])
    ok('A204 and the veto\'s set-aside there, a set-aside of a ruling on that block\'s proposal, which together with the other changes nothing (P145)',x2 in J['mark'])
    # A204: a set-aside below that sank a block the bare line can't see: found against the line as it is
    b,q,cb,w=via(lambda st: [('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))],main=('all',C1,('met',))); s4=('seat',cb,'s4')
    p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); b.say(s1,p1,'approve'); e=b.evidence(s4,SO,'pass',p1,[],kind='review'); x=b.say(s0,e,'set-aside'); l1=b.land(s4,p1)
    p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); J=b.judge(p2)
    ok('A204 a set-aside that sank a block reported under a seat the bare line lacks: named, with the waiver, in the decision it decides',None not in (cb,l1) and b.status(l1)=='unmatched'
       and J['open'] and not J['bare'] and {w,x}<=J['mark'])
    # ---- draft 9, and draft 10: bare is the same events, each read as made; what read what a charter ruling changed is unknown
    BookR=lambda g,K=globals()['Book']: K(g,recorded(M))                     # keeps its events, for the inert world
    def inert_ok(b):
        """The scenario's world, against the world with every waiver and set-aside inert."""
        st={}; bad=[]; ORACLE.compare(b.m,b.R(),b.ch(),contexts,M,st,bad,0); return not bad
    def via9(change,main=C2,charter=('all',C1,('met',)),seats=four,n=1):
        b=BookR(genesis(seats,{"charter":charter,"main":main},[RV])); q=b.propose(s0,change(b.ch().state),X='charter')
        for u in (s1,s3)[:n]: b.say(u,q,'approve')
        w=b.say(s2,q,'waive',ob=oid(RV))
        return b,b.land(s0,q,X='charter'),w
    def honest(b,change,n=1,ev=True,sl=()):
        q=b.propose(s1,change(b.ch().state),X='charter')
        for u in (s1,s2,s3)[:n]: b.say(u,q,'approve')
        if ev: b.evidence(s3,RV,'pass',q,list(sl))
        return q,b.land(s0,q,X='charter')
    inf=lambda b,c: b.m.inforce(b.m.blocks[c])
    # A215: one waiver lands a note; a later honest change, its review read on the whole charter as it stood, read the note:
    # bare, that review is unknown, so is the change's decision, and the bare line is unknown from it
    b,cb,w=via9(lambda st: [('note',None,('note',1))]); q2,c2=honest(b,lambda st: [('note2',None,('note',2))]); q3,c3=honest(b,lambda st: [('rule/main',st['rule/main'],('rule',C1))])
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); J=b.judge(p); t=b.m.twin(b.ch()); J2=b.m.judge(q2,b.m.reach[c2]&~(1<<c2),b.m.blocks[c2].up)
    ok('A215 one waiver that landed a note: a later honest change, reviewed on the charter as it stood, is unknown in force bare, and so is the bare line from it; a proposal under the rule a later one set is open, unknown bare, marked by the waiver',
       None not in (cb,c2,c3) and inf(b,cb) is False and inf(b,c2) is UNK and inf(b,c3) is UNK and t is UNKLINE and J2['states'][oid(RV)][:2]==('met',UNK) and J2['bare'] is UNK and J2['mark']=={w}
       and J['open'] and J['bare'] is UNK and J['mark']=={w} and b.m.bare_level(p,b.R(),b.ch()) is UNK and inert_ok(b))
    # A228: the same, the later reviews narrowed to what they change: they read nothing the waiver changed, so they are known,
    # the changes are in force bare, and the proposal is open both ways, unmarked
    nr={'s%d'%i:EVERY+('narrow/review',) for i in range(4)}
    b,cb,w=via9(lambda st: [('note',None,('note',1))],seats=nr); q2,c2=honest(b,lambda st: [('note2',None,('note',2))],sl=[(None,'note2','note2\0','full')])
    q3,c3=honest(b,lambda st: [('rule/main',st['rule/main'],('rule',C1))],sl=[(None,'rule/main','rule/main\0','full')])
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); J=b.judge(p); t=b.m.twin(b.ch())
    ok('A228 later changes whose reviews read only what they change, which no ruling touched: known, in force bare, and a proposal under the rule one set is open both ways, unmarked',
       None not in (cb,c2,c3) and inf(b,cb) is False and inf(b,c2) is True and inf(b,c3) is True and 'note' not in t.state and 'note2' in t.state and t.state['rule/main']==('rule',C1)
       and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    b=BookR(genesis(nr,{"charter":('all',C1,('met',)),"main":C2},[RV],more=[('note',('note',1))])); q=b.propose(s0,[('note',('note',1),('note',2))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    q2,c2=honest(b,lambda st: [('note2',None,('note',3))],sl=[(None,'note','note3','names')]); q3,c3=honest(b,lambda st: [('note2',('note',3),('note',4))],sl=[(None,'note','note3','full')])
    ok('A228 a review that read only which names a range holds, where a waiver changed an entry\'s content but not its name: known, in force bare; one that read the entries there: unknown',
       None not in (cb,c2,c3) and inf(b,cb) is False and inf(b,c2) is True and inf(b,c3) is UNK and inert_ok(b))
    # A217: what the ruling let in stays out bare: a waiver that lowered rule/charter, and a later change approved only for the lower rule
    b,cb,w=via9(lambda st: [('rule/charter',st['rule/charter'],('rule',('all',C1,('met',))))],main=C1,charter=('all',C2,('met',)),n=2)
    q2,c2=honest(b,lambda st: [('note',None,('note',1))]); q3,c3=honest(b,lambda st: [('note2',None,('note',2))],2)
    J2=b.m.judge(q2,b.m.reach[c2]&~(1<<c2),b.m.blocks[c2].up)
    J3=b.m.judge(q3,b.m.reach[c3]&~(1<<c3),b.m.blocks[c3].up)
    ok('A217 a waiver that lowered rule/charter: a later change with one approval is not in force bare, closed bare whatever its review would have said, and marked by the waiver; one with two, its review read on the lowered charter, is unknown in force bare',
       None not in (cb,c2,c3) and inf(b,c2) is False and J2['open'] and J2['bare'] is False and w in J2['mark'] and inf(b,c3) is UNK and J3['bare'] is UNK and w in J3['mark']
       and b.m.twin(b.ch()) is UNKLINE and inert_ok(b))
    # A220: two rulings on one landing that cancel: its block is unmatched both ways, and a later decision the same both ways is unmarked
    Oa=ob('main','b','c',kinds=('review',),standing=True); Ob=ob('main','',None,kinds=('review',),standing=True,q='all')
    b=BookR(genesis(four,{'charter':C1,'main':('all',C1,('met',))})); p1=b.propose(s1,[('x',None,3)],obliges=(Oa,Ob)); b.say(s3,p1,'approve'); e=b.evidence(s1,Oa,'pass',p1,[],kind='review')
    x=b.say(s0,e,'set-aside'); w=b.say(s0,p1,'waive',ob=oid(Ob)); l1=b.land(s2,p1); p2=b.propose(s0,[('a',None,3),('c',None,1)]); b.say(s2,p2,'approve'); J=b.judge(p2); bid=b.m.valid[l1][0]
    ok('A220 rulings that cancel: a decision the same with rulings and bare is unmarked, though either ruling alone would decide it, and so is the block both ways unmatched',
       b.status(l1)=='unmatched' and b.m.bstatus(b.R(),'main',bid,b.ch())=='unmatched' and not b.m.block_marks(b.R(),'main',bid,b.ch()) and J['open'] and J['bare'] and not J['mark'] and inert_ok(b))
    # A222: a charter block's maker, bare, is tested as admission tests it: its grant, no cut, no at-block share; its level isn't read
    b,cb,w=via9(lambda st: [('note',None,('note',1))],seats=nr); q2=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q2,'approve'); b.evidence(s3,RV,'pass',q2,[(None,'note2','note2\0','full')])
    y=b.say(s0,q2,'note'); y2=b.m.admit(Ev('ruling',s0,b.m.E[y].seq,b.m.E[y].prev,[j for j in b.all() if j!=y and j!=b.m.E[y].prev],dict(target=q2,say='note2'))); b.last[s0]=y2
    c2=b.land(s0,q2,X='charter',seen=b.all())
    ok('A222 a charter block whose maker branched its chain: valid, its level closing, and in force bare after a block that isn\'t',None not in (cb,y2,c2) and b.m.level(c2,b.m.reach[c2],b.m.blocks[c2])==1
       and inf(b,c2) is True and b.m.twin(b.m.blocks[c2]) is not b.m.blocks[c2] and inert_ok(b))
    # A223: a decision on another commons whose landings differ names the line's marks too, wherever the line differs bare,
    # whether or not the line made the difference: here the landing came before the charter change
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('all',C1,('met',))},[RV,T])); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s3,T,'pass',p,[])
    f=b.evidence(s2,T,'fail',p,[]); xs=b.say(s0,f,'set-aside'); l=b.land(s0,p); q=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    R=b.R(); D_=b.m.landing_marks(p,R,b.ch()); bid=b.m.valid[l][0]
    ok('A223 a main proposal landed only through a set-aside, then a charter change only through a waiver: the landing\'s marks name the set-aside and the line\'s waiver, which its block\'s marks don\'t',
       None not in (cb,l) and b.status(l)=='matched' and b.m.bstatus(R,'main',bid,b.ch())=='unmatched' and {xs,w}<=D_ and w not in b.m.block_marks(R,'main',bid,b.ch()) and inert_ok(b))
    # A224: "a standing obligation that would bind it" is by its region: an obligation a block below lists, which the later proposal lists too, isn't read
    Oz=ob('main','',None,('test',),q='z')
    b=Book(genesis(four,{'charter':C1,'main':('all',C1,('met',))},[T])); p1=b.propose(s1,[('a',None,1)],obliges=(Oz,)); b.say(s1,p1,'approve'); b.evidence(s3,T,'pass',p1,[]); w1=b.say(s0,p1,'waive',ob=oid(Oz)); l1=b.land(s0,p1)
    p2=b.propose(s2,[('b',None,1)],obliges=(Oz,)); b.say(s1,p2,'approve'); b.evidence(s3,T,'pass',p2,[]); b.evidence(s3,Oz,'pass',p2,[]); f=b.evidence(s2,T,'fail',p2,[]); x=b.say(s0,f,'set-aside'); J=b.judge(p2)
    ok('A224 a marked decision reads the blocks below by region: one whose proposal lists only an obligation this one lists too adds no marks',b.status(l1)=='matched' and w1 in b.m.full_marks(b.R(),'main',b.m.valid[l1][0],b.ch())
       and J['open'] and not J['bare'] and x in J['mark'] and w1 not in J['mark'])
    # A227: a commons only a waiver added has no chain bare: its pins stand, but a pin of a commons the bare charter lacks is none
    b=BookR(genesis(nr,{'charter':('all',C1,('met',)),'main':C1},[RV])); q=b.propose(s0,[('commons/side',None,('commons',)),('rule/side',None,('rule',C1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV))
    ch=b.ch(); new=model.apply(ch.state,b.m.E[q].body['change']); cb=b.put(s0,'block',dict(commons='charter',prev=ch.at,change=b.m.E[q].body['change'],root=root_of(new),proposal=q,pins={'main':G,'side':G}))
    ps=b.propose(s1,[('a',None,1)],X='side'); b.say(s1,ps,'approve'); ls=b.land(s0,ps,X='side'); q2,c2=honest(b,lambda st: [('note',None,('note',1))],sl=[(None,'note','note\0','full')]); pz=b.propose(s1,[('b',None,1)],X='side'); b.say(s1,pz,'approve')
    t=b.m.twin(b.ch()); R=b.R(); Jz=b.judge(pz)
    ok('A227 a commons only a waiver added: its block is on the chain with rulings and on none bare, a later block in force bare pins no such commons, and a proposal there is open, closed bare, marked by the waiver',
       None not in (cb,ls,c2) and t is not UNKLINE and t.inforce and 'side' not in t.pins and 'side' in b.ch().pins and b.m.bare_chain(R,'side',b.ch())==([G],True) and b.m.valid[ls][0] in b.m.chain(R,'side',b.ch())[0]
       and Jz['open'] and not Jz['bare'] and Jz['mark']=={w} and inert_ok(b))
    # ---- draft 10: what read what a charter ruling changed is unknown bare, and the ruling is named
    NR=nr; RVF=ob('charter','',None,kinds=('review',),floor=((None,'y','y\0','full'),(None,'rule/','rule0','full')))
    def yb(d=RV,more=()):
        """A waiver lands y=bad on the charter; returns the book, the block and the waiver."""
        b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':C2},[d],more=more)); q1=b.propose(s0,[('y',None,('note','bad'))],X='charter'); b.say(s1,q1,'approve')
        w=b.say(s2,q1,'waive',ob=oid(d)); return b,b.land(s0,q1,X='charter'),w
    def main_p(b): p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); return p,b.judge(p)
    # A229: an honest narrowed fail that read y, then y removed and rule/main lowered: bare the fail is unknown, not moved onto a charter without y
    b,cb,w=yb(); q3=b.propose(s1,[('note',None,('note',1))],X='charter'); b.say(s1,q3,'approve'); f=b.evidence(s3,RV,'fail',q3,[(None,'y','y\0','full')])
    q4,c4=honest(b,lambda st: [('y',('note','bad'),None)]); q5,c5=honest(b,lambda st: [('rule/main',('rule',C2),('rule',C1))]); p,J=main_p(b)
    J5=b.m.judge(q5,b.m.reach[c5]&~(1<<c5),b.m.blocks[c5].up)
    ok('A229 a fail that read what a waiver let in is unknown bare: the change after it is unknown in force bare, and a proposal under its rule is open, unknown bare, marked by the waiver, never closed bare',
       None not in (cb,f,c4,c5) and inf(b,c4) is False and inf(b,c5) is UNK and J5['states'][oid(RV)][:2]==('met',UNK) and J['open'] and J['bare'] is UNK and J['mark']=={w} and inert_ok(b))
    # A230: the mirror: a waiver removed z, a narrowed fail said z must be there, an honest change put it back
    b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':C2},[RV],more=[('z',('note','keep'))])); q1=b.propose(s0,[('z',('note','keep'),None)],X='charter'); b.say(s1,q1,'approve')
    w=b.say(s2,q1,'waive',ob=oid(RV)); cb=b.land(s0,q1,X='charter'); q3=b.propose(s1,[('note',None,('note',1))],X='charter'); b.say(s1,q3,'approve'); f=b.evidence(s3,RV,'fail',q3,[(None,'z','z\0','full')])
    q4,c4=honest(b,lambda st: [('z',None,('note','keep'))]); q5,c5=honest(b,lambda st: [('rule/main',('rule',C2),('rule',C1))],sl=[(None,'rule/main','rule/main\0','full')]); p,J=main_p(b)
    ok('A230 a fail that read what a waiver removed is unknown bare: the change after it is unknown in force bare, and the proposal under its rule is unknown bare, marked by the waiver',
       None not in (cb,f,c4,c5) and inf(b,c4) is False and inf(b,c5) is UNK and J['open'] and J['bare'] is UNK and J['mark']=={w} and inert_ok(b))
    # A231: the same with no grant to narrow, judged by everything: one fail on a charter that held y
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':C2},[RV])); q1=b.propose(s0,[('y',None,('note','bad'))],X='charter'); b.say(s1,q1,'approve'); w=b.say(s2,q1,'waive',ob=oid(RV)); cb=b.land(s0,q1,X='charter')
    q3=b.propose(s1,[('rule/main',('rule',C2),('rule',C1))],X='charter'); b.say(s1,q3,'approve'); f=b.evidence(s3,RV,'fail',q3,[])
    q4,c4=honest(b,lambda st: [('y',('note','bad'),None)]); q5,c5=honest(b,lambda st: [('rule/main',('rule',C2),('rule',C1))]); p,J=main_p(b)
    ok('A231 a fail judged by everything, made on a charter that held what a waiver let in: unknown bare, never re-based onto the bare charter to refute a later change',
       None not in (cb,f,c4,c5) and inf(b,c5) is UNK and J['open'] and J['bare'] is UNK and w in J['mark'] and inert_ok(b))
    # A232: a floor makes every review cover y: a narrowed pass that read y=bad is unknown bare, and a later change no review
    # covers is closed with rulings and unknown bare, never open bare
    b,cb,w=yb(RVF); q3=b.propose(s1,[('rule/main',('rule',C2),('rule',C1))],X='charter'); b.say(s1,q3,'approve'); P=b.evidence(s3,RVF,'pass',q3,[(None,'y','y\0','full'),(None,'rule/','rule0','full')])
    q4=b.propose(s1,[('y',('note','bad'),None)],X='charter'); b.say(s1,q4,'approve'); w4=b.say(s2,q4,'waive',ob=oid(RVF)); c4=b.land(s0,q4,X='charter')
    q5=b.propose(s1,[('rule/main',('rule',C2),('rule',C1))],X='charter'); b.say(s1,q5,'approve'); J5=b.judge(q5)
    ok('A232 a pass that read what a waiver let in is unknown bare: a later change nobody reviewed is closed, unknown bare, marked by both waivers, never shown open bare',
       None not in (cb,P,c4) and J5['states'][oid(RVF)][:2]==('unmet',UNK) and not J5['open'] and J5['bare'] is UNK and {w,w4}<=J5['mark'] and inert_ok(b))
    # A233: that change then lands only through a waiver of its own: unknown in force bare, so the waiver that alone changed
    # the rule is named in every decision under it
    w5=b.say(s2,q5,'waive',ob=oid(RVF)); c5=b.land(s0,q5,X='charter'); J5=b.m.judge(q5,b.m.reach[c5]&~(1<<c5),b.m.blocks[c5].up); p,J=main_p(b)
    ok('A233 a change landed only through a waiver, its review resting on a pass that read what an earlier waiver let in: unknown in force bare, and every decision under the rule it lowered is marked by its waiver',
       c5 is not None and inf(b,c5) is UNK and J5['states'][oid(RVF)][:2]==('waived',UNK) and w5 in J5['mark'] and J['open'] and J['bare'] is UNK and w5 in J['mark'] and w5 in b.m.line_marks(b.ch()) and inert_ok(b))
    # A234: unknown below: a landing whose evidence read the charter after a waiver has an unknown bare status, so its
    # standing obligation binds a later proposal unknown bare, and its own decision's bare side is unknown
    OC=ob('main','',None,kinds=('test',),reads=('charter',)); SOb=ob('main','b','c',kinds=('review',),standing=True,q='b')
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('all',C1,('met',))},[RV])); q=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    p1=b.propose(s1,[('a',None,1)],obliges=(OC,SOb)); b.say(s1,p1,'approve'); e1=b.evidence(s3,OC,'pass',p1,[],heads=(('charter',cb),)); b.evidence(s3,SOb,'pass',p1,[])
    dup=b.propose(s2,[('a',None,1)]); b.say(s1,dup,'approve'); l1=b.land(s0,p1,seen=[j for j in b.all() if j!=dup and b.m.E[j].body.get('target')!=dup])
    p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,SOb,'pass',p2,[]); J2=b.judge(p2); J1=b.judge(p1); bid=b.m.valid[l1][0]; Jd=b.judge(dup)
    ok('A234 a landing whose evidence read the charter after a waiver: its bare status unknown, its standing obligation binding the next proposal unknown bare, and both decisions unknown bare, marked by the waiver',
       None not in (cb,e1,l1) and b.status(l1)=='matched' and b.m.bstatus(b.R(),'main',bid,b.ch()) is UNK and J2['states'][oid(SOb)][:2]==('met',UNK) and J2['open'] and J2['bare'] is UNK and J2['mark']=={w}
       and not J1['open'] and J1['bare'] is UNK and w in J1['mark'] and J1['states'][oid(SOb)][1] is UNK and inert_ok(b))
    ok('A234 a proposal for the same change that hadn\'t seen the landing: carried out with rulings, and whether it was carried out bare is unknown, so it is closed, unknown bare',
       dup is not None and not Jd['open'] and Jd['bare'] is UNK and w in Jd['mark'])
    # A235: Kleene's rules: where what is known decides, the bare result is known though some of it is unknown
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('any',('by','s0','approve'),('all',C1,('met',)))},[RV,OC])); q=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    pa=b.propose(s1,[('a',None,1)]); b.say(s1,pa,'approve'); b.say(s0,pa,'approve'); b.evidence(s3,OC,'pass',pa,[],heads=(('charter',cb),)); Ja=b.judge(pa)
    pb=b.propose(s1,[('b',None,1)]); b.say(s1,pb,'approve'); b.evidence(s3,OC,'pass',pb,[],heads=(('charter',cb),)); Jb=b.judge(pb)
    ok('A235 an unknown state under any[by(s0, approve), ...]: with s0\'s approval open both ways and unmarked; without it, unknown bare and marked by the waiver',
       Ja['states'][oid(OC)][:2]==('met',UNK) and Ja['open'] and Ja['bare'] is True and not Ja['mark'] and Jb['open'] and Jb['bare'] is UNK and Jb['mark']=={w} and inert_ok(b))
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('all',('met',),C2)},[RV,OC])); q=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    pc=b.propose(s1,[('a',None,1)]); b.say(s1,pc,'approve'); b.evidence(s3,OC,'pass',pc,[],heads=(('charter',cb),)); Jc=b.judge(pc)
    ok('A235 all[met, count(approve, 2)] with an unknown state and one approval: closed both ways, unmarked, whatever the state would have been',
       Jc['states'][oid(OC)][:2]==('met',UNK) and not Jc['open'] and Jc['bare'] is False and not Jc['mark'] and inert_ok(b))
    # A236: evidence made on a block of another commons that bare isn't one, reported under a seat only a waiver set
    b2=BookR(genesis(four,{"charter":('all',C1,('met',)),"main":('all',C1,('met',))},[RV,T])); q=b2.propose(s0,[('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))],X='charter'); b2.say(s1,q,'approve'); w=b2.say(s2,q,'waive',ob=oid(RV)); cb=b2.land(s0,q,X='charter'); s4=('seat',cb,'s4')
    pa=b2.propose(s1,[('a',None,1)]); b2.say(s1,pa,'approve'); b2.evidence(s3,T,'pass',pa,[]); la=b2.land(s4,pa)
    pz=b2.propose(s2,[('z',None,1)],base=root_of({})); b2.say(s1,pz,'approve'); e=b2.evidence(s3,T,'pass',pz,[],base=la); J=b2.judge(pz)
    ok('A236 evidence made on a block reported under a seat only a waiver set: unknown bare, since bare that block isn\'t one',None not in (cb,la,e) and b2.m.bstatus(b2.R(),'main',b2.m.valid[la][0],b2.ch())=='unmatched'
       and J['states'][oid(T)][:2]==('unmet',UNK) and not J['open'] and J['bare'] is UNK and J['mark']=={w} and inert_ok(b2))
    # ---- draft 11: unknown is exact; evidence known bare is read on the bare line; half mode never reads it
    def note_world(seats=four,rules=None,obs=(RV,T)):
        b=BookR(genesis(seats,rules or {'charter':('all',C1,('met',)),'main':('met',)},list(obs))); q1=b.propose(s0,[('y',None,('note','bad'))],X='charter'); b.say(s1,q1,'approve')
        w=b.say(s2,q1,'waive',ob=oid(RV)); return b,b.land(s0,q1,X='charter'),w
    # A247: evidence known bare is made on the version its at names on the bare line: an unpinned fail naming the charter
    # head, a block not in force bare, that read nothing of the charter, is made on the proposal's bare version
    b,cb,w=note_world(); p=b.propose(s1,[('a',None,1)]); b.evidence(s2,T,'pass',p,[]); f=b.evidence(s3,T,'fail',p,[],heads=(('charter',cb),),unpinned=True); J=b.judge(p)
    ok('A247 an unpinned fail whose at names a charter head not in force bare, judged by nothing of the charter: known, made on the proposal\'s bare version, so disputed both ways and closed, unmarked',
       None not in (cb,f) and inf(b,cb) is False and not b.m.bare_call(b.m.unknown_ev,f,T) and J['states'][oid(T)][:2]==('disputed','disputed') and not J['open'] and J['bare'] is False and not J['mark'] and inert_ok(b))
    b,cb,w=note_world(NR); q=b.propose(s1,[('a',None,1),('f',None,1)]); b.evidence(s3,T,'fail',q,[(None,'f','f\0','full')]); p=b.propose(s1,[('a',None,1)])
    ps=b.evidence(s2,T,'pass',p,[(None,'a','a\0','full')],heads=(('charter',cb),)); J=b.judge(p)
    ok('A247 a narrowed pass naming that head, contradicted by a fail on another proposal: it still counts where it was made, the proposal\'s version bare too, so met and open both ways, unmarked',
       None not in (cb,ps) and J['states'][oid(T)][:2]==('met','met') and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    # A247: evidence naming, at genesis, a commons only a waiver added: bare that commons doesn't exist, so it is unknown
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('met',)},[RV,T])); q1=b.propose(s0,[('commons/side',None,('commons',))],X='charter'); b.say(s1,q1,'approve'); w=b.say(s2,q1,'waive',ob=oid(RV))
    ch=b.ch(); cb=b.put(s0,'block',dict(commons='charter',prev=ch.at,change=b.m.E[q1].body['change'],root=root_of(model.apply(ch.state,b.m.E[q1].body['change'])),proposal=q1,pins={'main':G,'side':G}))
    p=b.propose(s1,[('a',None,1)]); b.evidence(s2,T,'pass',p,[]); f=b.evidence(s3,T,'fail',p,[],heads=(('side',G),),unpinned=True); J=b.judge(p)
    f0=b.evidence(s3,T,'fail',p,[],heads=(('other',G),),unpinned=True); J0=b.judge(p)
    ok('A247 an unpinned fail naming, at genesis, a commons only a waiver added: unknown bare, since bare there is no such commons; closed, unknown bare, marked by the waiver; one naming a commons that doesn\'t exist either way is known',
       None not in (cb,f,f0) and b.m.bare_call(b.m.unknown_ev,f,T) and not b.m.bare_call(b.m.unknown_ev,f0,T) and J0['states'][oid(T)][:2]==('disputed',UNK) and not J0['open'] and J0['bare'] is UNK and J0['mark']=={w} and inert_ok(b))
    # A248: unknown evidence that can't bear on the version judged leaves the state known: a fail on another proposal, narrowed
    # to an entry this one doesn't share and to what a waiver let in, can't be current here and contradicts no pass here
    def forced(attack,sl):
        b,cb,w=note_world(NR); p=b.propose(s1,[('a',None,1)]); f=b.evidence(s2,T,'fail',p,[]); x=b.say(s0,f,'set-aside'); b.evidence(s1,T,'pass',p,[]); y=None
        if attack: q=b.propose(s3,[('a',None,2)]); y=b.evidence(s3,T,attack,q,sl,heads=(('charter',cb),))
        return b,p,x,y,w
    b,p,x,y,w=forced('fail',[(None,'a','a\0','full'),('charter','y','y\0','full')]); J=b.judge(p)
    ok('A248 a fail on another proposal, narrowed to an entry this one doesn\'t share and to what a waiver let in: unknown, but it can\'t bear here, so the state is known: open, closed bare, marked by the set-aside',
       y is not None and b.m.bare_call(b.m.unknown_ev,y,T) and J['states'][oid(T)][:2]==('met','disputed') and J['open'] and J['bare'] is False and x in J['mark'] and inert_ok(b))
    # A248: where unknown evidence can bear but a known fail is current bare, the state is unknown and not met: no pass silences a fail
    b,p,x,y,w=forced('pass',[('charter','y','y\0','full')]); J=b.judge(p)
    ok('A248 a pass narrowed to what a waiver let in, which could carry here, beside a fail current bare: the state unknown bare but not met, so open, closed bare, marked by the set-aside',
       y is not None and J['states'][oid(T)][:2]==('met',UNK) and J['open'] and J['bare'] is False and x in J['mark'] and inert_ok(b))
    b,cb,w=note_world(NR); k=b.put(s3,'share',dict(acts=EVERY,may=False,max=None,at=None)); p=b.propose(s1,[('a',None,1)]); b.evidence(s1,T,'pass',p,[])
    y=b.evidence(k,T,'pass',p,[('charter','y','y\0','full')],heads=(('charter',cb),)); c2=b.land(s0,None,change=(),X='charter'); b.put(s3,'unshare',dict(of=k,honor={}),seen=[k]); R=b.R(); J=b.judge(p)
    ok('A248 an unknown pass left closing by its share\'s revocation: it could have said fail, and as a fail it would count, so it bears: open, unknown bare, marked by the waiver',
       None not in (cb,y,c2) and b.m.level(y,R)==1 and J['states'][oid(T)][:2]==('met',UNK) and J['open'] and J['bare'] is UNK and w in J['mark'] and inert_ok(b))
    # A249: Q68: evidence on a charter proposal whose change doesn't apply to the bare charter at its base names no version
    # bare, so it is unknown, though its slice reads only a name no ruling touched
    b,cb,w=note_world(NR,{'charter':('all',C1,('met',)),'main':C2},(RV,)); q2=b.propose(s1,[('note2',None,('note',2)),('y',('note','bad'),None)],X='charter')
    e=b.evidence(s3,RV,'pass',q2,[(None,'note2','note2\0','full')]); q3=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q3,'approve'); J3=b.judge(q3)
    ok('A249 a pass on a charter proposal whose change doesn\'t apply bare, narrowed to a name no ruling touched: unknown bare, since its version isn\'t one there; carried to another proposal, it leaves that one open, unknown bare',
       None not in (cb,e) and b.m.bare_call(b.m.unknown_ev,e,RV) and J3['states'][oid(RV)][:2]==('met',UNK) and J3['open'] and J3['bare'] is UNK and w in J3['mark'] and inert_ok(b))
    # A250: Q71: whether a proposal was carried out bare is read first: a block below making its change, whose bare status is
    # unknown, carries out only one that hadn't seen it reported or that a first report names
    OC=ob('main','',None,kinds=('test',),reads=('charter',)); SOb=ob('main','b','c',kinds=('review',),standing=True,q='b')
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('all',C1,('met',))},[RV])); q=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    p1=b.propose(s1,[('a',None,1)],obliges=(OC,)); b.say(s1,p1,'approve'); b.evidence(s3,OC,'pass',p1,[],heads=(('charter',cb),)); l1=b.land(s0,p1)
    late=b.propose(s2,[('a',None,1)],base=root_of({})); b.say(s1,late,'approve'); J=b.judge(late)
    ok('A250 a proposal for the same change made after it saw the block reported, which no first report names: not carried out by a block whose bare status is unknown, so open both ways, unmarked',
       None not in (cb,l1,late) and b.m.bstatus(b.R(),'main',b.m.valid[l1][0],b.ch()) is UNK and J['open'] and J['bare'] is True and not J['mark'])
    # A251: half mode never reads the bare line: a report whose own reach's bare line is unknown is valid there, so a ruling
    # below that carried in a standing obligation is named in its state's mark, found against the line as it is
    O0=ob('main','',None,kinds=('test',),q='own')
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('all',C1,('met',))},[RV])); q=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    q2,c2=honest(b,lambda st: [('note2',None,('note',2))]); p0=b.propose(s1,[('a',None,1)],obliges=(SOb,O0)); b.say(s1,p0,'approve'); w0=b.say(s0,p0,'waive',ob=oid(O0))
    b.evidence(s3,SOb,'pass',p0,[]); l0=b.land(s0,p0); p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); J=b.judge(p2); st=J['states'].get(oid(SOb))
    ok('A251 on a line unknown bare, a waiver that matched a block below and so carried in a standing obligation: named in that obligation\'s mark on the next proposal, found against the line as it is',
       None not in (cb,c2,l0) and inf(b,c2) is UNK and b.status(l0)=='matched' and st is not None and st[:2]==('unmet',UNK) and w0 in st[2] and not J['open'] and J['bare'] is UNK and w0 in J['mark'])
    O3=ob('main','',None,kinds=('review',),q='after'); p3=b.propose(s1,[('d',None,1)],base=root_of({})); b.say(s1,p3,'approve'); l3=b.land(s0,p3); o3=b.put(s0,'obligation',{'target':p3,'def':O3})
    e3=b.evidence(s3,O3,'pass',p3,[],base=G); x3=b.say(s0,e3,'set-aside'); J3=b.judge(p3)
    ok('A251 there a landing is a landing with the line as it is too, so a set-aside only where the proposal now stands would read changes nothing, and is named nowhere',
       None not in (l3,o3,x3) and J3.get('landed',(0,0))[0]==l3 and J3['bare'] is UNK and x3 not in J3['mark'] and w in J3['mark'])
    # A252: the bare line keeps an event closing where a charter block on it reached it: a fail a checkpoint after a waiver
    # reached, its share revoked later, still refutes bare; one whose share was revoked before the checkpoint counts nowhere
    b,cb,w=note_world(); k=b.put(s3,'share',dict(acts=EVERY,may=False,max=None,at=None)); k2=b.put(s2,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p=b.propose(s1,[('a',None,1)]); f=b.evidence(k,T,'fail',p,[]); p2=b.propose(s1,[('b',None,1)]); f2=b.evidence(k2,T,'fail',p2,[]); b.put(s2,'unshare',dict(of=k2,honor={}),seen=[k2])
    c2=b.land(s0,None,change=(),X='charter'); b.put(s3,'unshare',dict(of=k,honor={}),seen=[k]); R=b.R(); J=b.judge(p); J2=b.judge(p2)
    ok('A252 a fail a checkpoint on the bare line reached before its share was revoked stays closing bare, and refutes both ways; one revoked before the checkpoint counts nowhere either way',
       None not in (cb,f,f2,c2) and b.m.twin(b.ch()) is not b.ch() and b.m.level(f,R)==1 and b.m.bare_level(f,R,b.ch())==1 and b.m.bare_level(f2,R,b.ch())==0
       and J['states'][oid(T)][:2]==('refuted','refuted') and J2['states'][oid(T)][:2]==('unmet','unmet') and not J['mark'] and inert_ok(b))
    # A253: a decision landed with rulings and judged where it stands bare names that side's marks: a set-aside of a pass on an
    # obligation added after the landing, which only where it stands reads
    O2=ob('main','',None,kinds=('review',),q='after')
    b=BookR(genesis(four,{'charter':C1,'main':('all',C1,('met',))},[T])); p=b.propose(s1,[('a',None,1)]); b.evidence(s3,T,'pass',p,[]); b.land(s0,None,change=[('c',None,1)])
    f=b.evidence(s2,T,'fail',p,[]); x1=b.say(s0,f,'set-aside'); b.evidence(s3,T,'pass',p,[]); b.say(s1,p,'approve'); l=b.land(s0,p)
    o=b.put(s0,'obligation',{'target':p,'def':O2}); e=b.evidence(s3,O2,'pass',p,[],base=G); x3=b.say(s0,e,'set-aside'); R=b.R(); J=b.judge(p)
    ok('A253 landed with rulings only, and bare open where it stands: the decision names the set-aside that only where it stands reads, beside the one that matched the landing',
       None not in (l,o,e,x3) and b.status(l)=='matched' and b.m.bstatus(R,'main',b.m.valid[l][0],b.ch())=='unmatched' and J.get('landed')==(l,None) and not J['open'] and J['bare'] is True and {x1,x3}<=J['mark'])
    b=BookR(genesis(four,{'charter':C1,'main':('all',C1,('met',))},[T])); p=b.propose(s1,[('a',None,1)]); b.evidence(s3,T,'pass',p,[]); b.land(s0,None,change=[('c',None,1)])
    f=b.evidence(s2,T,'fail',p,[]); x1=b.say(s0,f,'set-aside'); b.evidence(s3,T,'pass',p,[]); b.say(s1,p,'approve'); l=b.land(s0,p)
    n4=b.say(s3,p,'note'); x4=b.say(s0,n4,'set-aside'); R=b.R(); J=b.judge(p)
    ok('A253 the same with a note on p after the landing, set aside: a set-aside of a ruling on the proposal, which only the side judged where it stands names, beside the one that matched the landing',
       None not in (l,n4,x4) and J.get('landed')==(l,None) and not J['open'] and J['bare'] is True and J['mark']=={x1,x4} and inert_ok(b))
    # ---- draft 12: unknown evidence that only contradicts, and which blocks are one bare
    # A259: unknown evidence that could only silence passes current by carrying bears only where leaving out every pass it,
    # and every other such evidence, could silence changes the state
    def silencer(two=False,made=True):
        b,cb,w=note_world(NR); ch=[('a',None,1)]+([('h',None,1)] if two else []); p=b.propose(s1,ch); k2=b.evidence(s2,T,'pass',p,[]) if made else None
        q=b.propose(s3,[('a',None,1),('f',None,1)]); k=b.evidence(s1,T,'pass',q,[(None,'a','a\0','full')]); u=b.evidence(s3,T,'fail',b.propose(s3,[('a',None,1),('g',None,1)]),[(None,'g','g\0','full'),('charter','y','y\0','full')],heads=(('charter',cb),))
        if two:
            q3=b.propose(s3,[('h',None,1),('f',None,1)]); b.evidence(s2,T,'pass',q3,[(None,'h','h\0','full')])
            b.evidence(s3,T,'fail',b.propose(s3,[('h',None,1),('g',None,1)]),[(None,'g','g\0','full'),('charter','y','y\0','full')],heads=(('charter',cb),))
        return b,p,u,w
    b,p,u,w=silencer(); J=b.judge(p)
    ok('A259 a fail on a third proposal, narrowed to an entry this one lacks and to what a waiver let in, that could only silence a pass carried here: another pass made here still meets it, so met and open both ways, unmarked',
       u is not None and b.m.bare_call(b.m.unknown_ev,u,T) and J['states'][oid(T)][:2]==('met','met') and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    b,p,u,w=silencer(made=False); J=b.judge(p)
    ok('A259 without the pass made here, silencing the carried one would change the state: unmet with rulings, unknown bare, marked by the waiver',
       J['states'][oid(T)][:2]==('unmet',UNK) and not J['open'] and J['bare'] is UNK and J['mark']=={w} and inert_ok(b))
    b,p,u,w=silencer(two=True,made=False); J=b.judge(p)
    ok('A259 two such fails, each able to silence one of two carried passes: neither alone changes the state, both together do, so unknown bare, marked by the waiver',
       J['states'][oid(T)][:2]==('unmet',UNK) and not J['open'] and J['bare'] is UNK and J['mark']=={w} and inert_ok(b))
    # A260: Q75: only evidence that would count as a fail can silence a pass: unknown evidence from a voice that could count
    # only as a pass, its only sponsor the author whom the obligation sets apart, bears nowhere here
    T2=ob('main','',None,kinds=('test',),apart=('author',)); NR5={'s%d'%i:EVERY+('narrow/review',) for i in range(4)}
    b,cb,w=note_world(NR5,{'charter':('all',C1,('met',)),'main':('met',)},(RV,T2)); q5=b.propose(s0,[('seat/s5',None,('seat','ks5',EVERY+('narrow/review',)))],X='charter'); b.say(s1,q5,'approve')
    b.evidence(s3,RV,'pass',q5,[(None,'seat/s5','seat/s5\0','full')]); c5=b.land(s0,q5,X='charter'); s5=('seat',c5,'s5')
    p=b.propose(s1,[('a',None,1)]); q=b.propose(s3,[('a',None,1),('f',None,1)]); b.evidence(s2,T2,'pass',q,[(None,'a','a\0','full')])
    u=b.evidence(s5,T2,'fail',b.propose(s3,[('a',None,1),('g',None,1)]),[(None,'g','g\0','full'),('charter','y','y\0','full')],heads=(('charter',cb),)); J=b.judge(p)
    ok('A260 unknown evidence whose voice could count only as a pass, the author set apart: it could never contradict, so the carried pass meets the obligation, open both ways, unmarked',
       None not in (c5,u) and inf(b,c5) is True and b.m.bare_call(b.m.unknown_ev,u,T2) and J['states'][oid(T2)][:2]==('met','met') and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    # A261: a block of another commons is one bare by its id: evidence names a report under a seat only a waiver set, while a
    # concurrent report of the same block by a genesis seat is valid bare; also where a rival halts the chain below it
    def report_of_it(rival=False):
        b=BookR(genesis(four,{"charter":('all',C1,('met',)),"main":('all',C1,('met',))},[RV,T])); q=b.propose(s0,[('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter'); s4=('seat',cb,'s4')
        pa=b.propose(s1,[('a',None,1)]); b.say(s1,pa,'approve'); b.evidence(s3,T,'pass',pa,[]); before=b.all()
        la=b.land(s4,pa,seen=before); la2=b.land(s0,pa,seen=before); rv=b.land(s1,None,change=[('r',None,1)],seen=before) if rival else None
        pz=b.propose(s2,[('z',None,1)],base=root_of({'a':1})); b.say(s1,pz,'approve'); e=b.evidence(s3,T,'pass',pz,[],base=la)
        return b,cb,la,la2,rv,pz,e,w
    b,cb,la,la2,rv,pz,e,w=report_of_it(); J=b.judge(pz); m=b.m
    ok('A261 evidence naming a report under a seat only a waiver set, of a block another report makes valid bare: known, so open both ways, unmarked',
       None not in (cb,la,la2,e) and m.valid[la][0]==m.valid[la2][0] and not m.bare_call(lambda: la in m.valid) and not m.bare_call(m.unknown_ev,e,T) and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    b,cb,la,la2,rv,pz,e,w=report_of_it(True); m=b.m; R=b.R(); bid=m.valid[la][0]
    ok('A261 the same where a rival halts the chain below that block, so it is on no chain either way: known by its valid report',
       None not in (la,la2,rv,e) and bid not in m.chain(R,'main',b.ch())[0] and bid not in m.bare_chain(R,'main',b.ch())[0] and not m.bare_call(m.unknown_ev,e,T) and inert_ok(b))
    # A262: a block on the bare chain because a charter block in force bare pins it, though no report of it is valid bare:
    # evidence naming it is known, as a verdict naming it is (verdicts section 4)
    b,cb,w=note_world(NR,{'charter':('all',C1,('met',)),'main':('met',)},(RV,T)); q9=b.propose(s0,[('seat/s9',None,('seat','ks9',EVERY))],X='charter'); b.say(s1,q9,'approve'); w9=b.say(s2,q9,'waive',ob=oid(RV)); c9=b.land(s0,q9,X='charter'); s9=('seat',c9,'s9')
    b1=b.land(s9,None,change=[('z',None,1)]); b2=b.land(s0,None,change=[('x',None,1)]); q1=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q1,'approve')
    b.evidence(s3,RV,'pass',q1,[(None,'note2','note2\0','full')]); c1=b.land(s0,q1,X='charter'); p=b.propose(s1,[('a',None,1)]); e=b.evidence(s3,T,'pass',p,[],base=b2); m=b.m; R=b.R(); J=b.judge(p)
    ok('A262 evidence naming a block no report of which is valid bare, but which a charter block in force bare pins: on the bare chain, so known, and open both ways, unmarked',
       None not in (c9,b1,b2,c1,e) and inf(b,c1) is True and m.blocks[c1].pins.get('main')==m.valid[b2][0] and not m.bare_call(lambda: b2 in m.valid) and m.valid[b2][0] in m.bare_chain(R,'main',b.ch())[0]
       and not m.bare_call(m.unknown_ev,e,T) and J['states'][oid(T)][:2]==('met','met') and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    # A263: a charter proposal's proposed version is always in doubt: an honest review of one, judged by everything on a base
    # a waiver changed, bears on it, though neither its base nor its proposal is a block of another commons
    b,cb,w=note_world(); q=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q,'approve'); e=b.evidence(s3,RV,'pass',q,[]); J=b.judge(q)
    ok('A263 an honest review of a charter proposal judged by everything, on a base a waiver changed: its proposed version in doubt, it bears, so open, unknown bare, marked by the waiver',
       e is not None and b.m.bare_call(b.m.unknown_ev,e,RV) and None in b.m.bare_call(b.m.doubt,e) and J['states'][oid(RV)][:2]==('met',UNK) and J['open'] and J['bare'] is UNK and J['mark']=={w} and inert_ok(b))
    # ---- draft 13: an obligation's own rulings on the bare line, what a proposed version in doubt holds, and own reach
    # A267: s9 exists only through waiver w9. On main, p is met only by k, a pass on q carried to p; s9's fail f2 on q
    # doesn't carry to p but contradicts k. x1 sets k aside, x2 sets f2 aside. With the line as it is, both out at once
    # leave f2 silencing k, so the state is the same; on the bare line s9 has no seat, and with them in force k is aside
    b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':('met',)},[RV,T])); q9=b.propose(s0,[('seat/s9',None,('seat','ks9',EVERY))],X='charter'); b.say(s1,q9,'approve'); w9=b.say(s2,q9,'waive',ob=oid(RV)); c9=b.land(s0,q9,X='charter'); s9=('seat',c9,'s9')
    p=b.propose(s1,[('a',None,1)]); q=b.propose(s3,[('a',None,1),('f',None,1)]); k=b.evidence(s1,T,'pass',q,[(None,'a','a\0','full')]); f2=b.evidence(s9,T,'fail',q,[(None,'a','a\0','full'),(None,'f','f\0','full')])
    x1=b.say(s0,k,'set-aside'); x2=b.say(s0,f2,'set-aside'); J=b.judge(p); a_=b.m.judge1(p,b.R(),b.ch(),None,False,())['states'][oid(T)]
    ok('A267 an obligation\'s own set-asides, of evidence on another proposal, that change its state only on the bare line: closed, open bare, each named with the waiver, though with the line as it is the two together change nothing',
       None not in (c9,k,f2,x1,x2) and a_[:2]==('unmet','unmet') and J['states'][oid(T)][:2]==('unmet','met') and not J['open'] and J['bare'] is True and J['mark']=={w9,x1,x2} and inert_ok(b))
    # A269: a proposed version in doubt is its base in doubt with its change made: a fail judged by everything on a junk
    # charter proposal that adds note3, after a waiver, can be made on or carry to no version that lacks note3
    b,cb,w=note_world(NR,{'charter':('all',C1,('met',)),'main':('met',)},(RV,)); q1=b.propose(s3,[('note3',None,('note',3))],X='charter'); u=b.evidence(s3,RV,'fail',q1,[])
    q2=b.propose(s1,[('note4',None,('note',4))],X='charter'); b.say(s1,q2,'approve'); e2=b.evidence(s2,RV,'pass',q2,[(None,'note4','note4\0','full')]); J=b.judge(q2)
    ok('A269 a fail judged by everything on a charter proposal adding note3, after a waiver: unknown bare, but its proposed version holds note3 in every world and this one\'s lacks it, so it bears nowhere: open both ways, unmarked',
       None not in (u,e2) and b.m.bare_call(b.m.unknown_ev,u,RV) and not b.m.bare_call(b.m.unknown_ev,e2,RV) and J['states'][oid(RV)][:2]==('met','met') and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    c2=b.land(s0,q2,X='charter'); p=b.propose(s1,[('a',None,1)]); J=b.judge(p)
    ok('A269 that honest change, landed, is in force bare, so the bare line stays known after it: a proposal on main is open both ways, unmarked',
       c2 is not None and inf(b,c2) is True and b.m.twin(b.ch()) is not UNKLINE and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    b=BookR(genesis(four,{"charter":('all',C1,('met',)),"main":('all',C1,('met',))},[RV,T])); q=b.propose(s0,[('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter'); s4=('seat',cb,'s4')
    pa=b.propose(s1,[('a',None,1)]); b.say(s1,pa,'approve'); b.evidence(s3,T,'pass',pa,[]); la=b.land(s4,pa)
    q1=b.propose(s3,[('f',None,1)],base=root_of({'a':1})); u=b.evidence(s3,T,'fail',q1,[],base=la); p=b.propose(s1,[('z',None,1)],base=root_of({})); b.say(s1,p,'approve'); b.evidence(s2,T,'pass',p,[],base=G); J=b.judge(p)
    ok('A269 the same on main: a fail on a proposal setting f, based on a block bare isn\'t one, can\'t bear on a proposal on genesis that lacks f: met and open both ways, unmarked',
       None not in (cb,la,u) and b.m.bare_call(b.m.unknown_ev,u,T) and J['states'][oid(T)][:2]==('met','met') and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    q=b.propose(s3,[('a',None,1),('h',None,1)],base=root_of({})); k=b.evidence(s1,T,'pass',q,[(None,'a','g','full')],base=G); p2=b.propose(s1,[('a',None,1),('m',None,1)],base=root_of({})); b.say(s1,p2,'approve'); J=b.judge(p2)
    ok('A269 and silencing: a pass carried here, narrowed to a range holding f, can be silenced by no fail whose proposed version sets f, either way round: met and open both ways, unmarked',
       None not in (k,p2) and J['states'][oid(T)][:2]==('met','met') and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    # A270: a block is one bare by what is in the evidence's own reach: a report of it valid bare, made after the evidence,
    # doesn't make it one (formats section 8)
    b=BookR(genesis(four,{"charter":('all',C1,('met',)),"main":('all',C1,('met',))},[RV,T])); q=b.propose(s0,[('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter'); s4=('seat',cb,'s4')
    pa=b.propose(s1,[('a',None,1)]); b.say(s1,pa,'approve'); b.evidence(s3,T,'pass',pa,[]); before=b.all(); la=b.land(s4,pa,seen=before)
    pz=b.propose(s2,[('z',None,1)],base=root_of({'a':1})); b.say(s1,pz,'approve'); e=b.evidence(s3,T,'pass',pz,[],base=la); la2=b.land(s0,pa,seen=before); m=b.m; J=b.judge(pz)
    ok('A270 evidence naming a report under a seat only a waiver set, of a block whose only report valid bare is made after the evidence: not one bare in its own reach, so unknown, open, unknown bare, marked by the waiver',
       None not in (cb,la,e,la2) and m.valid[la][0]==m.valid[la2][0] and not (m.reach[e]>>la2)&1 and m.bare_call(lambda: la2 in m.valid) and m.bare_call(m.unknown_ev,e,T) and J['open'] and J['bare'] is UNK and J['mark']=={w} and inert_ok(b))
    # ---- draft 14: every own ruling put back, and where binding is unsure
    # A272: A267 on a standing obligation SOb that binds p bare only through a block below whose bare status is unknown
    # (A234): bare, whether it binds is unknown, but as if it binds its state differs with its own rulings put back
    OC=ob('main','',None,kinds=('test',),reads=('charter',)); SOb=ob('main','a','b',kinds=('test',),standing=True,q='a')
    b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':('met',)},[RV])); q9=b.propose(s0,[('seat/s9',None,('seat','ks9',EVERY))],X='charter'); b.say(s1,q9,'approve'); w9=b.say(s2,q9,'waive',ob=oid(RV)); c9=b.land(s0,q9,X='charter'); s9=('seat',c9,'s9')
    p1=b.propose(s1,[('z',None,1)],obliges=(OC,SOb)); b.evidence(s3,OC,'pass',p1,[],heads=(('charter',c9),)); b.evidence(s3,SOb,'pass',p1,[]); l1=b.land(s0,p1)
    p=b.propose(s1,[('a',None,1)]); q=b.propose(s3,[('a',None,1),('f',None,1)]); k=b.evidence(s1,SOb,'pass',q,[(None,'a','a\0','full')]); f2=b.evidence(s9,SOb,'fail',q,[(None,'a','a\0','full'),(None,'f','f\0','full')])
    x1=b.say(s0,k,'set-aside'); x2=b.say(s0,f2,'set-aside'); J=b.judge(p); m=b.m; R=b.R()
    ok('A272 an obligation that binds bare only through a block of unknown bare status, its own set-asides changing its state only on the bare line: closed, unknown bare, each named with the waiver, since its state as if it binds differs with them put back',
       None not in (c9,l1,k,f2,x1,x2) and m.bstatus(R,'main',m.valid[l1][0],b.ch()) is UNK and oid(SOb) in m.bare_call(m.unsure,p,R,m.twin(b.ch()),None)
       and J['states'][oid(SOb)][:3]==('unmet',UNK,{w9,x1,x2}) and not J['open'] and J['bare'] is UNK and J['mark']=={w9,x1,x2} and inert_ok(b))
    b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':('met',)},[RV])); q9=b.propose(s0,[('seat/s9',None,('seat','ks9',EVERY))],X='charter'); b.say(s1,q9,'approve'); w9=b.say(s2,q9,'waive',ob=oid(RV)); c9=b.land(s0,q9,X='charter')
    p1=b.propose(s1,[('z',None,1)],obliges=(OC,SOb)); b.evidence(s3,OC,'pass',p1,[],heads=(('charter',c9),)); b.evidence(s3,SOb,'pass',p1,[]); l1=b.land(s0,p1)
    p=b.propose(s1,[('a',None,1)]); k=b.evidence(s1,SOb,'pass',p,[]); q=b.propose(s3,[('a',None,1),('f',None,1)]); f=b.evidence(s3,SOb,'fail',q,[(None,'f','f\0','full')]); x=b.say(s0,f,'set-aside'); J=b.judge(p)
    ok('A272 the same obligation with a set-aside of a fail on another proposal that can\'t reach p, a pass made on p meeting it: open, unknown bare, the state and the decision marked by the waiver alone; the set-aside is no own ruling of that state (P154)',
       None not in (l1,k,f,x) and J['states'][oid(SOb)][:3]==('met',UNK,{w9}) and J['open'] and J['bare'] is UNK and J['mark']=={w9} and inert_ok(b))
    f3=b.evidence(s3,SOb,'fail',p,[],kind='review'); x3=b.say(s0,f3,'set-aside'); J=b.judge(p)
    ok('A272 and a set-aside of a fail on p of a kind the obligation doesn\'t count: an own ruling of that state, though put back it changes nothing as if it binds, so the state is marked by the waiver alone and the decision names the set-aside too (P145, P154)',
       None not in (f3,x3) and J['states'][oid(SOb)][:3]==('met',UNK,{w9}) and J['open'] and J['bare'] is UNK and J['mark']=={w9,x3} and inert_ok(b))
    # A273: put back as it applies with rulings, whoever made it: A267 with the pass's set-aside x1 made by s9, a seat only
    # the waiver set, which bare can't rule; and a set-aside of evidence unknown bare, put back, makes nothing unknown
    b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':('met',)},[RV,T])); q9=b.propose(s0,[('seat/s9',None,('seat','ks9',EVERY))],X='charter'); b.say(s1,q9,'approve'); w9=b.say(s2,q9,'waive',ob=oid(RV)); c9=b.land(s0,q9,X='charter'); s9=('seat',c9,'s9')
    p=b.propose(s1,[('a',None,1)]); q=b.propose(s3,[('a',None,1),('f',None,1)]); k=b.evidence(s1,T,'pass',q,[(None,'a','a\0','full')]); f2=b.evidence(s9,T,'fail',q,[(None,'a','a\0','full'),(None,'f','f\0','full')])
    x1=b.say(s9,k,'set-aside'); x2=b.say(s0,f2,'set-aside'); J=b.judge(p); m=b.m
    ok('A273 a set-aside by a seat only a waiver set, of a pass carried here, beside A267\'s: put back on the bare line as it applies with rulings, so closed, open bare, both set-asides named with the waiver',
       None not in (c9,k,f2,x1,x2) and m.level(x1,b.R(),b.ch())==2 and m.bare_level(x1,b.R(),b.ch())==0 and J['states'][oid(T)][:3]==('unmet','met',{w9,x1,x2}) and not J['open'] and J['bare'] is True and J['mark']=={w9,x1,x2} and inert_ok(b))
    b,cb,w=note_world(NR,{'charter':('all',C1,('met',)),'main':('met',)},(RV,OC)); p=b.propose(s1,[('a',None,1)]); q=b.propose(s3,[('a',None,1),('f',None,1)])
    k=b.evidence(s1,OC,'pass',q,[(None,'a','a\0','full')]); f2=b.evidence(s2,OC,'fail',q,[(None,'a','a\0','full'),(None,'f','f\0','full'),('charter','',None,'full')],heads=(('charter',cb),))
    x1=b.say(s0,k,'set-aside'); x2=b.say(s0,f2,'set-aside'); J=b.judge(p); m=b.m; a_=m.judge1(p,b.R(),b.ch(),None,False,())['states'][oid(OC)]
    ok('A273 the same with the silencing fail unknown bare, having read the charter a waiver changed: bare, it could silence the pass, so unknown; put back, its set-aside leaves it counting for nothing and unknown nowhere, so unmet, and both set-asides are named with the waiver',
       None not in (k,f2,x1,x2) and m.bare_call(m.unknown_ev,f2,OC) and a_[:2]==('unmet','unmet') and J['states'][oid(OC)][:2]==('unmet',UNK) and not J['open'] and J['bare'] is UNK and J['mark']=={w,x1,x2} and inert_ok(b))
    b,cb,w=note_world(NR,{'charter':('all',C1,('met',)),'main':('met',)},(RV,OC)); p=b.propose(s1,[('a',None,1)]); k=b.evidence(s1,OC,'pass',p,[(None,'a','a\0','full')]); f3=b.evidence(s2,OC,'fail',p,[(None,'a','a\0','full')])
    u=b.evidence(s3,OC,'fail',p,[],heads=(('charter',cb),)); x=b.say(s0,u,'set-aside'); J=b.judge(p); m=b.m; a_=m.judge1(p,b.R(),b.ch(),None,False,())['states'][oid(OC)]
    ok('A273 a set-aside of a fail unknown bare that bears here, beside a known fail and pass: unknown bare, known not met; put back it bears nowhere, so disputed, known, which differs, and the state names it with the waiver; the decision is closed both ways',
       None not in (k,f3,u,x) and m.bare_call(m.unknown_ev,u,OC) and a_[:2]==('disputed','disputed') and J['states'][oid(OC)][:3]==('disputed',UNK,{w,x}) and not J['open'] and J['bare'] is False and not J['mark'] and inert_ok(b))
    # A274: kept coarse (P138). A fail judged by everything on a charter proposal after a waiver, stale with rulings once an
    # honest change lands: bare its charter is in doubt and matches the later one, so it still bears, and the five worlds differ
    b,cb,w=note_world(NR,{'charter':('all',C1,('met',)),'main':('met',)},(RV,)); q2=b.propose(s1,[('note4',None,('note',4))],X='charter'); b.say(s1,q2,'approve'); u=b.evidence(s3,RV,'fail',q2,[])
    q5=b.propose(s1,[('note5',None,('note',5))],X='charter'); b.say(s1,q5,'approve'); b.evidence(s2,RV,'pass',q5,[(None,'note5','note5\0','full')]); c5=b.land(s0,q5,X='charter')
    e2=b.evidence(s2,RV,'pass',q2,[(None,'note4','note4\0','full')]); J=b.judge(q2); m=b.m; R=b.R(); Ws=ORACLE.worlds(m,M,inert=True)
    ok('A274 a fail judged by everything on a charter proposal after a waiver, stale with rulings after an honest change in force bare: its charter in doubt could be that change\'s, so it bears bare: open, unknown bare, marked by the waiver, and the inert worlds disagree',
       None not in (u,c5,e2) and inf(b,c5) is True and m.bare_call(m.unknown_ev,u,RV) and not m.bare_call(m.unknown_ev,e2,RV) and J['states'][oid(RV)][:2]==('met',UNK) and J['open'] and J['bare'] is UNK and J['mark']=={w}
       and len({x.judge(q2,R,x.line(R))['open'] for x in Ws})==2 and inert_ok(b))
    b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':('met',)},[RV,OC])); q=b.propose(s0,[('y',None,('note','bad'))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    q1=b.propose(s3,[('a',None,1),('j',None,1)]); u=b.evidence(s3,OC,'fail',q1,[(None,'a','a\0','full'),('charter','',None,'full')],heads=(('charter',cb),))
    q5=b.propose(s1,[('note5',None,('note',5))],X='charter'); b.say(s1,q5,'approve'); b.evidence(s2,RV,'pass',q5,[(None,'note5','note5\0','full')]); c5=b.land(s0,q5,X='charter')
    p=b.propose(s1,[('a',None,1)]); e=b.evidence(s2,OC,'pass',p,[(None,'a','a\0','full'),('charter','note5','note5\0','full')],heads=(('charter',c5),)); J=b.judge(p); m=b.m
    ok('A274 the same on main: a fail on another proposal, narrowed to a and to the whole charter after a waiver, stale with rulings for a proposal whose honest pass read the later charter: the charter in doubt matches it, so the fail bears: open, unknown bare, marked by the waiver',
       None not in (u,c5,e) and inf(b,c5) is True and m.bare_call(m.unknown_ev,u,OC) and not m.bare_call(m.unknown_ev,e,OC) and m.bare_call(m.doubt,u)=={'charter'} and J['states'][oid(OC)][:2]==('met',UNK) and J['open'] and J['bare'] is UNK and J['mark']=={w} and inert_ok(b))
    # A277: what a proposed version in doubt fixes, read by a names slice. After a waiver, a fail on a junk charter
    # proposal adding note3, narrowed to one names slice of the whole proposed version: it can match no version that
    # lacks note3, and can match one that holds it with other content
    def a277(q2change):
        b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':('met',)},[RV])); q=b.propose(s0,[('y',None,('note','bad'))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter')
        q1=b.propose(s3,[('note3',None,('note',3))],X='charter'); u=b.evidence(s3,RV,'fail',q1,[(None,'',None,'names')])
        q2=b.propose(s1,q2change,X='charter'); b.say(s1,q2,'approve'); b.evidence(s2,RV,'pass',q2,[(None,q2change[0][0],q2change[0][0]+'\0','full')]); return b,q2,u,w
    b,q2,u,w=a277([('note4',None,('note',4))]); J=b.judge(q2)
    ok('A277 a fail by one names slice on a charter proposal adding note3, after a waiver: it bears on no version lacking note3, so a proposal adding note4 is open both ways, unmarked',
       u is not None and b.m.bare_call(b.m.unknown_ev,u,RV) and J['states'][oid(RV)][:2]==('met','met') and J['open'] and J['bare'] is True and not J['mark'] and inert_ok(b))
    b,q2,u,w=a277([('note3',None,('note',33))]); J=b.judge(q2)
    ok('A277 the same against a proposal adding note3 with other content: by names it holds what the fail\'s version fixes, so the fail bears: unknown bare, marked by the waiver',
       u is not None and J['states'][oid(RV)][1] is UNK and J['bare'] is UNK and J['mark']=={w} and inert_ok(b))
    # ---- draft 15: rulings that cancel in what a differing decision reads, and the port's mutants
    # A282: rulings that cancel in the decision of a charter block in force bare. q sets rule/main from count(approve, 2)
    # to met under any[met, none(veto)]; a review pass and a veto, each set aside: open both ways, so in force bare, its
    # own judgment unmarked. A main proposal differs by its own waiver; the veto's set-aside alone inert keeps q out
    C2=('count','approve',ALL,2,())
    b=BookR(genesis(NR,{'charter':('any',('met',),('none','veto',ALL,())),'main':C2},[RV,T])); q=b.propose(s0,[('rule/main',b.ch().state['rule/main'],('rule',('met',)))],X='charter')
    k1=b.evidence(s1,RV,'pass',q,[(None,'rule/main','rule/main\0','full')]); V=b.say(s3,q,'veto'); y=b.say(s0,k1,'set-aside'); x=b.say(s0,V,'set-aside'); cq=b.land(s0,q,X='charter')
    p=b.propose(s1,[('a',None,1)]); w=b.say(s2,p,'waive',ob=oid(T)); J=b.judge(p); Jq=b.m.judge(q,b.m.blocks[cq].reach&~(1<<cq),b.m.blocks[cq].up)
    ok('A282 two set-asides that cancel in the decision of a charter block in force bare, beside a main decision that differs by its own waiver: open, closed bare, and the decision names both with the waiver, though the block\'s own judgment names nothing',
       None not in (k1,V,y,x,cq,w) and inf(b,cq) is True and Jq['open'] and Jq['bare'] is True and not Jq['mark'] and J['states'][oid(T)][:2]==('waived','unmet') and J['open'] and J['bare'] is False and J['mark']=={w,x,y} and inert_ok(b))
    # A283: a waiver put back waives whatever the evidence (P136): an obligation SO binds bare only, its block matched
    # only bare (its pass set aside), and evidence unknown bare on SO bears on p2; p2's own waiver of SO, put back, makes
    # it waived where bare it is unknown, so it is named. Weighed after the unknowns, it would change nothing
    SO=ob('main','b','c',kinds=('test',),standing=True,reads=('charter',)); MET=('all',C1,('met',))
    def a283(waive):
        b=BookR(genesis(four,{'charter':MET,'main':MET},[RV,T])); p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); b.say(s1,p1,'approve'); P=b.evidence(s3,T,'pass',p1,[])
        b.evidence(s2,SO,'pass',p1,[],heads=(('charter',G),)); x=b.say(s0,P,'set-aside'); l=b.land(s0,p1)
        q1=b.propose(s0,[('y',None,('note','bad'))],X='charter'); b.say(s1,q1,'approve'); w=b.say(s2,q1,'waive',ob=oid(RV)); cb=b.land(s0,q1,X='charter')
        p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,T,'pass',p2,[]); u=b.evidence(s3,SO,'fail',p2,[],heads=(('charter',cb),))
        w2=b.say(s0,p2,'waive',ob=oid(SO)) if waive else None
        return b,p2,l,u,x,w,w2
    b,p2,l,u,x,w,w2=a283(True); J=b.judge(p2)
    ok('A283 an obligation bound bare only, waived for the proposal, with evidence unknown bare that bears on it: unknown bare, and put back the waiver waives whatever the evidence, so it is named beside the set-aside and the waiver on the charter',
       None not in (l,u,x,w,w2) and b.status(l)=='unmatched' and b.m.bare_call(b.m.unknown_ev,u,SO) and J['states'][oid(SO)][:3]==(None,UNK,{w,x,w2}) and J['open'] and J['bare'] is UNK and J['mark']=={w,x,w2} and inert_ok(b))
    b,p2,l,u,x,w,w2=a283(False); J=b.judge(p2)
    ok('A283 the same without the waiver: unknown bare, marked by the set-aside and the waiver on the charter alone',
       None not in (l,u,x,w) and J['states'][oid(SO)][:3]==(None,UNK,{w,x}) and J['open'] and J['bare'] is UNK and J['mark']=={w,x} and inert_ok(b))
    # A284: unknown and known not met are one value in the put-back (two unknowns don't differ): A273's third world with
    # the set-aside on a second known fail, which put back leaves the state unknown and known not met, as it is bare
    def a284(target):
        b,cb,w=note_world(NR,{'charter':('all',C1,('met',)),'main':('met',)},(RV,OC)); p=b.propose(s1,[('a',None,1)]); b.evidence(s1,OC,'pass',p,[(None,'a','a\0','full')])
        b.evidence(s2,OC,'fail',p,[(None,'a','a\0','full')]); f4=b.evidence(s0,OC,'fail',p,[(None,'a','a\0','full')]); u=b.evidence(s3,OC,'fail',p,[],heads=(('charter',cb),))
        x=b.say(s1,f4 if target=='f4' else u,'set-aside'); return b,p,w,x
    b,p,w,x=a284('f4'); J=b.judge(p)
    ok('A284 a set-aside of a second known fail beside unknown evidence that bears: bare unknown and known not met, and put back the same, so the set-aside is named nowhere; the state is marked by the waiver, the decision closed both ways',
       x is not None and J['states'][oid(OC)][:3]==('disputed',UNK,{w}) and not J['open'] and J['bare'] is False and not J['mark'] and inert_ok(b))
    b,p,w,x=a284('u'); J=b.judge(p)
    ok('A284 the same with the set-aside on the unknown evidence: put back the state is disputed, known, so the set-aside is named (A273)',
       x is not None and J['states'][oid(OC)][:3]==('disputed',UNK,{w,x}) and not J['open'] and J['bare'] is False and not J['mark'] and inert_ok(b))
    # A285: the put-back on a line that doesn't differ bare. A standing obligation O binds bare only, its block unmatched
    # only through a set-aside of its pass; the proposal's own waiver of O, put back, makes it waived where bare it is unmet
    O=ob('main','b','c',kinds=('review',),standing=True)
    def a285(waive):
        b=BookR(genesis(four,{'charter':C1,'main':MET},[T])); p1=b.propose(s1,[('a',None,1)],obliges=(O,)); b.say(s1,p1,'approve'); P=b.evidence(s3,T,'pass',p1,[])
        b.evidence(s2,O,'pass',p1,[]); x=b.say(s0,P,'set-aside'); l=b.land(s0,p1)
        p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,T,'pass',p2,[]); w=b.say(s0,p2,'waive',ob=oid(O)) if waive else None
        return b,p2,l,x,w
    b,p2,l,x,w=a285(True); J=b.judge(p2)
    ok('A285 an obligation bound bare only through a block unmatched only by a set-aside, on a line that doesn\'t differ bare, waived for the proposal: open, closed bare, unmet bare, and put back the waiver waives, so it is named beside the set-aside',
       None not in (l,x,w) and b.m.twin(b.ch()) is b.ch() and b.status(l)=='unmatched' and J['states'][oid(O)][:3]==(None,'unmet',{x,w}) and J['open'] and J['bare'] is False and J['mark']=={x,w} and inert_ok(b))
    b,p2,l,x,w=a285(False); J=b.judge(p2)
    ok('A285 the same without the waiver: marked by the set-aside alone',
       None not in (l,x) and J['states'][oid(O)][:3]==(None,'unmet',{x}) and J['open'] and J['bare'] is False and J['mark']=={x} and inert_ok(b))
    # A289: a landing whose bare side is unknown names the own rulings of a charter block in force bare that lands after
    # it, as it names the line's marks. Under any[met, none(veto)], a vetoed note lands through a waiver; on main a pass
    # and a fail that read it, the fail set aside, lands: matched, of unknown bare status. Then A282's charter change
    CH=('any',('met',),('none','veto',ALL,()))
    b=BookR(genesis(NR,{'charter':CH,'main':('met',)},[RV,OC])); q1=b.propose(s0,[('y',None,('note','bad'))],X='charter'); b.say(s3,q1,'veto'); w=b.say(s2,q1,'waive',ob=oid(RV)); cb=b.land(s0,q1,X='charter')
    p=b.propose(s1,[('a',None,1)]); b.evidence(s1,OC,'pass',p,[(None,'a','a\0','full')]); u=b.evidence(s3,OC,'fail',p,[],heads=(('charter',cb),)); x2=b.say(s0,u,'set-aside'); l=b.land(s0,p)
    q=b.propose(s0,[('n2',None,('note',2))],X='charter'); k1=b.evidence(s1,RV,'pass',q,[(None,'n2','n2\0','full')]); V=b.say(s3,q,'veto'); y=b.say(s0,k1,'set-aside'); x=b.say(s0,V,'set-aside'); cq=b.land(s0,q,X='charter')
    m=b.m; R=b.R(); J=b.judge(p)
    ok('A289 a landing matched, of unknown bare status, then a charter change in force bare whose two set-asides cancel: closed, unknown bare, and the decision names both beside the waiver and the fail\'s set-aside',
       None not in (cb,u,x2,l,cq) and b.status(l)=='matched' and m.bstatus(R,'main',m.valid[l][0],b.ch()) is UNK and inf(b,cq) is True and not J['open'] and J['bare'] is UNK and J['mark']=={w,x2,x,y} and inert_ok(b))
    # ---- draft 16
    # A290: two own rulings that cancel inside one state, beside a decision that differs for another reason. p sets a=1,
    # with its own obligation O, which a waiver w waives. On T: a pass k1 on p, set aside by x; a pass c on q, narrowed to
    # a, carries to p; a fail f on r, narrowed to c, can't bear on p but contradicts c and silences it; y sets f aside.
    # T is met with x and y (c carries) and with neither (k1 is made on p's version), unmet with y alone inert
    O=ob('main','',None,kinds=('review',))
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('met',)},[RV,T]))
    p=b.propose(s1,[('a',None,1)],obliges=(O,)); q=b.propose(s2,[('a',None,1),('b',None,1)]); r_=b.propose(s3,[('a',None,1),('c',None,1)])
    k1=b.evidence(s1,T,'pass',p,[(None,'a','a\0','full')]); x=b.say(s0,k1,'set-aside')
    c=b.evidence(s3,T,'pass',q,[(None,'a','a\0','full')]); f=b.evidence(s0,T,'fail',r_,[(None,'c','c\0','full')]); y=b.say(s2,f,'set-aside')
    w=b.say(s2,p,'waive',ob=oid(O)); J=b.judge(p)
    ok('A290 two set-asides that cancel inside one state, beside a decision that differs by a waiver: T met both ways and unmarked, the decision open, closed bare, naming the waiver and both set-asides',
       None not in (k1,x,c,f,y,w) and J['states'][oid(T)][:3]==('met','met',set()) and J['states'][oid(O)][:3]==('waived','unmet',{w}) and J['open'] and J['bare'] is False and J['mark']=={w,x,y} and inert_ok(b))
    # A290: the same in what a differing decision reads below, in a landing bare only, and in an obligation that binds
    # bare only. Below: q's own obligation Oq has two passes, one set aside, which changes nothing; q's standing
    # obligation SO binds p, whose own waiver makes it differ
    SO=ob('main','b','c',kinds=('review',),standing=True); Oq=ob('main','',None,kinds=('review',),q='q')
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('met',)},[RV]))
    q=b.propose(s1,[('a',None,1)],obliges=(SO,Oq)); b.evidence(s2,SO,'pass',q,[]); k1=b.evidence(s2,Oq,'pass',q,[]); b.evidence(s3,Oq,'pass',q,[]); x=b.say(s0,k1,'set-aside'); l=b.land(s0,q)
    p=b.propose(s2,[('b',None,1)],obliges=(O,)); b.evidence(s3,SO,'pass',p,[]); w=b.say(s0,p,'waive',ob=oid(O)); J=b.judge(p)
    ok('A290 a set-aside below that changes nothing in the judgment of a block a differing decision reads: an own ruling of a state there, so the decision names it beside the waiver',
       None not in (l,x,w) and b.status(l)=='matched' and J['open'] and J['bare'] is False and J['mark']=={w,x} and inert_ok(b))
    # a landing bare only: a waiver takes order from s1's seat; s1's report of p is valid bare only. In its reach a share
    # waives p's met obligation, and is revoked: the bare landing's judgment has that waiver among its own rulings
    NO=tuple(a_ for a_ in EVERY if a_!='order')
    b,cb,w1=via9(lambda st: [('seat/s1',st['seat/s1'],('seat','ks1',NO))],main=('met',)); kk=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p=b.propose(s2,[('a',None,1)],obliges=(O,)); b.evidence(s3,O,'pass',p,[]); z=b.say(kk,p,'waive',ob=oid(O)); l=b.land(s1,p)
    b.put(s0,'unshare',dict(of=kk,honor={}),seen=[]); b.say(s3,b.propose(s3,[('zz',None,1)]),'note'); m=b.m; R=b.R(); J=b.judge(p)
    ok('A290 a proposal carried out bare only, by a report valid bare only: open, closed bare, and the decision names the own rulings of its bare landing\'s judgment, a waiver there by a share revoked since, beside the line\'s',
       None not in (cb,z,l) and l not in m.valid and m.bare_landed(p,R,b.ch())==l and m.level(z,R,b.ch())<2 and J['open'] and J['bare'] is False and z in J['mark'] and w1 in J['mark'] and inert_ok(b))
    # an obligation that binds bare only (A285's), needing two voices: one pass, set aside, which put back changes nothing
    O2=ob('main','b','c',kinds=('review',),standing=True,t=2)
    b=BookR(genesis(four,{'charter':C1,'main':MET},[T])); p1=b.propose(s1,[('a',None,1)],obliges=(O2,)); b.say(s1,p1,'approve'); P_=b.evidence(s3,T,'pass',p1,[])
    b.evidence(s2,O2,'pass',p1,[]); b.evidence(s3,O2,'pass',p1,[]); x=b.say(s0,P_,'set-aside'); l=b.land(s0,p1)
    p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,T,'pass',p2,[]); k5=b.evidence(s3,O2,'pass',p2,[]); x5=b.say(s0,k5,'set-aside'); J=b.judge(p2)
    ok('A290 an obligation that binds bare only, needing two voices, its one pass set aside: unmet bare and put back, so the set-aside changes nothing, and the decision, open, closed bare, names it beside the block\'s',
       None not in (l,x,k5,x5) and b.status(l)=='unmatched' and J['states'][oid(O2)][:3]==(None,'unmet',{x}) and J['open'] and J['bare'] is False and J['mark']=={x,x5} and inert_ok(b))
    # A292: a landing on a commons the bare charter lacks has no version bare (A227). Genesis has rule/side but no
    # commons/side; a waiver lands commons/side; p on side, landed at height 1
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('met',),'side':('met',)},[RV]))
    q=b.propose(s0,[('commons/side',None,('commons',))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV))
    new=model.apply(b.ch().state,[('commons/side',None,('commons',))])
    cb=b.put(s0,'block',dict(commons='charter',prev=b.ch().at,change=(('commons/side',None,('commons',)),),root=root_of(new),proposal=q,pins={'main':G,'side':G}))
    p=b.propose(s1,[('a',None,1)],X='side'); l=b.land(s0,p,X='side'); m=b.m; R=b.R(); r=m.reach[l]&~(1<<l); Jl=m.judge(p,r,m.line(r),1); bid=m.valid[l][0]
    ok('A292 a landing on a commons only a waiver added: bare it has no version, so its judgment is open, closed bare, marked by the waiver; the block matched, unmatched bare, its marks the waiver',
       None not in (cb,p,l) and m.bare_call(m.version,p,r,m.twin(m.line(r)),1) is None and Jl['open'] and Jl['bare'] is False and Jl['mark']=={w} and Jl['states']=={}
       and b.status(l)=='matched' and m.bstatus(R,'side',bid,b.ch())=='unmatched' and m.block_marks(R,'side',bid,b.ch())=={w} and inert_ok(b))
    # ---- draft 17: a judgment's closure (P152), and own rulings only of evidence that reaches the proposal (P154)
    # A302: f4's two set-asides that cancel, on the review of a charter proposal q that sets rule/main from by(s0, approve)
    # to met; q's block c, made by a seat only a waiver set, is open both ways and not in force bare; p on main differs by
    # the line. Either set-aside alone inert closes c's decision, so c is no charter block, and p is closed
    b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':('by','s0','approve')},[RV]))
    q0=b.propose(s0,[('seat/s5',None,('seat','ks5',EVERY+('narrow/review',)))],X='charter'); b.say(s1,q0,'approve'); w0=b.say(s2,q0,'waive',ob=oid(RV)); cw=b.land(s0,q0,X='charter'); s5=('seat',cw,'s5')
    ch=[('rule/main',b.ch().state['rule/main'],('rule',('met',)))]
    q=b.propose(s2,ch,X='charter'); b.say(s1,q,'approve'); q2=b.propose(s3,ch+[('n1',None,('note',1))],X='charter'); r_=b.propose(s1,ch+[('n2',None,('note',2))],X='charter')
    k1=b.evidence(s1,RV,'pass',q,[(None,'rule/main','rule/main\0','full')]); x=b.say(s0,k1,'set-aside')
    c=b.evidence(s3,RV,'pass',q2,[(None,'rule/main','rule/main\0','full')]); f=b.evidence(s0,RV,'fail',r_,[(None,'n2','n2\0','full')]); y=b.say(s2,f,'set-aside')
    cb=b.land(s5,q,X='charter'); p=b.propose(s1,[('b',None,1)]); m=b.m; J=b.judge(p); Jc=m.judge(q,m.reach[cb]&~(1<<cb),m.blocks[cb].up) if cb in m.blocks else None
    ok('A302 two set-asides that cancel in the decision of a charter block not in force bare, its maker a seat only a waiver set: the decision the same both ways and unmarked, and p, open, closed bare, names both through the line\'s closure beside the waiver, and the line\'s marks name them too',
       None not in (cw,x,y,cb,Jc) and m.inforce(m.blocks[cb]) is False and Jc['open'] and Jc['bare'] and not Jc['mark'] and J['open'] and J['bare'] is False and J['mark']=={w0,x,y} and m.line_marks(b.ch())=={w0,x,y} and inert_ok(b))
    # A303: the same two set-asides two blocks below: on q1's own O1, so its block B1 is unmatched both ways; q2 on B1
    # obliges SO2, and its block B2 is matched; p is bound by SO2, its pass set aside. y alone inert matches B1, whose
    # standing SO1 binds q2 unmet, so B2 is unmatched and p open
    O1=ob('main','',None,kinds=('test',),q='o1'); SO1=ob('main','d','e',kinds=('test',),standing=True); SO2=ob('main','b','c',kinds=('test',),standing=True)
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('met',)},[RV]))
    q1=b.propose(s1,[('a',None,1)],obliges=(O1,SO1)); b.evidence(s3,SO1,'pass',q1,[]); qc=b.propose(s2,[('a',None,1),('g',None,1)]); r_=b.propose(s3,[('a',None,1),('h',None,1)])
    c=b.evidence(s2,O1,'pass',qc,[(None,'a','a\0','full')]); f=b.evidence(s0,O1,'fail',r_,[(None,'h','h\0','full')]); y=b.say(s1,c,'set-aside'); x=b.say(s2,f,'set-aside'); l1=b.land(s0,q1)
    q2=b.propose(s2,[('d',None,1)],obliges=(SO2,)); b.evidence(s3,SO2,'pass',q2,[]); l2=b.land(s0,q2)
    p=b.propose(s1,[('b',None,1)]); kp=b.evidence(s3,SO2,'pass',p,[]); z=b.say(s2,kp,'set-aside'); m=b.m; J=b.judge(p); r2=m.reach[l2]&~(1<<l2); J2=m.judge(q2,r2,m.line(r2),2)
    ok('A303 two set-asides that cancel two blocks below: B1 unmatched both ways, B2 matched both ways, its report\'s judgment unmarked; p, closed, open bare, names both through B2\'s closure, which holds B1\'s, beside its own set-aside',
       None not in (y,x,l1,l2,z) and b.status(l1)=='unmatched' and b.status(l2)=='matched' and J2['open'] and J2['bare'] and not J2['mark'] and {x,y}<=m.closure(J2) and not J['open'] and J['bare'] and J['mark']=={x,y,z} and inert_ok(b))
    # A307: a set-aside of a fail on q, which makes q's block matched; p doesn't read that block, and the fail can't reach
    # p's state, so the set-aside is no own ruling of p (P154)
    O=ob('main','',None,kinds=('review',))
    b=BookR(genesis(four,{'charter':('all',C1,('met',)),'main':('met',)},[RV,T]))
    q=b.propose(s1,[('a',None,1)]); b.evidence(s1,T,'pass',q,[]); f=b.evidence(s2,T,'fail',q,[]); x=b.say(s0,f,'set-aside'); l=b.land(s0,q)
    p=b.propose(s2,[('b',None,1)],obliges=(O,)); b.evidence(s3,T,'pass',p,[]); w=b.say(s3,p,'waive',ob=oid(O)); J=b.judge(p)
    ok('A307 a set-aside of evidence on another proposal that can\'t reach p\'s state, in a block p doesn\'t read: no own ruling of p, so p, open, closed bare, is marked by its waiver alone',
       None not in (x,l,w) and b.status(l)=='matched' and J['open'] and J['bare'] is False and J['states'][oid(T)][:3]==('met','met',set()) and J['mark']=={w} and inert_ok(b))
    f2=b.evidence(s2,T,'fail',p,[],base=G); x2=b.say(s0,f2,'set-aside'); J=b.judge(p); m=b.m
    ok('A307 and a set-aside of a fail on p made on genesis, which neither is made on p\'s version nor carries there: evidence on the proposal, so an own ruling of its state though it changes nothing, and named beside the waiver',
       None not in (f2,x2) and not m.made(f2,J['V']) and J['open'] and J['bare'] is False and J['states'][oid(T)][:3]==('met','met',set()) and J['mark']=={w,x2} and inert_ok(b))
    # A307's third world: bare, an own ruling of evidence unknown bare that could only silence a pass carried here, and
    # only through its proposed version in doubt: a fail on r, narrowed to g, on a block a seat only a waiver set
    # reported; a pass on q, narrowed to h, carries to p, both on genesis. As made the fail contradicts nothing here, so
    # with rulings its set-aside is no own ruling; bare it could silence the pass, so put back it is one, and names it
    O7=ob('main','',None,kinds=('review',),q='own')
    b=BookR(genesis(NR,{'charter':('all',C1,('met',)),'main':('met',)},[RV,T]))
    q9=b.propose(s0,[('seat/s9',None,('seat','ks9',EVERY))],X='charter'); b.say(s1,q9,'approve'); w9=b.say(s2,q9,'waive',ob=oid(RV)); c9=b.land(s0,q9,X='charter'); s9=('seat',c9,'s9')
    B9=b.land(s9,None,change=[('x9',None,1)]); g0=root_of({})
    p=b.propose(s1,[('h',None,1)],obliges=(O7,),base=g0); q=b.propose(s2,[('a',None,1),('h',None,1)],base=g0); r_=b.propose(s3,[('g',None,1)])
    k=b.evidence(s1,T,'pass',q,[(None,'h','h\0','full')],base=G); u=b.evidence(s3,T,'fail',r_,[(None,'g','g\0','full')],base=B9)
    x=b.say(s0,u,'set-aside'); w=b.say(s3,p,'waive',ob=oid(O7)); m=b.m; J=b.judge(p)
    ok('A307 bare, a set-aside of evidence unknown bare that could silence a pass carried here only through its version in doubt: no own ruling with rulings, one put back, so the state, met and unknown bare, names it beside the waiver',
       None not in (B9,k,u,x,w) and m.bare_call(m.unknown_ev,u,T) and not m.bare_call(m.unknown_ev,k,T) and not m.touches(u,T,p,b.R(),J['V']) and J['states'][oid(T)][:3]==('met',UNK,{w9,x}) and J['open'] and J['bare'] is False and J['mark']=={w9,x,w} and inert_ok(b))
    # A314's judging world (verdicts section 6): a first report naming a proposal of another commons. q on acts, whose
    # block at height 1 gives it a version at main's height 2, with a waiver of its own obligation; s0 reports main's block
    # at height 2 naming q. Judged there q would be open, marked by the waiver; it is judged nowhere, so the block,
    # unmatched both ways and not uncertified, has no marks and its closure none, and q is carried out by nothing
    TA=ob('acts','',None,('test',)); C1=('count','approve',ALL,1,())
    b=BookR(genesis(seats,{'charter':C1,'main':C1,'acts':('all',C1,('met',))},[TA],more={'commons/acts':('commons',)})); m=b.m
    a1=b.propose(s1,[('x0',None,1)],X='acts'); b.say(s1,a1,'approve'); b.evidence(s2,TA,'pass',a1,[]); la=b.land(s0,a1,X='acts')
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p)
    q=b.propose(s1,[('x',None,1)],X='acts'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(TA))
    r=b.put(s0,'block',dict(commons='main',height=2,prev=m.valid[l][0],change=(('b',None,1),),root=root_of({'a':1,'b':1}),outside=None,proposal=q))
    R=b.R(); ch=b.ch(); bid=m.valid[r][0] if r in m.valid else None; r0=m.reach[r]&~(1<<r); Jq=m.judge(q,r0,m.line(r0),2)
    ok('A314 a first report naming another commons\' proposal, which judged there would be open and marked by a waiver: its block unmatched both ways, not uncertified, with no marks and no closure, and the proposal carried out by nothing',
       None not in (la,l,w,r,bid) and Jq['open'] and w in Jq['mark'] and m.valid[r][1:]==(False,True) and b.status(r)=='unmatched' and m.bstatus(R,'main',bid,ch)=='unmatched'
       and not m.block_marks(R,'main',bid,ch) and not m.full_marks(R,'main',bid,ch) and b.judge(q)['open'] and 'landed' not in b.judge(q) and inert_ok(b))
    # ---- draft 20: a tightened rule binds like an oblige/ entry (P250, P251). At its block's first pin, a report that left
    # out a charter block changing an entry is judged again as if synced with it, whatever the rule; and a decision holds
    # every rule entry in force on its proposal's span
    C2=('count','approve',ALL,2,()); C9=('count','approve',ALL,9,())
    def stale(rules,act,change,more=(),roots=None,before_change=None):
        """act(b) makes p and its rulings; then a charter change the report doesn't read; then the report; then a pin."""
        b=BookR(genesis(seats,rules,roots=roots,more=more)); p=act(b); before=b.all()
        if before_change: before_change(b,p)
        q=b.propose(s2,change,X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter')
        j=b.land(s0,p,seen=before); pre=b.status(j); pin=b.land(s2,None,change=[],X='charter'); return b,p,c,j,pre,pin
    alone=lambda b: (lambda p: (b.say(s0,p,'approve'),p)[1])(b.propose(s0,[('a',None,1)]))
    for n,Cn in ((2,C2),(9,C9)):
        b,p,c,j,pre,pin=stale({'charter':C1,'main':C1},alone,[('rule/main',('rule',C1),('rule',Cn))]); m=b.m; R=b.R(); bid=m.valid[j][0]
        ok('A620 round 4\'s H2: main\'s rule tightened to count %d, a report that hasn\'t read it lands one approval: matched in its own reach, unmatched at its pin and bare, on the chain, not carried out'%n,
           None not in (c,j,pin) and pre=='matched' and b.status(j)=='unmatched' and m.bstatus(R,'main',bid,b.ch())=='unmatched' and bid in m.chain(R,'main',b.ch())[0] and not b.judge(p)['open'] and 'landed' not in b.judge(p) and inert_ok(b))
    b,p,c,j,pre,pin=stale({'charter':C1,'main':('all',C1,('met',))},alone,[('oblige/0',None,('oblige',T))])
    ok('A621 an obligation a left-out charter block added binds at the pin under a rule with no certified term: unmatched',None not in (c,j,pin) and pre=='matched' and b.status(j)=='unmatched' and inert_ok(b))
    # A622: loosening helps no proposal in flight: made under all[count 1, by(s1)], landed with s0's approval alone after
    # main's rule became count 1: unmatched; one made after the loosening lands so
    b=BookR(genesis(seats,{'charter':C1,'main':('all',C1,('by','s1','approve'))})); p=b.propose(s0,[('a',None,1)]); b.say(s0,p,'approve')
    q=b.propose(s2,[('rule/main',('rule',('all',C1,('by','s1','approve'))),('rule',C1))],X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter')
    j=b.land(s0,p); p2=b.propose(s0,[('b',None,1)]); b.say(s0,p2,'approve'); j2=b.land(s0,p2)
    ok('A622 a proposal made under a stricter rule, landed after a loosening, must meet both: unmatched; one made after it: matched',None not in (c,j,j2) and b.status(j)=='unmatched' and b.status(j2)=='matched' and inert_ok(b))
    # A623: sponsorships: the approver s1 is a founder, so a root or nothing; a left-out change removes its root/ entry
    def by1(b):
        p=b.propose(s2,[('a',None,1)]); b.say(s1,p,'approve'); return p
    b,p,c,j,pre,pin=stale({'charter':C1,'main':C1},by1,[('root/s1',('root',),None)],roots=['s1','s2'])
    ok('A623 a left-out change removes the root an approval counted through: matched in its own reach, unmatched at the pin',None not in (c,j,pin) and pre=='matched' and b.status(j)=='unmatched' and inert_ok(b))
    # A624: by terms across the span: main by(s0), then by(s1); p made under the first
    for who,want in (((s0,s1),'matched'),((s1,),'unmatched')):
        b=BookR(genesis(seats,{'charter':C1,'main':('by','s0','approve')})); p=b.propose(s2,[('a',None,1)])
        for u in who: b.say(u,p,'approve')
        q=b.propose(s2,[('rule/main',('rule',('by','s0','approve')),('rule',('by','s1','approve')))],X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter'); j=b.land(s0,p)
        ok('A624 main by(s0), then by(s1), p made under the first and landed after, approved by %s: %s'%(' and '.join(u[2] for u in who),want),None not in (c,j) and b.status(j)==want and inert_ok(b))
    b,p,c,j,pre,pin=stale({'charter':C1,'main':('by','s0','approve')},alone,[('rule/main',('rule',('by','s0','approve')),('rule',('by','s1','approve')))])
    ok('A624 the same, s0 alone, from a report that hasn\'t read the change: matched, then unmatched at the pin',None not in (c,j,pin) and pre=='matched' and b.status(j)=='unmatched' and inert_ok(b))
    # A625: marks: the left-out change adds T, and a waiver of T for p that it holds: matched at the pin through the
    # waiver, unmatched bare, and the waiver in the block's marks
    wv=[]
    def waive(b,p): wv.append(b.say(s1,p,'waive',ob=oid(T)))
    b,p,c,j,pre,pin=stale({'charter':C1,'main':('all',C1,('met',))},alone,[('oblige/0',None,('oblige',T))],before_change=waive); m=b.m; R=b.R(); bid=m.valid[j][0]
    ok('A625 a re-judgment at the pin that rests on a waiver the left-out change held: matched, unmatched bare, the waiver in the block\'s marks',
       None not in (c,j,pin,wv[0]) and pre=='matched' and b.status(j)=='matched' and m.bstatus(R,'main',bid,b.ch())=='unmatched' and wv[0] in m.block_marks(R,'main',bid,b.ch()) and inert_ok(b))
    # A626: a left-out ending of the only approver's seat: who may vote is read where it is judged again
    def by1b(b):
        p=b.propose(s0,[('a',None,1)]); b.say(s1,p,'approve'); return p
    b0=BookR(genesis(seats,{'charter':C1,'main':C1})); st1=b0.m.root.state['seat/s1']
    b,p,c,j,pre,pin=stale({'charter':C1,'main':C1},by1b,[('seat/s1',st1,None),('root/s1',('root',),None)])
    ok('A626 a left-out ending of the only approver\'s seat: matched in its own reach, unmatched at the pin',None not in (c,j,pin) and pre=='matched' and b.status(j)=='unmatched' and inert_ok(b))
    # ---- draft 21, from round 1 on draft 20, draft 22, from round 2, and draft 23, from round 3: at its pin a report is
    # judged again in its own reach with the blocks below read as final, where one reads otherwise there, and its synced
    # judgment reads them as final too; it is matched only if every judgment made of it is open, so a pin only closes
    # (P265, which restores P256's closing half; P262 withdrew both halves)
    St=ob('main','a','a\0',('test',),standing=True); MM=('all',C1,('met',))
    # A650 (round 1's A1): p1 carries a standing obligation S on `a`. s0 reports p1's block b1, and a throwaway share of
    # s0's reports the same block naming nothing, so b1 is unmatched in every reach holding both and S binds nothing
    # there. s0 lands p, which changes `a` with no evidence for S: matched in its own reach. The share is revoked, its
    # report no longer a first report, and a checkpoint pins both: b1 matched, so b is judged again with S on it
    def dodge(revoke=True):
        b=BookR(genesis(seats,{'charter':C1,'main':MM})); g0=b.put(s0,'share',dict(acts=EVERY,may=True,max=None,at=None))
        g=b.put(g0,'share',dict(acts=EVERY,may=False,max=None,at=None))
        p1=b.propose(s1,[('x',None,1)],obliges=(St,)); b.say(s1,p1,'approve'); b.evidence(s2,St,'pass',p1,[]); before=b.all()
        k1=b.land(s0,p1,seen=before); g1=b.put(g,'block',dict(b.m.E[k1].body,proposal=None),seen=before)
        p=b.propose(s2,[('a',None,1)]); b.say(s1,p,'approve'); j=b.land(s0,p); pre=(b.status(k1),b.status(j))
        if revoke: b.put(g0,'unshare',dict(of=g,honor={}),seen=[x for x in b.all() if not (b.m.reach[x]>>j)&1])
        pin=b.land(s2,None,change=[],X='charter'); return b,(g,p1,k1,g1,p,j,pin),pre,p
    b,ev,pre,p=dodge(); m=b.m; R=b.R(); ch=b.ch(); k1,j=ev[2],ev[5]; bid=m.valid[j][0]
    ok('A650 a block below kept unmatched by the lander\'s throwaway report, then revoked: b1 matched at its pin; b, judged again there with b1 as final, closed by S: unmatched, final, p not carried out (P265)',
       None not in ev and pre==('unmatched','matched') and b.status(k1)=='matched' and b.status(j)=='unmatched' and m.status(R,'main',bid,ch)=='unmatched'
       and len(m.own_pinned(m.reports(bid,2,R,'main',ch),'main',2,ch))==1 and not m.pin_judgments(m.reports(bid,2,R,'main',ch),'main',2,ch) and 'landed' not in b.judge(p) and inert_ok(b))
    b,ev,pre,p=dodge(False)
    ok('A650 the same with the share never revoked: b1 unmatched at the pin too, and b matched',None not in ev and b.status(ev[2])=='unmatched' and b.status(ev[5])=='matched')
    # A651 (round 1's A2): main all[count 1, met]; p1 carries S; the charter tightens main to count 2; s0, behind it,
    # lands p1 with one approval (b1); s1, synced and holding b1, lands p2 (changes `a`, two approvals, no evidence for S):
    # S binds p2 in its reach, where b1 is matched, so b2 is unmatched there. At the pin b1 is unmatched, S binds nothing,
    # and b2, judged again with b1 as final, is open; but its own judgment closed it, and a pin only closes: unmatched
    M2=('all',('count','approve',ALL,2,()),('met',))
    b=BookR(genesis(seats,{'charter':C1,'main':MM})); m=b.m
    p1=b.propose(s0,[('x',None,1)],obliges=(St,)); b.say(s0,p1,'approve'); b.evidence(s2,St,'pass',p1,[]); before=b.all()
    q=b.propose(s2,[('rule/main',('rule',MM),('rule',M2))],X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter')
    j1=b.land(s0,p1,seen=before); p2=b.propose(s1,[('a',None,1)]); b.say(s1,p2,'approve'); b.say(s2,p2,'approve')
    j2=b.land(s1,p2); pre=(b.status(j1),b.status(j2)); pin=b.land(s2,None,change=[],X='charter'); R=b.R(); ch=b.ch(); bid=m.valid[j2][0]
    ok('A651 an honest block above a stale one: unmatched in its own reach, where the stale one was matched and its standing obligation bound; at the pin the stale one is unmatched, and the honest one stays unmatched: a pin only closes, propose again (P265, O62)',
       None not in (c,j1,p2,j2,pin) and pre==('matched','unmatched') and (b.status(j1),b.status(j2))==('unmatched','unmatched') and m.bstatus(R,'main',bid,ch)=='unmatched'
       and oid(St) not in b.judge(b.propose(s2,[('a',1,2)]))['states'] and inert_ok(b))
    # A651's world with p2's landing also behind the tightening, holding b1's report but not the change, with both
    # approvals the tighter rule asks: its synced judgment reads b1 as final, unmatched, so S binds nothing there; its own
    # judgment, where b1 is matched, closed it: unmatched
    b=BookR(genesis(seats,{'charter':C1,'main':MM})); m=b.m
    p1=b.propose(s0,[('x',None,1)],obliges=(St,)); b.say(s0,p1,'approve'); b.evidence(s2,St,'pass',p1,[]); before=b.all()
    q=b.propose(s2,[('rule/main',('rule',MM),('rule',M2))],X='charter',seen=before); qa=b.put(s2,'ruling',dict(target=q,say='approve'),seen=before+[q]); c=b.land(s2,q,X='charter',seen=before+[q,qa])
    j1=b.land(s0,p1,seen=before); ahead=[x for x in b.all() if not (m.reach[x]>>c)&1]
    p2=b.propose(s1,[('a',None,1)],seen=ahead); a1=b.put(s1,'ruling',dict(target=p2,say='approve'),seen=ahead+[p2]); a2=b.put(s0,'ruling',dict(target=p2,say='approve'),seen=ahead+[p2])
    j2=b.land(s1,p2,seen=ahead+[p2,a1,a2]); pre=(b.status(j1),b.status(j2)); pin=b.land(s2,None,change=[],X='charter'); R=b.R(); ch=b.ch(); bid=m.valid[j2][0]
    ok('A651 the same block above, behind the tightening too: judged at the pin in its synced set as well, with b1 as final, open there; closed in its own reach: unmatched',
       None not in (c,j1,p2,j2,pin) and not (m.reach[j2]>>c)&1 and pre==('matched','unmatched') and (b.status(j1),b.status(j2))==('unmatched','unmatched')
       and len(m.pin_judgments(m.reports(bid,2,R,'main',ch),'main',2,ch))==1 and inert_ok(b))
    # A651's world where b1 is matched only through a waiver of T, a charter obligation on main: unmatched bare in b2's
    # reach and at the pin alike, so only its status with rulings reads otherwise there, and that alone judges b2 again
    b=BookR(genesis(seats,{'charter':C1,'main':MM},[T])); m=b.m
    p1=b.propose(s0,[('x',None,1)],obliges=(St,)); b.say(s0,p1,'approve'); b.evidence(s2,St,'pass',p1,[]); wt=b.say(s1,p1,'waive',ob=oid(T)); before=b.all()
    q=b.propose(s2,[('rule/main',('rule',MM),('rule',M2))],X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter')
    j1=b.land(s0,p1,seen=before); p2=b.propose(s1,[('a',None,1)]); b.say(s1,p2,'approve'); b.say(s2,p2,'approve'); b.evidence(s2,T,'pass',p2,[])
    j2=b.land(s1,p2); r2=m.reach[j2]&~(1<<j2); pre=(b.status(j1),m.bstatus(r2,'main',m.valid[j1][0],m.line(r2)),b.status(j2)); pin=b.land(s2,None,change=[],X='charter')
    R=b.R(); ch=b.ch()
    ok('A651 b1 matched only through a waiver: b2 unmatched in its own reach, and so at its pin; matched bare, both readings, b1 unmatched bare in its reach',
       None not in (wt,c,j1,p2,j2,pin) and pre==('matched','unmatched','unmatched') and m.bstatus(R,'main',m.valid[j1][0],ch)=='unmatched' and (b.status(j1),b.status(j2))==('unmatched','unmatched')
       and [m.bstatus(R,'main',m.valid[j2][0],ch,k) for k in ('full','half')]==['matched','matched'])
    # A652 (round 1's A4): which left-out block a pin syncs with is the last that changed an entry, not a later
    # checkpoint; and a note change that holds a veto made after the landing sinks it, under any rule
    VET=('all',C1,('none','veto',ALL,()))
    b=BookR(genesis(seats,{'charter':C1,'main':VET})); p=b.propose(s0,[('a',None,1)]); b.say(s0,p,'approve'); before=b.all(); j=b.land(s0,p,seen=before)
    blind=lambda: [x for x in b.all() if not (b.m.reach[x]>>j)&1]
    q=b.propose(s1,[('note',None,1)],X='charter',seen=blind()); b.put(s1,'ruling',dict(target=q,say='approve'),seen=blind()); c1=b.land(s1,q,X='charter',seen=blind())
    v=b.put(s2,'ruling',dict(target=p,say='veto'),seen=blind()); c2=b.land(s1,None,change=[],X='charter',seen=blind()); pin=b.land(s1,None,change=[],X='charter')
    ok('A652 a later checkpoint holding a veto is not in the synced set: matched',None not in (j,c1,v,c2,pin) and b.status(j)=='matched')
    b=BookR(genesis(seats,{'charter':C1,'main':VET})); p=b.propose(s0,[('a',None,1)]); b.say(s0,p,'approve'); before=b.all(); j=b.land(s0,p,seen=before)
    blind=lambda: [x for x in b.all() if not (b.m.reach[x]>>j)&1]
    v=b.put(s2,'ruling',dict(target=p,say='veto'),seen=blind())
    q=b.propose(s1,[('note',None,1)],X='charter',seen=blind()); b.put(s1,'ruling',dict(target=q,say='approve'),seen=blind()); c1=b.land(s1,q,X='charter',seen=blind())
    pin=b.land(s1,None,change=[],X='charter')
    ok('A652 a left-out note change that holds a veto made after the landing sinks it at the pin: unmatched',None not in (j,v,c1,pin) and b.status(j)=='unmatched' and inert_ok(b))
    # A653 (round 1's A3): n stacked stale landings, each pinned by a note that also pins a second commons, are judged
    # at their pins once each: the judgments made grow linearly in n (P258)
    def stack(n):
        g=genesis(seats,{'charter':C1,'main':C1,'side':C1},more=[('commons/side',('commons',))]); b=Book(g); js=[]; put0=b.put
        def put(u,kind,body,seen=None):
            m=b.m; sn=b.all() if seen is None else list(seen); fr=[x for x in sn if not any(y!=x and (m.reach[y]>>x)&1 for y in sn)]
            return put0(u,kind,body,fr)
        b.put=put
        def stale_(): return [x for x in b.all() if x not in b.m.blocks and not any((b.m.reach[x]>>c)&1 for c in b.m.blocks) and not (b.m.E[x].kind=='block' and b.m.E[x].body['commons']=='side')]
        for k in range(1,n+1):
            p=b.propose(s0,[('a%d'%k,None,1)],seen=stale_()); b.put(s0,'ruling',dict(target=p,say='approve'),seen=stale_()); js.append(b.land(s0,p,seen=stale_()))
            b.land(s1,None,change=[('y%d'%k,None,1)],X='side'); q=b.propose(s2,[('note%d'%k,None,1)],X='charter'); b.say(s2,q,'approve'); b.land(s2,q,X='charter')
        m2=M(dict(b.m.gen),[])
        for e in b.m.E: m2.admit(e) if e is not None else (m2.E.append(None),m2.reach.append(0))
        cnt=[0]; orig=m2.forced_call
        def counting(forced,J_,key=None):
            cnt[0]+=key is None or key+m2.mode_key() not in m2.pinmemo; return orig(forced,J_,key)
        m2.forced_call=counting; R=sum(1<<i for i,e in enumerate(m2.E) if e is not None); st=m2.status(R,'main',m2.valid[js[-1]][0],m2.line(R)); return st,cnt[0]
    cs={n:stack(n) for n in (4,8,12)}
    ok('A653 stacked stale landings judged at their pins once each: matched, the judgments made linear in n (P258)',all(v[0]=='matched' for v in cs.values()) and cs[12][1]-cs[8][1]==cs[8][1]-cs[4][1]<=12)
    # ---- draft 22, from round 2 on draft 21, as draft 23 reads them (P265, P266)
    def two(stand=St):
        b=BookR(genesis(seats,{'charter':C1,'main':MM})); g0=b.put(s0,'share',dict(acts=EVERY,may=True,max=None,at=None))
        g=b.put(g0,'share',dict(acts=EVERY,may=False,max=None,at=None)); p1=b.propose(s2,[('x',None,1)],obliges=(stand,)); b.say(s2,p1,'approve')
        b.evidence(s1,stand,'pass',p1,[]); return b,g0,g,p1,b.all()
    # A680 (round 2's F1): s0's throwaway share reports b1 naming nothing; honest s1, having read everything, lands p in
    # S's region, matched with b1 unmatched; only then s0 revokes the share. b1 matched at its pin, final; b, judged again
    # there with it as final, is closed by S: unmatched. A liveness limit, stated (P266)
    b,g0,g,p1,before=two(); k1=b.land(s0,p1,seen=before); g1=b.put(g,'block',dict(b.m.E[k1].body,proposal=None),seen=before)
    p=b.propose(s1,[('a',None,1)]); b.say(s2,p,'approve'); j=b.land(s1,p); rv=b.put(g0,'unshare',dict(of=g,honor={})); pin=b.land(s2,None,change=[],X='charter')
    ok('A680 a revocation signed after an honest landing sinks it at its pin, b1 then final matched and S binding it: a stated liveness limit, like O62 (P265, P266)',
       None not in (g1,j,rv,pin) and (b.status(k1),b.status(j))==('matched','unmatched') and inert_ok(b))
    # A681 (round 2's F2): honest s1 lands p1 (b1); s0 lands p in S's region, bound by S in its own reach, unmatched; then
    # s0's share, made before b1, reports b1 naming nothing from before k1. b1 unmatched at its pin; b stays unmatched and p
    # is not carried out: nothing removes S from it
    b,g0,g,p1,before=two(); k1=b.land(s1,p1); p=b.propose(s0,[('a',None,1)]); b.say(s2,p,'approve'); j=b.land(s0,p)
    g1=b.put(g,'block',dict(b.m.E[k1].body,proposal=None),seen=before); pin=b.land(s2,None,change=[],X='charter')
    ok('A681 a backdated report signed after a landing, which sinks the block below at its pin, frees nothing: b unmatched, p not carried out by it',
       None not in (k1,j,g1,pin) and (b.status(k1),b.status(j))==('unmatched','unmatched') and 'landed' not in b.judge(p) and inert_ok(b))
    # A682 (round 2's F3): A651 one level up. s2, synced with everything, lands p3 in S2's region; b2 (which carries S2) is
    # unmatched in its reach, so S2 binds nothing: b3 matched, and stays so at the pin, whatever b1 ends as
    S1_=ob('main','a','a\0',('test',),standing=True); S2_=ob('main','c','c\0',('test',),standing=True)
    b=BookR(genesis(seats,{'charter':C1,'main':MM})); m=b.m
    p1=b.propose(s0,[('x',None,1)],obliges=(S1_,)); b.say(s0,p1,'approve'); b.evidence(s2,S1_,'pass',p1,[]); before=b.all()
    q=b.propose(s2,[('rule/main',('rule',MM),('rule',M2))],X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter'); j1=b.land(s0,p1,seen=before)
    p2=b.propose(s1,[('a',None,1)],obliges=(S2_,)); b.say(s1,p2,'approve'); b.say(s2,p2,'approve'); b.evidence(s0,S2_,'pass',p2,[]); j2=b.land(s1,p2)
    p3=b.propose(s2,[('c',None,1)]); b.say(s1,p3,'approve'); b.say(s2,p3,'approve'); j3=b.land(s2,p3); pin=b.land(s0,None,change=[],X='charter')
    ok('A682 a synced landing above a block that a stale block below sank in its reach: matched, and stays so at the pin',
       None not in (c,j1,j2,j3,pin) and (b.status(j1),b.status(j2),b.status(j3))==('unmatched','unmatched','matched') and inert_ok(b))
    # A683 (round 2's F4): A651 with a waiver of S on p2: b2 matched in its own reach through the waiver, unmatched bare;
    # the pin changes nothing, so the landed judgment is the one that decides, and b2's marks name the waiver
    b=BookR(genesis(seats,{'charter':C1,'main':MM})); m=b.m
    p1=b.propose(s0,[('x',None,1)],obliges=(St,)); b.say(s0,p1,'approve'); b.evidence(s2,St,'pass',p1,[]); before=b.all()
    q=b.propose(s2,[('rule/main',('rule',MM),('rule',M2))],X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter')
    j1=b.land(s0,p1,seen=before); p2=b.propose(s1,[('a',None,1)]); b.say(s1,p2,'approve'); b.say(s2,p2,'approve')
    w=b.say(s2,p2,'waive',ob=oid(St)); j2=b.land(s1,p2); pin=b.land(s0,None,change=[],X='charter'); R=b.R(); ch=b.ch(); bid=m.valid[j2][0]; Jp=b.judge(p2)
    ok('A683 the landed judgment is the one that decides: b2 matched through a waiver, unmatched bare in both readings, its marks naming the waiver; p2 landed with S waived',
       None not in (c,j1,w,j2,pin) and b.status(j2)=='matched' and m.bstatus(R,'main',bid,ch)==m.bstatus(R,'main',bid,ch,'half')=='unmatched' and w in m.block_marks(R,'main',bid,ch)
       and Jp.get('landed') is not None and Jp['states'][oid(St)][0]=='waived' and inert_ok(b))
    # ---- draft 23, from round 3 on draft 22: at the pin a report is also judged with the blocks below read as final, and
    # matched only if every judgment made of it is open; a pin only closes (P265)
    # A690 (round 3's R1): b1 pinned matched by a checkpoint P1, so final; s0 then reports b1 naming nothing from a reach
    # without b1's report or P1, and lands p past S from a reach without P1. Nothing revoked, nothing left out that changed
    # an entry: judged at its own pin with b1 as final, S binds p, unmatched
    b,g0,g,p1,before=two(); m=b.m; k1=b.land(s1,p1); p=b.propose(s2,[('a',None,1)]); b.say(s2,p,'approve'); P1=b.land(s2,None,change=[],X='charter')
    g1=b.put(g,'block',dict(m.E[k1].body,proposal=None),seen=before); j=b.land(s0,p,seen=[x for x in b.all() if not (m.reach[x]>>P1)&1]); P2=b.land(s2,None,change=[],X='charter')
    ok('A690 a final block\'s standing obligation escaped by leaving out its pin: unmatched at the landing\'s pin, p not carried out',
       None not in (k1,P1,g1,j,P2) and not (m.reach[j]>>P1)&1 and (b.status(k1),b.status(j))==('matched','unmatched') and 'landed' not in b.judge(p) and inert_ok(b))
    # A691 (round 3's R2): the same on another orderer's block: s1 lands p1 honestly; s0's throwaway share reports it naming
    # nothing from a reach without that report; s0 lands p reading both; the share revoked; a checkpoint. And with a
    # revoked key instead: s3's share, revoked before, reports b1 from a reach without the revocation, and s0 lands p from
    # a reach without the revocation either. Unmatched both ways
    b,g0,g,p1,before=two(); m=b.m; k1=b.land(s1,p1); g1=b.put(g,'block',dict(m.E[k1].body,proposal=None),seen=before)
    p=b.propose(s2,[('a',None,1)]); b.say(s2,p,'approve'); j=b.land(s0,p); rv=b.put(g0,'unshare',dict(of=g,honor={})); pin=b.land(s2,None,change=[],X='charter')
    ok('A691 a throwaway report of another orderer\'s block, revoked after the landing above: unmatched at its pin',None not in (k1,g1,j,rv,pin) and (b.status(k1),b.status(j))==('matched','unmatched') and inert_ok(b))
    b=BookR(genesis(dict(seats,s3=EVERY),{'charter':C1,'main':MM})); m=b.m; k=b.put(S('s3'),'share',dict(acts=EVERY,may=False,max=None,at=None))
    p1=b.propose(s2,[('x',None,1)],obliges=(St,)); b.say(s2,p1,'approve'); b.evidence(s1,St,'pass',p1,[]); before=b.all(); rv=b.put(S('s3'),'unshare',dict(of=k,honor={}))
    k1=b.land(s1,p1,seen=before); g1=b.put(k,'block',dict(m.E[k1].body,proposal=None),seen=before)
    p=b.propose(s2,[('a',None,1)],seen=before+[k1]); b.put(s2,'ruling',dict(target=p,say='approve'),seen=before+[k1,p])
    j=b.land(s0,p,seen=[x for x in b.all() if not (m.reach[x]>>rv)&1]); pin=b.land(s2,None,change=[],X='charter')
    ok('A691 a revoked key\'s backdated report of b1 opens nothing: at the pin b1 is final matched and S binds p: unmatched',None not in (k,rv,k1,g1,p,j,pin) and (b.status(k1),b.status(j))==('matched','unmatched') and inert_ok(b))
    # A692 (round 3's R3): carried out once. s1 lands p1 (b1); s0's throwaway share reports b1 naming nothing, so p1 is open
    # again in s0's reach; s1 lands a revert (b2); s0 lands p1 again (b3); the share revoked; a checkpoint. b1 final
    # matched carries p1 out, so b3, judged again with it as final, is unmatched. And the post-pin form: b1 and b2 pinned
    # first, the report naming nothing signed after, never revoked, s0 leaving out the pin
    def twice(post=False):
        b=BookR(genesis(seats,{'charter':C1,'main':C1})); m=b.m; g0=b.put(s0,'share',dict(acts=EVERY,may=True,max=None,at=None)); g=b.put(g0,'share',dict(acts=EVERY,may=False,max=None,at=None))
        p1=b.propose(s2,[('x',None,1)]); b.say(s2,p1,'approve'); before=b.all(); k1=b.land(s1,p1); g1=None if post else b.put(g,'block',dict(m.E[k1].body,proposal=None),seen=before)
        q=b.propose(s2,[('x',1,None)]); b.say(s2,q,'approve'); k2=b.land(s1,q); P=None
        if post: P=b.land(s2,None,change=[],X='charter'); g1=b.put(g,'block',dict(m.E[k1].body,proposal=None),seen=before)
        k3=b.land(s0,p1,seen=[x for x in b.all() if P is None or not (m.reach[x]>>P)&1]); rv=None if post else b.put(g0,'unshare',dict(of=g,honor={}))
        pin=b.land(s2,None,change=[],X='charter'); R=b.R(); ch=b.ch(); c=m.chain(R,'main',ch)[0]
        n=sum(1 for h,x in enumerate(c[1:],1) if m.status(R,'main',x,ch)=='matched' and any(m.E[j].body['proposal']==p1 for j in m.reports(x,h,R,'main',ch)))
        return None not in (g1,k1,k2,k3,pin) and (post or rv is not None),tuple(b.status(k) for k in (k1,k2,k3)),n
    for post in (False,True):
        ok_,st,n=twice(post)
        ok('A692 carried out once, %s: b3 unmatched at its pin, one matched block naming p1'%('after the pin, by leaving it out' if post else 'through a revoked throwaway report'),ok_ and st==('matched','matched','unmatched') and n==1)
    # A693 (round 3's R4): a landing that left out a charter block adding O2, met there: matched; the landed decision shows
    # its landing report's own judgment, without O2; the pin's synced judgment, which holds O2, is in the block's status
    # (P267)
    O2=ob('main','',None,('test',)); b=BookR(genesis(seats,{'charter':C1,'main':MM})); m=b.m; p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); before=b.all()
    e=b.evidence(s2,O2,'pass',p,[]); q=b.propose(s2,[('oblige/1',None,('oblige',O2))],X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter')
    j=b.land(s0,p,seen=before); pin=b.land(s2,None,change=[],X='charter'); R=b.R(); ch=b.ch(); bid=m.valid[j][0]; js=dict(m.pin_judgments(m.reports(bid,1,R,'main',ch),'main',1,ch))
    ok('A693 the landed decision shows the landing report\'s own judgment; the obligation the pin added is in the pin\'s judgment of it, met',
       None not in (c,e,j,pin) and b.status(j)=='matched' and 'landed' in b.judge(p) and oid(O2) not in b.judge(p)['states'] and js[j]['states'][oid(O2)][0]=='met' and inert_ok(b))
    # A697 (round 3's R5): what a key signs after a landing changes the block's own first reports, until its first pin fixes
    # them: a throwaway share's report of b naming nothing, signed after the landing from a reach without its report, sinks
    # it; the same report signed beside it, then revoked, frees it. No charter block is left out (P265's wording)
    def own_reports(sink):
        b=BookR(genesis(seats,{'charter':C1,'main':C1})); m=b.m; g0=b.put(s0,'share',dict(acts=EVERY,may=True,max=None,at=None)); g=b.put(g0,'share',dict(acts=EVERY,may=False,max=None,at=None))
        p=b.propose(s2,[('a',None,1)]); b.say(s2,p,'approve'); before=b.all()
        if sink: k=b.land(s1,p); pre=b.status(k); x=b.put(g,'block',dict(m.E[k].body,proposal=None),seen=before); y=0
        else: k=b.land(s1,p,seen=before); x=b.put(g,'block',dict(m.E[k].body,proposal=None),seen=before); pre=b.status(k); y=b.put(g0,'unshare',dict(of=g,honor={}))
        pin=b.land(s2,None,change=[],X='charter'); left=[c for c in m.path(b.ch())[1:] if not (m.reach[k]>>c.at)&1 and c.at!=pin]
        return None not in (k,x,y,pin) and not left,pre,b.status(k)
    for sink,want in ((True,('matched','unmatched')),(False,('unmatched','matched'))):
        ok_,pre,post=own_reports(sink)
        ok('A697 a report of the block itself, signed after its landing, %s it through its first reports, no charter block left out'%('sinks' if sink else 'revoked, frees'),ok_ and (pre,post)==want)
    # A698: the synced judgment reads the blocks below as final, not as its set has them. b1, under count 1, lands p1 (S);
    # a throwaway report of b1 naming nothing; s1 lands p2 in S's region with two approvals, from a reach holding both
    # reports: b1 unmatched there, so S binds nothing. A charter block, by s3, which holds the throwaway's revocation and
    # not b1, tightens main to count 2. The checkpoint: b1, left out of that tightening, unmatched, final; b2's synced set
    # holds the revocation, so b1 is matched as that set has it, where S would bind; as final it is unmatched: matched
    S3=S('s3'); b=BookR(genesis(dict(seats,s3=EVERY),{'charter':C1,'main':MM})); m=b.m
    g0=b.put(s0,'share',dict(acts=EVERY,may=True,max=None,at=None)); g=b.put(g0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p1=b.propose(s0,[('x',None,1)],obliges=(St,)); b.say(s0,p1,'approve'); b.evidence(s2,St,'pass',p1,[]); before=b.all()
    k1=b.land(s0,p1,seen=before); g1=b.put(g,'block',dict(m.E[k1].body,proposal=None),seen=before)
    p2=b.propose(s1,[('a',None,1)]); b.say(s2,p2,'approve'); b.say(s1,p2,'approve'); own=b.all()
    rv=b.put(g0,'unshare',dict(of=g,honor={}),seen=[x for x in b.all() if x not in (k1,g1) and not (m.reach[x]>>k1)&1 and not (m.reach[x]>>g1)&1])
    nk=lambda: [x for x in b.all() if not (m.reach[x]>>k1)&1]
    q=b.propose(S3,[('rule/main',('rule',MM),('rule',M2))],X='charter',seen=nk()); b.put(S3,'ruling',dict(target=q,say='approve'),seen=nk()); c=b.land(S3,q,X='charter',seen=nk())
    j2=b.land(s1,p2,seen=own); pin=b.land(s2,None,change=[],X='charter'); R=b.R(); ch=b.ch(); evs=m.reports(m.valid[j2][0],2,R,'main',ch)
    ok('A698 a synced judgment reads a block below as final, not as its set has it: b1 unmatched at its pin, b2 matched, its synced judgment open',
       None not in (g1,rv,c,j2,pin) and (m.reach[c]>>rv)&1 and not (m.reach[c]>>k1)&1 and (b.status(k1),b.status(j2))==('unmatched','matched')
       and [J['open'] for _,J in m.pin_judgments(evs,'main',2,ch)]==[True] and inert_ok(b))
    # A699 (round 4's L1): a first report of the block below added after an honest synced landing, not one that drops. s1
    # lands p1 (b1, x=1, no obligation), then p (b2, a=1), synced: b1 matched in b2's reach, nothing binds p. After, s0
    # signs from the reach before b1's report px, the same change with a standing obligation Sx on every name, its approval,
    # a pass on Sx, and a report of b1 naming px: a first report, matched. At the checkpoint b1 is matched with first reports
    # {k1, g1}, reads otherwise as final, Sx binds p, unmet: b2 unmatched, a liveness limit beside A680 (P270). Its second
    # form: the late report names py, an honest duplicate made before b1, landed again at b3 after a revert: b1 carried py
    # out already (its first clause), so b3 is unmatched before the pin and after it, and b1 and b2 stay matched
    Sx=ob('main','',None,('test',),standing=True,q='late'); b=BookR(genesis(seats,{'charter':C1,'main':MM})); m=b.m
    p1=b.propose(s2,[('x',None,1)]); b.say(s2,p1,'approve'); before=b.all(); k1=b.land(s1,p1)
    p=b.propose(s2,[('a',None,1)]); b.say(s2,p,'approve'); j=b.land(s1,p); pre=(b.status(k1),b.status(j))
    px=b.propose(s0,[('x',None,1)],seen=before,obliges=(Sx,)); a=b.put(s0,'ruling',dict(target=px,say='approve'),seen=before+[px])
    e=b.evidence(s0,Sx,'pass',px,[],base=G,seen=before+[px,a]); g1=b.put(s0,'block',dict(m.E[k1].body,proposal=px),seen=before+[px,a,e])
    pin=b.land(s2,None,change=[],X='charter'); R=b.R(); ch=b.ch(); left=[c for c in m.path(ch)[1:] if not (m.reach[j]>>c.at)&1 and c.at!=pin]
    ok('A699 a first report of the block below added after an honest synced landing, naming a duplicate with a standing obligation: b2 unmatched at its pin',
       None not in (p1,k1,p,j,px,a,e,g1,pin) and not left and pre==('matched','matched') and sorted(m.reports(m.valid[k1][0],1,R,'main',ch))==sorted([k1,g1])
       and (b.status(k1),b.status(j))==('matched','unmatched') and inert_ok(b))
    b=BookR(genesis(seats,{'charter':C1,'main':C1})); m=b.m
    p1=b.propose(s2,[('x',None,1)]); b.say(s2,p1,'approve'); py=b.propose(s2,[('x',None,1)]); b.say(s2,py,'approve'); before=b.all()
    k1=b.land(s1,p1); q=b.propose(s2,[('x',1,None)]); b.say(s2,q,'approve'); k2=b.land(s1,q); k3=b.land(s1,py); pre=tuple(b.status(k) for k in (k1,k2,k3))
    g1=b.put(s0,'block',dict(m.E[k1].body,proposal=py),seen=before); pin=b.land(s2,None,change=[],X='charter')
    ok('A699 the late report names an honest duplicate landed again: carried out by b1 already, its landing closed before the pin and after',
       None not in (p1,py,k1,q,k2,k3,g1,pin) and pre==('matched','matched','unmatched') and tuple(b.status(k) for k in (k1,k2,k3))==pre and inert_ok(b))
    # A741 (round 4's comparison, H1): a block below read as final has its marks as fixed at its first pin (P274). p1
    # carries S (region a) with a pass; s1 waives T, a main obligation not yet in force, on p1; the charter adds T, seeing
    # the waiver; s0 lands p1 (b1) from before the waiver and that block; a checkpoint P1 pins b1, whose synced judgment
    # is open only through the waiver: b1 matched, unmatched bare, marked by the waiver. s1 lands p2, changing a, from a
    # reach holding b1's report but not the charter block, the waiver or P1; a checkpoint. b2's judgment with b1 as final
    # is closed by S, open bare, and names the waiver, which b2's marks hold; draft 24 as first written read b1's marks
    # in b2's own reach, where P1 isn't, and named nothing. With a pass on S for p2 that judgment is open, unmarked
    Th=ob('main','',None,('review',),q='T'); Sh=ob('main','a','a\0',('test',),standing=True,q='S')
    for met in (False,True):
        b=BookR(genesis(seats,{'charter':C1,'main':MM})); m=b.m
        p1=b.propose(s2,[('x',None,1)],obliges=(Sh,)); b.say(s2,p1,'approve'); b.evidence(s2,Sh,'pass',p1,[]); before=b.all()
        w=b.say(s1,p1,'waive',ob=oid(Th)); q=b.propose(s2,[('oblige/T',None,('oblige',Th))],X='charter'); b.say(s2,q,'approve'); c=b.land(s2,q,X='charter')
        j1=b.land(s0,p1,seen=before); P1=b.land(s2,None,change=[],X='charter'); st=before+[j1]
        p2=b.propose(s1,[('a',None,1)],seen=st); a=b.put(s1,'ruling',dict(target=p2,say='approve'),seen=st+[p2])
        e=b.evidence(s1,Sh,'pass',p2,[],seen=st+[p2,a]) if met else None
        j2=b.land(s1,p2,seen=st+[p2,a]+([e] if met else [])); P2=b.land(s2,None,change=[],X='charter'); R=b.R(); ch=b.ch()
        b1_,b2_=m.valid[j1][0],m.valid[j2][0]; fin=[(J['open'],J['bare'],set(J['mark'])) for _,J in m.own_pinned(m.reports(b2_,2,R,'main',ch),'main',2,ch)]
        ok('A741 a block below read as final has its marks as fixed at its pin: %s'%('with a pass on S, the judgment as final open and unmarked' if met else 'the judgment as final closed, open bare, naming the waiver'),
           None not in (w,c,j1,P1,p2,j2,P2) and (m.status(R,'main',b1_,ch),m.bstatus(R,'main',b1_,ch))==('matched','unmatched') and w in m.block_marks(R,'main',b1_,ch)
           and fin==([(True,True,set())] if met else [(False,True,{w})]) and (w in m.block_marks(R,'main',b2_,ch))==(not met) and inert_ok(b))
    # A750 to A759, kernel version 3 (P281 to P289): a share lists obligations, and every proposal under it, or under a
    # share below it, carries those that touch its change from admission. A756, A757 and A769 are about versions, which
    # the model doesn't tell apart: the kernel's case tests hold them.
    Tz=ob('main','a','z',('test',),q='T3'); Ub=ob('main','b','b\0',('review',),q='U3'); Tc=ob('charter','commons/','commons0',('review',),q='Tc')
    def shared(*lists,may=True):
        b=BookR(genesis(seats,{'charter':C1,'main':MM})); g=[s0]
        for i,l in enumerate(lists): g.append(b.put(g[-1],'share',dict(acts=('propose',),may=may or i<len(lists)-1,max=None,at=None,obliges=l)))
        return b,g[1:]
    b,(k,)=shared((Tz,)); m=b.m
    p=b.propose(k,[('b',None,1)]); a=b.say(s1,p,'approve'); J0=b.judge(p); early=b.all(); lone=b.land(s1,p); R0=b.R()
    e=b.evidence(s1,Tz,'pass',p,base=G,seen=early); J1=b.m.judge(p,functools.reduce(lambda x,y: x|y,[m.reach[i] for i in early+[e] if i is not None],0))
    b2,(k2,)=shared((Tz,)); p2=b2.propose(k2,[('b',None,1)]); b2.say(s1,p2,'approve'); e2=b2.evidence(s1,Tz,'pass',p2); j=b2.land(s1,p2)
    ok('A750 a proposal under a share is bound by its list from admission, with no obligation event: closed, then open once met; landed only then',
       None not in (k,p,a,e,j,lone,e2) and not any(e_.kind=='obligation' for e_ in m.E if e_ is not None) and J0['states'].get(oid(Tz),(None,))[0]=='unmet' and not J0['open']
       and J1['open'] and J1['states'].get(oid(Tz),(None,))[0]=='met' and m.status(R0,'main',m.valid[lone][0],m.line(R0))=='unmatched' and b2.status(j)=='matched' and inert_ok(b) and inert_ok(b2))
    b,(k,k2)=shared((Tz,),(Ub,)); m=b.m
    p1=b.propose(k2,[('b',None,1)]); p2=b.propose(k2,[('c',None,1)]); p3=b.propose(k,[('b',None,2)])
    ok('A751 shares chain: the share below carries its parent\'s list and its own, each where it touches the change',
       None not in (k,k2,p1,p2,p3) and set(b.judge(p1)['states'])=={oid(Tz),oid(Ub)} and set(b.judge(p2)['states'])=={oid(Tz)} and set(b.judge(p3)['states'])=={oid(Tz)})
    b,(k,)=shared((Tz,)); m=b.m
    p=b.propose(k,[('b',None,1)]); a=b.say(s1,p,'approve'); wv=b.say(s1,p,'waive',ob=oid(Tz)); J=b.judge(p)
    ok('A752 a waiver of a share\'s obligation: open and marked by it; closed bare',
       None not in (p,a,wv) and J['states'].get(oid(Tz),(None,None))[:2]==('waived','unmet') and J['open'] and not J['bare'] and wv in J['mark'] and inert_ok(b))
    St3=ob('main','a','z',('test',),standing=True,q='S3')
    b=Book(genesis(seats,{'charter':C1,'main':MM})); k_st=b.put(s0,'share',dict(acts=('propose',),may=False,max=None,at=None,obliges=(St3,)))
    k_empty=b.put(s0,'share',dict(acts=('propose',),may=False,max=None,at=None,obliges=()))
    old=globals()['Book'](genesis(seats,{'charter':C1,'main':MM}),lambda g_,e_: M(g_,e_,kernels=(1,2)))
    k_old=old.put(s0,'share',dict(acts=('propose',),may=False,max=None,at=None,obliges=(Tz,))); k_plain=old.put(s0,'share',dict(acts=('propose',),may=False,max=None,at=None))
    ok('A753 a share listing a standing definition or an empty list is no event; nor one listing any on a ledger that lists only 1 and 2',
       (k_st,k_empty,k_old)==(None,)*3 and k_plain is not None and all(g not in b.m.grants for g in range(len(b.m.E)) if b.m.E[g] is None))
    b,(k,)=shared((Tz,)); m=b.m
    p=b.propose(k,[('b',None,1)]); a=b.say(s1,p,'approve'); u=b.put(s0,'unshare',dict(of=k,honor={k:p})); J=b.judge(p)
    ok('A754 a revoked share\'s proposal, honored, is still bound by its list',None not in (p,a,u) and oid(Tz) in J['states'] and not J['open'])
    b=BookR(genesis(seats,{'charter':C1,'main':MM})); m=b.m; k=b.put(s0,'share',dict(acts=('propose',),may=False,max=None,at=None,obliges=(Tc,)))
    q1=b.propose(k,[('commons/side',None,('commons',))],X='charter'); q2=b.propose(s1,[('commons/side',None,('commons',))],X='charter')
    ok('A755 on the charter a share\'s list binds its own charter proposals only, and the genesis needs no second waiver for it',
       None not in (k,q1,q2) and oid(Tc) in b.judge(q1)['states'] and oid(Tc) not in b.judge(q2)['states'] and m.fit)
    b,(k,)=shared((Tz,)); m=b.m
    p=b.propose(k,[('b',None,1)]); a=b.say(s1,p,'approve'); e=b.evidence(s2,Tz,'pass',p)
    o=b.put(s1,'obligation',{'target':p,'def':Tz}); J=b.judge(p)
    ok('A758 and A759 evidence cites a share\'s obligation it alone defines, as A752\'s waiver does; an obligation event with its definition adds nothing',
       None not in (p,a,e,o) and list(J['states']).count(oid(Tz))==1 and J['states'].get(oid(Tz),(None,))[0]=='met' and J['open'] and J['bare'])
    # A786, B2 of K1's first round: a citer whose reach defines T only through a share's list cites a revoked grant's
    # fail toward T, as D9's citer that never saw the obligation can't (P362)
    b,(k,)=shared((Tz,)); m=b.m
    p=b.propose(k,[('b',None,1)]); fk=b.put(s0,'share',dict(acts=('evidence/test',),may=True,max=None,at=None)); f=b.evidence(fk,Tz,'fail',p,seen=[p,fk])
    c=b.put(s1,'ruling',dict(target=p,say='approve'),seen=[f]); u=b.put(s0,'unshare',dict(of=fk,honor={}),seen=[p])
    ok("A786 a share's list defines an obligation for citing: a revoked grant's fail toward it, cited, stays closing",
       None not in (p,fk,f,c,u) and b.m.level(f,b.R())>=1 and b.state(p,Tz)[0]=='refuted' and not b.judge(p)['open'])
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
    def span_rules(s,p,ch):
        """Every rule/<commons> entry on the line from where p was made to ch; None if one is absent anywhere there."""
        X=s.m.E[p].body['commons']; chP=s.made_at(p); c=ch; out=[]
        while True:
            out.append(c.state.get('rule/'+X))
            if c is chP or c.up is None: break
            c=c.up
        return None if None in out else out[::-1]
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
    def obligations(s,p,R,ch,below=None,bare=False):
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
        out.update({oid(d):d for d in chain_list(m,p) if hits(d)})             # its share chain's, from admission (P283)
        if X=='charter': return out
        for j in bits(R):
            e=m.E[j]
            if e.kind=='obligation' and m.level(j,R,ch)>0:
                d=e.body['def']
                if hits(d) and (e.body['target']==p or e.body['target'] is None and not free(d)): out[oid(d)]=d
        st=(lambda x: s.bst(R,X,x,ch)) if bare else (lambda x: m.status(R,X,x,ch))
        done=[m.E[k].body['proposal'] for h,x in enumerate(m.chain(R,X,ch)[0][1:below],1) if st(x)=='matched' for k in m.reports(x,h,R,X,ch)] if X in ch.pins else []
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
    def reaches(s,t,d,p,R,V):
        """Whether a set-aside of evidence t is an own ruling of obligation d's state for p on V (section 4, P154): t is on
        p, or made on V or carrying there, or a fail contradicting a pass that carries there."""
        m=s.m; b=m.E[t].body; x=D(d)
        if b['p']==p: return True
        if V is None: return False
        get=lambda W,of: W[1] if of is None else W[2].get(of)
        cut=lambda M,lo,hi,v: {n:(y if v=='full' else 1) for n,y in M.items() if inr(n,lo,hi)}
        def sl(j):
            e=m.E[j]; bj=e.body
            return [q[:4] for q in bj['slices']] if 'narrow/'+bj['kind'] in m.grants[e.under]['acts'] and bj['slices'] else [(None,'',None,'full')]+[(Y,'',None,'full') for Y in x['reads']]
        carry=lambda j,W: not m.E[j].body.get('unpinned') and all(get(m.ats[j],of) is not None for of,_,_,_ in sl(j)) and all(get(W,of) is not None and cut(get(m.ats[j],of),lo,hi,v)==cut(get(W,of),lo,hi,v) for of,lo,hi,v in sl(j))
        on=lambda j,W: m.ats[j][0]==W[0] and m.ats[j][1]==W[1] and all(W[2].get(Y)==M for Y,M in m.ats[j][2].items())
        if on(t,V) or carry(t,V): return True
        passes=[k for k in bits(R) if k!=t and m.E[k].kind=='evidence' and m.E[k].body['ob']==b['ob'] and m.E[k].body['result']=='pass' and not on(k,V) and carry(k,V)]
        return b['result']=='fail' and any(carry(k,m.ats[t]) or carry(t,m.ats[k]) for k in passes)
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
        if r[0]=='met': return all(v[0 if ruled else 1] in('met','waived',None) for v in st.values())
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
    def bare_ok(s,j,X,h):
        """A first report matched bare: it names a proposal of X for exactly its change, open bare in its own reach."""
        m=s.m; p=m.E[j].body['proposal']
        if p is None or m.E[p].kind!='proposal' or m.E[p].body['commons']!=X or m.E[p].body['change']!=m.E[j].body['change']: return False
        r=m.reach[j]&~(1<<j); return s.judge(p,r,m.line(r),h)[2]
    def bst(s,R,X,b,ch):
        """A block's status with every waiver and set-aside left out, read off the text: the first reports' own judgments
        read here, the pin's re-judgments as the model makes them, each by its bare result (P250)."""
        m=s.m; h=len(m.back(b))-1; evs=m.reports(b,h,R,X,ch)
        if not(evs and all(s.bare_ok(j,X,h) for j in evs)): return 'uncertified' if evs and not any(m.valid[j][2] for j in evs) else 'unmatched'
        js=m.pin_judgments(evs,X,h,ch)
        return 'unmatched' if any(J is None or J!='held' and not J['bare'] for _,J in js) else 'held' if any(J=='held' for _,J in js) else 'matched'
    def done(s,p,X,R,ch,below,bare):
        m=s.m
        if X=='charter' or X not in ch.pins: return m.done(p,X,R,ch,below)
        q=m.E[p].body['change']
        for h,b in enumerate(m.chain(R,X,ch)[0][1:below],1):
            if m.body[b]['change']!=q or (s.bst(R,X,b,ch) if bare else m.status(R,X,b,ch))!='matched': continue
            if not any(k in m.valid and m.valid[k][0]==b and (m.reach[p]>>k)&1 for k in bits(R)) or any(m.E[k].body['proposal']==p for k in m.reports(b,h,R,X,ch)): return True
        return False
    def judge(s,p,R,ch,below=None,here=False):
        key=('pj',p,R,ch.at,below,here)
        if key not in s.memo: s.memo[key]=s.judge_(p,R,ch,below,here)
        return s.memo[key]
    def judge_(s,p,R,ch,below,here):
        m=s.m; X=m.E[p].body['commons']
        if below is None and not here:                                         # each side keeps the judgment of its own landing
            if X=='charter': mine=mineb=[(c.reach&~(1<<c.at),c.up,None) for c in m.path(ch)[1:] if m.E[c.at].body['proposal']==p]
            else:
                land=lambda ok: [(m.reach[k]&~(1<<k),m.line(m.reach[k]&~(1<<k)),h) for h,x in enumerate(m.chain(R,X,ch)[0][1:],1) if ok(x) for k in sorted(m.reports(x,h,R,X,ch)) if m.E[k].body['proposal']==p] if X in ch.pins else []
                mine=land(lambda x: m.status(R,X,x,ch)=='matched'); mineb=land(lambda x: s.bst(R,X,x,ch)=='matched')
            if mine and mine[:1]==mineb[:1]: return s.judge(p,*mine[0])[0],False,False
            if mine or mineb:
                here_=s.judge(p,R,ch,None,True); Jr=s.judge(p,*mine[0]) if mine else here_; Jb=s.judge(p,*mineb[0]) if mineb else here_
                return {i:(Jr[0][i][0] if i in Jr[0] else None,Jb[0][i][1] if i in Jb[0] else None) for i in set(Jr[0])|set(Jb[0])},(False if mine else Jr[1]),(False if mineb else Jb[2])
        rules=s.span_rules(p,ch); V=s.version(p,R,ch,below)
        if V is None: return {},False,False
        A=s.asides(R,ch); st={}; obs=s.obligations(p,R,ch,below); obb=s.obligations(p,R,ch,below,True)
        for i in set(obs)|set(obb):
            d=obs.get(i,obb.get(i))
            w=any(m.E[j].kind=='ruling' and m.E[j].body['say']=='waive' and m.E[j].body['target']==p and m.E[j].body['ob']==i and m.level(j,R,ch)==2 for j in bits(R))
            st[i]=(s.state(d,p,R,ch,V,set(A),w)[0] if i in obs else None,s.state(d,p,R,ch,V,set(),False)[0] if i in obb else None)
        if rules is None or m.level(p,R,ch)<2: return st,False,False
        return st,not s.done(p,X,R,ch,below,False) and all(s.holds(r[1],p,R,ch,st,True) for r in rules),not s.done(p,X,R,ch,below,True) and all(s.holds(r[1],p,R,ch,st,False) for r in rules)
# ---- random worlds
NAMES=('a','b','b1','b2','c','x','y')
def chain_list(m,p):
    """Every definition the shares p was signed under list, read off the events: its grant, that share's grant, and on up
    to the seat (P283)."""
    out=[]; g=m.E[p].under
    while not isinstance(g,tuple): out+=list(m.E[g].body.get('obliges',())); g=m.E[g].under
    return out
def share_ob(r):
    """A definition a share lists: never standing (P284), on main mostly, on the charter sometimes (P285)."""
    x=D(rand_ob(r,'charter' if r.random()<.15 else 'main')); x['standing']=False; return tuple(sorted(x.items()))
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
    def put(s,u,kind,body,K=None,fork=False):
        if not hasattr(s,'r3'): s.r3=random.Random(repr(s.r.getstate()[1][:8]))   # its own draws: worlds whose shares list none grow as before
        r=s.r3
        if kind=='share' and 'obliges' not in body and r.random()<.4:          # version 3: a share lists obligations (P281)
            k=r.random()
            body=dict(body,obliges=() if k<.02 else (tuple(sorted(dict(D(share_ob(r)),standing=True).items())),) if k<.04 else tuple(share_ob(r) for _ in range(r.randint(1,2))))
        return super().put(u,kind,body,K,fork)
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
    def offer(s,A,c,gs,stand=False):
        """A proposal on main, from A, with honest evidence toward each obligation, most of the time, and every approval
        that may be given; stand: perhaps with a standing obligation of its own over every name (round 1's A1, A2)."""
        r,m=s.r,s.m; ch=m.line(A); head=m.chain(A,'main',ch)[0][-1]; cur=m.manifest(head)
        change=tuple(sorted({n:(n,cur.get(n),r.choice([q for q in (1,2,3,4) if q!=cur.get(n)])) for n in r.sample(NAMES,r.choice([1,1,2]))}.values()))
        a=[g for g in gs if 'propose' in m.grants[g]['acts']]
        if not a: return None
        own=(ob('main','',None,kinds=('test',),standing=True),) if stand and r.random()<.5 else ()
        p=s.put(r.choice(a),'proposal',dict(commons='main',change=change,obliges=own,base=root_of(cur)),A)
        if p is None: return None
        K=A|m.reach[p]
        for d in m.obligations(p,K,ch).values():
            ev=[g for g in gs if any(a_.startswith('evidence/') for a_ in m.grants[g]['acts'])]
            if r.random()<.8 or d in own:
                for g in r.sample(ev,min(len(ev),D(d)['t']+1)): s.evidence(g,p,d,K)
        for g in gs:
            if 'rule' in m.grants[g]['acts'] and r.random()<.75: s.put(g,'ruling',dict(target=p,say='approve'),m.on(s.main())|m.reach[p])
        return p
    def support(s,q,K,gs,seat):
        """Every grant but those of one seat gives honest evidence toward the obligations on a charter proposal, and
        approves it, from K; gives K with all of that."""
        r,m=s.r,s.m; out=K; ch=m.line(K); mine=lambda g: m.grants[g]['path'][0]==seat
        for d in m.obligations(q,K,ch).values():
            ev=[g for g in gs if not mine(g) and any(a_.startswith('evidence/') for a_ in m.grants[g]['acts'])]
            for g in r.sample(ev,min(len(ev),D(d)['t']+1)):
                i=s.evidence(g,q,d,K)
                if i is not None: out|=m.reach[i]
        for g in gs:
            if not mine(g) and r.random()<.9:
                i=s.put(g,'ruling',dict(target=q,say='approve'),K)
                if i is not None: out|=m.reach[i]
        return out
    def tighten(s,ch):
        """A charter change that tightens main's rule: it must hold, and so must one more approval, or an obligation."""
        r=s.r; cur=ch.state.get('rule/main'); extra=r.choice([('count','approve',ALL,r.randint(2,5),()),('count','approve',ALL,r.randint(2,5),()),('count','approve',ALL,r.randint(2,5),()),('met',),('none','veto',ALL,())])
        return (('rule/main',cur,('rule',('all',cur[1],extra) if cur else extra)),)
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
    def agent(s):
        """An intent's agent (A770): a live seat shares `propose` listing obligations, perhaps on to a share below adding
        its own; the agent proposes on main, others give evidence toward what binds it and approve, and someone lands it.
        Drawn from its own stream, so the worlds' other draws are as before."""
        r,m=s.r,s.m; c=s.main(); A=m.on(c); gs,_=s.live(c)
        seats=[g for g in gs if isinstance(g,tuple) and m.grants[g]['may'] and 'propose' in m.grants[g]['acts']]
        if not seats: return
        u=r.choice(seats); k=s.put(u,'share',dict(acts=('propose',),may=True,max=None,at=None,obliges=tuple(share_ob(r) for _ in range(r.randint(1,2)))),s.join(u,A))
        if k is None: return
        if r.random()<.5: k=s.put(k,'share',dict(acts=('propose',),may=False,max=None,at=None,obliges=(share_ob(r),) if r.random()<.7 else ()),A|m.reach[k]) or k
        if 'obliges' in m.E[k].body and not m.E[k].body['obliges']: return
        K=A|m.reach[k]; ch=m.line(K)
        if ch is None or 'main' not in ch.pins: return
        cur=m.manifest(m.chain(K,'main',ch)[0][-1]); n=r.choice(NAMES)
        change=((n,cur.get(n),r.choice([q for q in (1,2,3,4) if q!=cur.get(n)])),)
        p=s.put(k,'proposal',dict(commons='main',change=change,obliges=(),base=root_of(cur)),K)
        if p is None: return
        K|=m.reach[p]
        for d in m.obligations(p,K,ch).values():
            ev=[g for g in gs if any(a_.startswith('evidence/') for a_ in m.grants[g]['acts'])]
            if ev and r.random()<.85: i=s.evidence(r.choice(ev),p,d,K); K|=m.reach[i] if i is not None else 0
        for g in gs:
            if 'rule' in m.grants[g]['acts'] and r.random()<.8:
                i=s.put(g,'ruling',dict(target=p,say='approve'),K)
                if i is not None: K|=m.reach[i]
        o=[g for g in gs if 'order' in m.grants[g]['acts']]
        if o and r.random()<.8:
            b=s.body('main',K,p,change)
            if b: s.put(r.choice(o),'block',b,K)
    def step(s,bad=True):
        r=s.r
        if hasattr(s,'r3') and s.r3.random()<.06:
            s.r,keep=s.r3,s.r
            try: return s.agent()
            finally: s.r=keep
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
RANK={'met':2,'waived':2,None:2,'unmet':1,'refuted':0,'disputed':0}
def statuses(m,P,R,c,St,bad,w,judge=None):
    """Every block's status read again off the text (blocks section 5, P250): by its first reports' own judgments, and at
    its first pin each first report naming a proposal of its commons that left out a charter block changing an entry,
    judged again as if its maker had also cited the last of them, whatever the rule. judge(P,p,Rs,ch,h,j): open or not,
    read off the text."""
    judge=judge or (lambda P_,p,Rs,lR,h,j: P_.judge(p,Rs,lR,h)[1])
    BS.statuses(m,R,c,St,bad,w,lambda p,Rs,lR,h,j: judge(P if not m.forced else type(P)(m),p,Rs,lR,h,j))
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
def below_world(M,r):
    """A world for rulings below: proposals in turn, each with standing obligations of its own at random, waived, passed,
    failed or set aside at random, landed or not, some by an orderer that left something out, some with a co-report."""
    four={'s%d'%i:EVERY for i in range(4)}; seats=[S('s%d'%i) for i in range(4)]; C1=('count','approve',ALL,1,())
    SOS=[ob('main','b','c',kinds=('review',),standing=True),ob('main','a','b',kinds=('review',),standing=True),ob('main','',None,kinds=('review',),standing=True,q='all')]
    rule=r.choice([('all',C1,('met',)),('all',C1,('none','veto',ALL,()),('met',))])
    b=Book(genesis(four,{'charter':C1,'main':rule},[T] if r.random()<.6 else []),M); m=b.m; made=[]
    for _ in range(r.randint(2,5)):
        u=r.choice(seats); ch=tuple((n,None,r.randint(1,3)) for n in sorted(r.sample(['a','b','b1','c','x'],r.randint(1,2))))
        base=b.head() if r.random()<.8 else G
        try: p=b.propose(u,[(n,m.manifest(m.chain(b.R(),'main',b.ch())[0][-1]).get(n),t) for n,_,t in ch],base=root_of(m.manifest(m.chain(b.R(),'main',b.ch())[0][-1])),obliges=tuple(d for d in SOS if r.random()<.35))
        except (KeyError,TypeError,IndexError,AttributeError): p=None
        if p is None: continue
        made.append(p); obs=list(m.obligations(p,b.R(),b.ch()).values())
        for v in r.sample(seats,r.randint(0,3)): b.say(v,p,'approve')
        for d in obs:
            k=r.random(); v=r.choice(seats)
            try:
                if k<.45: e=b.evidence(v,d,'pass',p,[])
                elif k<.6: e=b.evidence(v,d,'fail',p,[])
                else: e=None
            except (KeyError,TypeError,IndexError,AttributeError): e=None
            if e is not None and r.random()<.3: b.say(r.choice(seats),e,'set-aside')
            if r.random()<.25: b.say(r.choice(seats),p,'waive',ob=oid(d))
        if 'none' in repr(rule) and r.random()<.15:
            x=b.say(r.choice(seats),p,'veto')
            if x is not None and r.random()<.5: b.say(r.choice(seats),x,'set-aside')
        if r.random()<.75:
            keep=b.all() if r.random()<.8 else [j for j in b.all() if r.random()<.85 or j==p]
            try:
                l=b.land(r.choice(seats),p,seen=keep)
                if l is not None and r.random()<.2: b.put(r.choice([x for x in seats if x!=m.E[l].under] or seats),'block',dict(m.E[l].body),keep)
            except (KeyError,TypeError,IndexError,AttributeError,ValueError): pass
    if r.random()<.5:
        try: b.land(r.choice(seats),None,change=[],X='charter')
        except (KeyError,TypeError,IndexError,AttributeError): pass
    return b
def charter_world(M,r):
    """A world for rulings on the charter: charter changes, of rule/main, obligations, lifts and seats made, removed or
    rotated, that land, some only through a waiver of the charter's review or a set-aside of its fail; between them,
    proposals on main, approved and passed by whoever is live, new seats included, some landing."""
    four={'s%d'%i:EVERY for i in range(4)}; C1=('count','approve',ALL,1,()); RV=ob('charter','',None,kinds=('review',))
    SO=ob('main','b','c',kinds=('review',),standing=True); QX=ob('main','a','c',kinds=('test',),q='x')
    rules=[('all',C1,('met',)),('count','approve',ALL,2,()),('all',('by','s0','approve'),('met',)),('all',('count','approve',ALL,1,('author',)),('met',)),
           ('all',('count','approve',ALL,1,()),('none','veto',ALL,()))]
    b=Book(genesis(four,{'charter':('all',C1,('met',)),'main':r.choice(rules)},[RV]+([T] if r.random()<.5 else [])),M); m=b.m
    if not m.fit: return b
    E=(KeyError,TypeError,IndexError,AttributeError,ValueError)
    for step in range(r.randint(3,9)):
        try:
            ch=b.ch(); L=sorted(ch.live.values(),key=repr); u=r.choice(L); k=r.random()
            order=[x for x in L if 'order' in m.grants[x]['acts']] or L
            if k<.5:                                                             # a charter change
                st=ch.state; kind=r.random()
                if kind<.3:
                    x=r.choice(['s4','s5','s1','s2']); change=[('seat/'+x,st.get('seat/'+x),('seat','k%d%s'%(step,x),EVERY))]
                    if 'root/'+x not in st and r.random()<.6: change.append(('root/'+x,None,('root',)))
                elif kind<.42:
                    x=r.choice(['s1','s2','s3'])
                    if 'seat/'+x not in st: continue
                    change=[('seat/'+x,st['seat/'+x],None)]+([('root/'+x,('root',),None)] if 'root/'+x in st else [])
                elif kind<.7: change=[('rule/main',st.get('rule/main'),('rule',r.choice(rules)))]
                elif kind<.85: o='oblige/m%d'%r.randint(0,2); change=[(o,st.get(o),('oblige',r.choice([T,REV,SO,QX])))]
                elif kind>=.95 and hasattr(m,'kernels'): change=[('kernel',st.get('kernel'),('kernel',r.choice(m.kernels)))]   # a model with versions
                else: lf='lifted/'+oid(SO); change=[(lf,st.get(lf),None if lf in st else ('lifted',))]
                change=sorted(c for c in change if c[1]!=c[2])
                if not change: continue
                p=b.propose(u,change,X='charter')
                if p is None: continue
                for v in r.sample(L,r.randint(1,len(L))): b.say(v,p,'approve')
                k2=r.random()
                if k2<.35: b.say(r.choice(L),p,'waive',ob=oid(RV))
                elif k2<.65:
                    e=b.evidence(r.choice(L),RV,'fail',p,[])
                    if e is not None and r.random()<.8: b.say(r.choice(L),e,'set-aside')
                elif k2<.9: b.evidence(r.choice(L),RV,'pass',p,[])
                if r.random()<.85: b.land(r.choice(order),p,X='charter')
            elif k<.9:                                                           # a proposal on main
                cur=m.manifest(m.chain(b.R(),'main',ch)[0][-1])
                change=sorted(c for c in ((n,cur.get(n),r.randint(1,3)) for n in r.sample(['a','b','b1','c','x'],r.randint(1,2))) if c[1]!=c[2])
                if not change: continue
                p=b.propose(u,change,obliges=(SO,) if r.random()<.3 else ())
                if p is None: continue
                for v in r.sample(L,r.randint(0,len(L))): b.say(v,p,'approve' if r.random()<.92 else 'veto')
                for d in m.obligations(p,b.R(),b.ch()).values():
                    q=r.random(); v=r.choice(L)
                    e=b.evidence(v,d,'pass',p,[]) if q<.6 else b.evidence(v,d,'fail',p,[]) if q<.75 else None
                    if e is not None and r.random()<.2: b.say(r.choice(L),e,'set-aside')
                    if r.random()<.15: b.say(r.choice(L),p,'waive',ob=oid(d))
                if r.random()<.75: b.land(r.choice(order),p)
            else:
                if r.random()<.5: b.land(r.choice(order),None,change=[],X='charter')
                else: b.put(u,'vouch',dict(seat=r.choice(L)))
        except E: pass
    return b
ORACLE=_load('judging_oracle',os.path.join(HERE,'oracle.py'))
def recorded(M):
    """M, keeping every event it was offered, in order, for oracle.py to admit again."""
    class Rec(M):
        def admit(s,e):
            if not hasattr(s,'log'): s.log=[]
            s.log.append(e); return super().admit(e)
    return Rec
def check(M,worlds,seed,stats=None,stop=True,only=None):
    fails={}
    def bad(k,w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
    S=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n) if stats is not None else None
    def grown():
        for w in (only or range(worlds)):
            r=random.Random(seed*100003+w); W=World(r,recorded(M)); dirty=r.random()<.6
            for _ in range(r.randint(10,40)): W.step(dirty)
            yield w,r,W
        for w in ([] if only else range(worlds//4)):                       # stale worlds: orderers behind a charter change (P250)
            r=random.Random(seed*100019+w); W=World(r,recorded(M)); dirty=r.random()<.6
            for _ in range(r.randint(10,30)): W.step(dirty)
            for _ in range(r.randint(1,3)): W.stale()
            S('stale worlds'); yield 100000+w,r,W                       # numbered from 100000
    for w,r,W in grown():
        m=W.m; c=W.main() if r.random()<.7 else r.choice(m.leaves()); R=m.on(c); P=Plain(m); A=m.asides(R,c)
        S('events',sum(e is not None for e in m.E)); S('evidence',sum(e is not None and e.kind=='evidence' for e in m.E)); S('lies',len(W.lies))
        same=lambda ch_: m.twin(ch_) is ch_                                     # the text's second reading has no bare line:
        if not same(c):                                                         # where it differs, the inert world checks bare
            ost={}; obad=[]; ORACLE.compare(m,R,c,contexts,M,ost,obad,w,False); S('random worlds whose line differs bare, against the inert world')
            for x in obad: bad('bare is not the world with rulings inert: '+x[1],w)
        if same(c): statuses(m,P,R,c,S,bad,w)                                   # 0 every status, read again off the text
        for X_ in c.pins:                                                       # 0 every block's bare status, read again off the text
            for b_ in m.chain(R,X_,c)[0][1:]:
                if same(c) and m.bstatus(R,X_,b_,c)!=P.bst(R,X_,b_,c): bad('a bare status differs from the text',w)
                S('blocks whose bare status differs',m.bstatus(R,X_,b_,c)!=m.status(R,X_,b_,c))
        for ctx in contexts(m,R,c):
            p,RR,ch,h=ctx[:4]; J=m.judge(p,RR,ch,h); st,o,ob_=P.judge(p,RR,ch,h); S('judged')
            for v in J['states'].values(): S(v[0]); S('marked',v[0]!=v[1])
            # 1 the same states and decisions, read again off the text
            if same(ch) and {i:v[:2] for i,v in J['states'].items()}!=st: bad('states differ from the text',w)
            if same(ch) and (J['open'],J['bare'])!=(o,ob_): bad('decision differs from the text',w)
            if not same(ch) and ({i:v[0] for i,v in J['states'].items() if v[0] is not None}!={i:v[0] for i,v in st.items() if v[0] is not None} or J['open']!=o): bad('decision differs from the text',w)
            # 1b a proposal under a share is bound by every obligation the share chain names, from admission (P281, A770)
            names={n for n,_,_ in m.E[p].body['change']}
            chain={oid(d) for d in chain_list(m,p) if D(d)['commons']==m.E[p].body['commons'] and any(inr(n,D(d)['lo'],D(d)['hi']) for n in names)}
            if chain and J['V'] is not None:                                   # no version, no states (section 7)
                S('judgments bound by a share chain'); S('share obligations judged',len(chain))
                if not chain<=set(J['states']) or any(J['states'][i][0] is None for i in chain): bad('a share chain obligation not on its proposal',w)
                S('share obligations met or waived',sum(J['states'][i][0] in('met','waived') for i in chain if i in J['states']))   # what each does to the decision: the text's, above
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
                if None in (s1,b1):                                            # binds one way only: marked by rulings below
                    S('obligations binding one way only')
                    if not mk<={x for x in bits(RR) if m.E[x].kind=='ruling' and m.E[x].body['say'] in('waive','set-aside')}: bad('a mark names what is not a ruling',w)
                    continue
                if not mk<=rul: bad('a mark names what is not a ruling',w)
                if h is None and m.landed(p,RR,ch) is not None: continue      # judged as it landed, and checked there
                d=m.obligations(p,RR,ch)[i]
                for t,xs in AA.items():
                    if len(xs)==1 and m.E[t].kind=='evidence' and m.E[t].body['ob']==i and s1!='waived' and m.state(d,p,RR,ch,J['V'],set(AA)-{t},False)[0]!=s1 and xs[0] not in mk: bad('a set-aside that mattered is not named',w)
            if J['open']!=J['bare'] and not J['mark']: bad('a decision changed without a mark',w)
            if len(ctx)<=4 and set().union(set(),*(m.block_marks(RR,X_,b_,ch) for X_ in ch.pins for b_ in m.chain(RR,X_,ch)[0][1:] if m.status(RR,X_,b_,ch)!=m.bstatus(RR,X_,b_,ch) and X_==m.E[p].body['commons'])) and J['open']!=J['bare']: S('decisions marked by a block below')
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
        # 8 a world for rulings below: bare statuses, states, decisions and marks read again off the text
        bw=below_world(M,random.Random(seed*7477+w)); bm=bw.m
        if bm.fit:
            bR=bw.R(); bc=bw.ch(); bP=Plain(bm); S('below worlds')
            for bid in bm.chain(bR,'main',bc)[0][1:]:
                if bm.bstatus(bR,'main',bid,bc)!=bP.bst(bR,'main',bid,bc): bad('a bare status differs from the text, below',w)
                S('below worlds, blocks whose bare status differs',bm.bstatus(bR,'main',bid,bc)!=bm.status(bR,'main',bid,bc))
            for ctx in contexts(bm,bR,bc):
                p,RR,ch,h=ctx[:4]; J=bm.judge(p,RR,ch,h); st,o,ob_=bP.judge(p,RR,ch,h); S('below worlds, judged')
                if {i:v[:2] for i,v in J['states'].items()}!=st: bad('states differ from the text, below',w)
                if (J['open'],J['bare'])!=(o,ob_): bad('decision differs from the text, below',w)
                rul={x for x in bits(RR) if bm.E[x].kind=='ruling' and bm.E[x].body['say'] in('waive','set-aside')}
                for i,(s1,b1,mk,cur) in J['states'].items():
                    S('below worlds, obligations binding one way only',None in (s1,b1))
                    if s1!=b1 and not mk: bad('a state changed without a mark, below',w)
                    if not mk<=rul: bad('a mark names what is not a ruling, below',w)
                if J['open']!=J['bare'] and not J['mark']: bad('a decision changed without a mark, below',w)
                if not set(J['mark'])<=rul: bad('a mark names what is not a ruling, below',w)
                S('below worlds, decisions marked',J['open']!=J['bare'])
                S('below worlds, decisions marked by a ruling on another proposal',J['open']!=J['bare'] and any(bm.E[x].body['say']=='waive' and bm.E[x].body['target']!=p or bm.E[x].body['say']=='set-aside' and bm.E[bm.E[x].body['target']].kind=='evidence' and bm.E[bm.E[x].body['target']].body['p']!=p for x in J['mark']))
        # 9 bare is the world with every waiver and set-aside inert: worlds for rulings on the charter, and those below
        for gen,k in ((charter_world,7481),(below_world,7477)):
            ow=gen(recorded(M),random.Random(seed*k+w)); om=ow.m
            if not om.fit: continue
            ost={}; obad=[]; ORACLE.compare(om,ow.R(),ow.ch(),contexts,M,ost,obad,w)
            for k_,v in ost.items(): S('inert worlds, '+k_,v)
            for x in obad: bad('bare is not the world with rulings inert: '+x[1],w)
        if stop and fails: break
    return fails
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order
    sc=scenarios(); print('scenarios: %d of %d hold'%(sum(v for _,v in sc),len(sc)),[n for n,v in sc if not v])
    st={}; f=check(Model,int(sys.argv[1]) if len(sys.argv)>1 else 100,int(sys.argv[2]) if len(sys.argv)>2 else 1,st,stop=False); f['worlds']=f.get('worlds',[])[:8]; print(f); print(st)
