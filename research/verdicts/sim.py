"""Checks what docs/verdicts.md promises: named scenarios, then the judging sim's own scenarios and worlds run on this
model, then random worlds with certified rules, lying and stale judges, ended keys and lone orderers, against a second
computation of verdicts and certificates that shares only levels, lines, chains and statuses with the model.
Usage: sim.py [worlds] [seed]"""
import functools, importlib.util, os, random, sys
import model
from model import ALL, D, Ev, G, Model, bits, digest, inr, ob, oid, root_of, UNK, UNKLINE
HERE=os.path.dirname(os.path.abspath(__file__))
def _load(name,path,as_model):
    spec=importlib.util.spec_from_file_location(name,path); m=importlib.util.module_from_spec(spec)
    keep=sys.modules.get('model'); sys.modules['model']=as_model
    try: spec.loader.exec_module(m)
    finally: sys.modules['model']=keep
    return m
_js=os.path.join(HERE,'..','judging','sim.py')
JS0=_load('judging_sim',_js,model.J)        # as it is: its scenarios and worlds, run on this model
JS=_load('judging_sim_v',_js,model.J)       # a second copy, taught to grow worlds with verdicts
BS=JS.BS
EVERY=JS0.EVERY+('verdict',)
S=lambda n: ('seat',G,n)
genesis=JS0.genesis
C1=('count','approve',ALL,1,())
def cert(t,r,sc=ALL,ap=()): return ('certified',sc,t,ap,r)
def verdict_body(m,p,R,at=None):
    """What an honest judge signs on a proposal in a reach: the judged decision with the change put onto a block."""
    ch=m.line(R); X=m.E[p].body['commons']; below=None
    if X=='charter': at=model.last_change(ch) if at is None else at
    else:
        c=m.chain(R,X,ch)[0] if X in ch.pins else [G]
        at=c[-1] if at is None else at; below=c.index(at)+1 if at in c else None
    jd=m.judge(p,R,ch,below,None,True); w=lambda x: 'open' if x else 'closed'
    return dict(p=p,at=at,rule=model.rdig(ch,X),kernel=m.kv(ch),result=w(jd['open']))
# ---- a small hand-driven world, for scenarios
class Book(JS0.Book):
    def __init__(s,g,M=Model): super().__init__(g,M)
    def verdict(s,u,p,seen=None,lie=None,at=None,**kw):
        m=s.m; t=s.last.get(u); sn=s.all() if seen is None else list(seen); R=m.reach[p]
        for j in sn+([t] if t is not None else []): R|=m.reach[j]
        if not isinstance(u,tuple): R|=m.reach[u]
        b=verdict_body(m,p,R,at); b.update(kw)
        if lie=='flip': b['result']={'open':'closed','closed':'open'}[b['result']]
        return s.put(u,'verdict',b,sn+[p])
    def after(s,u,prev,kind,body,seen):
        """An event that branches a chain: another one after prev."""
        m=s.m; i=m.admit(Ev(kind,u,m.E[prev].seq+1,prev,[j for j in seen if j!=prev],body)); return i
    def opens(s,p,o=S('s0'),R=None,**kw):
        """Whether the decision is open with o as the orderer."""
        return s.m.judge(p,s.R() if R is None else R,None,kw.get('below'),o)['open']
    def charter(s,u,change,approver):
        """A charter change, approved and landed."""
        q=s.propose(u,change,X='charter'); s.say(approver,q,'approve'); return s.land(u,q,X='charter')
def scenarios(M=Model):
    out=[]; Bk=lambda g: Book(g,M)
    def ok(name,v): out.append((name,bool(v)))
    s0,s1,s2,s3=S('s0'),S('s1'),S('s2'),S('s3')
    J4={'s%d'%i:EVERY for i in range(4)}
    VET=('all',C1,('none','veto',ALL,()))
    for k,v in JS0.scenarios(M):                                            # bare, below too: judging's scenarios on this model
        if k[:4] in ('A180','A181','A182','A183','A184','A290','A620','A621','A622','A623','A624','A625','A626','A650','A651','A652','A653','A680','A681','A682','A683','A690','A691','A692','A693','A697','A698','A699','A741'): ok(k,v)
    # A106: one orderer, s0, leaves out s3's veto. t=2: its own verdict and one other's aren't enough; two judges who
    # signed before the veto are; a judge who signed after it brings the veto in
    def omit(X,used):
        rules={'charter':C1,'main':C1}; rules[X]=cert(2,VET); b=Bk(genesis(J4,rules))
        p=b.propose(s1,[('note',None,('note',1))] if X=='charter' else [('a',None,1)],X=X); b.say(s1,p,'approve'); base=b.all()
        v={'s0':b.verdict(s0,p),'s1':b.verdict(s1,p),'s2':b.verdict(s2,p)}; b.say(s3,p,'veto'); v['s2b']=b.verdict(s2,p)
        honest=b.m.E[v['s2b']].body['result']=='closed' and b.m.true(v['s2b'])
        l=b.land(s0,p,X=X,seen=base+[v[k] for k in used])
        return honest,(l is not None) if X=='charter' else b.status(l)
    for X in ('main','charter'):
        r={k:omit(X,k) for k in [('s0',),('s0','s1'),('s1','s2'),('s1','s2b')]}
        yes,no=(True,False) if X=='charter' else ('matched','unmatched')
        ok('A106 %s: a verdict signed after the veto is closed'%X,all(h for h,_ in r.values()))
        ok('A106 %s: the orderer alone, or with one judge, lands nothing past a veto'%X,r[('s0',)][1]==no and r[('s0','s1')][1]==no)
        ok('A106, A116, A117 %s: two judges who signed before the veto are enough (the bound)'%X,r[('s1','s2')][1]==yes)
        ok('A106 %s: a judge who saw the veto brings it into the block'%X,r[('s1','s2b')][1]==no)
    # A107: the orderer's own verdict never counts at its block, and does where nothing lands
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s0,p)
    x=(b.opens(p,None),b.opens(p,s0)); l=b.land(s0,p)
    b2=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p2=b2.propose(s1,[('a',None,1)]); b2.say(s1,p2,'approve'); b2.verdict(s2,p2); l2=b2.land(s0,p2)
    ok('A107 the orderer is apart from its own block',x==(True,False) and b.status(l)=='unmatched' and b2.status(l2)=='matched')
    # A114: a closed verdict closes nothing
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); c=b.verdict(s2,p); b.say(s1,p,'approve'); b.verdict(s3,p); l=b.land(s0,p)
    ok('A114 a closed verdict closes nothing',b.m.E[c].body['result']=='closed' and b.m.true(c) and b.status(l)=='matched')
    # A108: a stale cut counts while what it missed changes nothing; a set-aside it missed changes the marks
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s3,p)
    q=b.propose(s2,[('x',None,1)]); b.say(s2,q,'approve')
    ok('A108 a stale verdict that missed nothing that matters still counts',b.opens(p))
    T=JS0.T
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('met',))},[T])); p=b.propose(s1,[('a',None,1)]); b.evidence(s1,T,'pass',p,[(None,'a','b','full')])
    va=b.verdict(s3,p); f=b.evidence(s2,T,'fail',p,[(None,'a','b','full')]); y=b.opens(p); x=b.say(s0,f,'set-aside')
    J=b.m.judge(p,b.R(),None,None,s0)
    ok('A108 a verdict that missed a fail and its set-aside still counts, and the block shows the mark',not y and b.m.true(va) and J['open'] and not J['bare'] and x in J['mark'])
    # bare: a set-aside of a pass after the verdicts closes, and the decision is marked with it
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('met',))},[T])); p=b.propose(s1,[('a',None,1)]); e=b.evidence(s1,T,'pass',p,[(None,'a','b','full')])
    b.verdict(s3,p); x=b.say(s2,e,'set-aside'); J=b.m.judge(p,b.R(),None,None,s0)
    ok('a set-aside that closes a certified decision is marked',not J['open'] and J['bare'] and x in J['mark'])
    # A109: false verdicts count for nothing, and are shown false
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)])
    f1=b.verdict(s3,p,lie='flip'); f5=b.verdict(s3,p,result='open'); y=b.opens(p); b.say(s1,p,'approve')
    f2=b.verdict(s3,p,kernel=2); f3=b.verdict(s3,p,rule=digest('rule','other')); f4=b.verdict(s3,p,at='elsewhere'); y2=b.opens(p)
    t=b.verdict(s3,p)
    ok('A109 false verdicts count for nothing',not any(b.m.true(i) for i in (f1,f2,f3,f4,f5)) and not y and not y2 and b.m.true(t) and b.opens(p))
    # A110: a branch of a judge's chain opens nothing where both branches are known
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
    e0=b.say(s3,p,'approve'); v=b.verdict(s3,p); R1=b.R(); fk=b.after(s3,e0,'ruling',dict(target=p,say='approve'),b.all())
    ok('A110 a judge whose chain branched counts for nothing there',b.opens(p,R=R1) and fk is not None and not b.opens(p))
    # A111: a revoked judge's verdict counts while honored; a thief's after the revocation doesn't
    def revoked(honor,late=False):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1,('s3','s4'))})); k=b.put(s3,'share',dict(acts=EVERY,may=False,max=None,at=None))
        p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); pre=b.all(); v=b.verdict(k,p)
        b.put(s3,'unshare',dict(of=k,honor={k:v} if honor else {}))
        if late: b.verdict(k,p,seen=pre)
        return b.opens(p)
    ok('A111 a revoked judge counts only for what was honored',revoked(True) and not revoked(False) and not revoked(False,True))
    # A111: an ended judge's verdict doesn't count where it is judged
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1,('n','o'))})); nb=b.charter(s0,[('seat/n1',None,('seat','kn1',EVERY))],s1); n1=('seat',nb,'n1')
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(n1,p); y=b.opens(p)
    cb=b.charter(s0,[('seat/n1',b.ch().state['seat/n1'],None)],s1)
    ok('A111 an ended judge counts for nothing, though its sponsor still stands',y and cb is not None and not b.opens(p))
    # A112: a rotated judge is one voice; its old verdict still counts as that voice
    def rot(new,third):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(2,C1,('s2','s4'))})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p)
        cb=b.charter(s0,[('seat/s2',b.ch().state['seat/s2'],('seat','ks2b',EVERY))],s1)
        if new: b.verdict(('seat',cb,'s2'),p)
        if third: b.verdict(s3,p)
        return b.opens(p)
    ok('A112 a judge that rotates and signs again is one voice',not rot(True,False) and rot(False,True) and rot(True,True))
    # A112: one seat's fake judges count once, until someone else vouches
    b=Bk(genesis(J4,{'charter':C1,'main':cert(2,C1,('f','g'))}))
    f1=b.charter(s1,[('seat/f1',None,('seat','kf1',EVERY))],s1); f2=b.charter(s1,[('seat/f2',None,('seat','kf2',EVERY))],s1)
    p=b.propose(s0,[('a',None,1)]); b.say(s2,p,'approve'); b.verdict(('seat',f1,'f1'),p); b.verdict(('seat',f2,'f2'),p); y=b.opens(p)
    b.put(s2,'vouch',dict(seat=('seat',f2,'f2')))
    ok('A112 one seat admits two judges: they count once',not y and b.opens(p))
    # A31, A113: another kernel version counts for nothing, and a change of version in flight needs new verdicts
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v1=b.verdict(s3,p); y=b.opens(p)
    cb=b.charter(s0,[('kernel',None,('kernel',2))],s1); z=b.opens(p); v2=b.verdict(s3,p)
    ok('A31, A113 a change of kernel version needs verdicts from that version',y and cb is not None and not z and b.m.E[v2].body['kernel']==2 and b.opens(p))
    # a change of rule in flight needs new verdicts
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s3,p)
    cb=b.charter(s0,[('rule/main',b.ch().state['rule/main'],('rule',cert(1,('all',C1,C1))))],s1); z=b.opens(p); b.verdict(s3,p)
    ok('a change of rule in flight needs new verdicts',cb is not None and not z and b.opens(p))
    # A16 and A46: the commons moves between the verdicts and the landing
    def moved(name,again,rerun):
        R=cert(1,('all',('met',),C1)); b=Bk(genesis(J4,{'charter':C1,'main':R},[T]))
        p=b.propose(s1,[('a',None,1)]); b.evidence(s1,T,'pass',p,[(None,'a','c','full')]); b.say(s2,p,'approve'); b.verdict(s3,p)
        q=b.propose(s2,[(name,None,1)]); b.evidence(s1,T,'pass',q,[(None,'a','c','full')]); b.say(s1,q,'approve'); b.verdict(s3,q); lq=b.land(s0,q)
        if rerun: b.evidence(s1,T,'pass',p,[(None,'a','c','full')])
        if again: b.verdict(s3,p)
        l=b.land(s0,p); return b.status(lq),b.status(l)
    ok('A46 moved, nothing read changed: one more verdict on the new head',moved('x',False,False)==('matched','unmatched') and moved('x',True,False)==('matched','matched'))
    ok('A16 moved under what was read: evidence again, then verdicts again',moved('b',True,False)[1]=='unmatched' and moved('b',False,True)[1]=='unmatched' and moved('b',True,True)[1]=='matched')
    # who may judge: not a seat admitted after the proposal; not the author, if the rule sets it apart; only seats in range
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1,('n','o'))})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
    nb=b.charter(s0,[('seat/n1',None,('seat','kn1',EVERY))],s1); b.verdict(('seat',nb,'n1'),p); y=b.opens(p)
    q=b.propose(s1,[('b',None,1)]); b.say(s1,q,'approve'); b.verdict(('seat',nb,'n1'),q)
    ok('a judge admitted after the proposal does not judge it',not y and b.opens(q))
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1,ALL,('author',))})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s1,p); y=b.opens(p); b.verdict(s2,p)
    ok('apart: the author judges nothing',not y and b.opens(p))
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1,('s3','s4'))})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); y=b.opens(p); b.verdict(s3,p)
    ok('only judges in range count',not y and b.opens(p))
    # where the rule asks for verdicts only on some names, or offers another way
    b=Bk(genesis(J4,{'charter':C1,'main':('all',C1,('changes','a','b',cert(1,('met',))))}))
    p=b.propose(s1,[('x',None,1)]); b.say(s1,p,'approve'); q=b.propose(s1,[('a',None,1)]); b.say(s1,q,'approve'); y=b.opens(q); b.verdict(s2,q)
    ok('certified inside changes binds only its names',b.opens(p) and not y and b.opens(q))
    b=Bk(genesis(J4,{'charter':C1,'main':('any',('by','s0','approve'),cert(2,C1))})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); y=b.opens(p)
    b.verdict(s2,p); b.verdict(s3,p); z=b.opens(p); q=b.propose(s1,[('b',None,1)]); b.say(s0,q,'approve')
    ok('certified beside another way through',not y and z and b.opens(q))
    b=Bk(genesis(J4,{'charter':C1,'main':('any',cert(1,('by','s0','approve'),('s2','s3')),cert(1,C1,('s3','s4')))})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
    b.verdict(s2,p); y=b.opens(p); b.verdict(s3,p)
    ok('each certified term needs its own rule to hold, and its own judges',not y and b.opens(p))
    # A15, A33: an act. With a certificate its block is matched; without, the record says so and stands
    acts={'s0':EVERY,'s1':EVERY,'s2':EVERY,'s3':EVERY}
    g=genesis(acts,{'charter':C1,'main':C1,'acts':cert(1,C1)},more={'commons/acts':('commons',)})
    b=Bk(g); p=b.propose(s1,[('act/pay-1',None,'pay 1')],X='acts'); b.say(s1,p,'approve'); b.verdict(s2,p); l=b.land(s3,p,X='acts')
    again=model.apply(b.m.manifest(b.m.chain(b.R(),'acts',b.ch())[0][-1]),b.m.E[p].body['change']); q=b.propose(s1,[('act/pay-2',None,'pay 2')],X='acts'); b.say(s1,q,'approve'); l2=b.land(s3,q,X='acts')
    l3=b.land(s3,None,change=[('act/pay-3',None,'pay 3')],X='acts'); head=b.m.chain(b.R(),'acts',b.ch())[0]
    ok('A15, A33, A115 an act with a certificate is matched; without, unmatched or uncertified, and it stays',b.status(l)=='matched' and again is None and b.status(l2)=='unmatched' and b.status(l3)=='uncertified' and len(head)==4)
    # adoption: the best case counts judges with some orderer apart
    two={'s0':EVERY,'s1':EVERY,'s2':tuple(a for a in EVERY if a not in('verdict','order'))}
    g1=genesis(two,{'charter':cert(2,C1),'main':C1}); g2=genesis(J4,{'charter':cert(2,C1),'main':C1})
    g3=genesis({'s0':EVERY,'s1':tuple(a for a in EVERY if a!='order'),'s2':EVERY},{'charter':cert(2,C1),'main':C1})
    ok('adoption: judges must count for t with the orderer apart',not M(g1,[]).fit and M(g2,[]).fit and M(g3,[]).fit)
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); bad=b.charter(s0,[('rule/charter',b.ch().state['rule/charter'],('rule',cert(4,C1)))],s1)
    good=b.charter(s0,[('rule/charter',b.ch().state['rule/charter'],('rule',cert(3,C1)))],s1)
    ok('a charter whose judges can never count for t is refused',bad is None and good is not None)
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); badk=b.charter(s0,[('kernel',None,('kernel',0))],s1); gk=b.charter(s0,[('kernel',None,('kernel',3))],s1)
    ok('a kernel entry must name a version',badk is None and gk is not None and model.kver(b.ch())==3)
    # a checkpoint needs no verdicts; a charter block needs them, and a revoked orderer can't use one that saw its revocation
    b=Bk(genesis(J4,{'charter':cert(1,C1),'main':C1})); k=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p=b.propose(s1,[('note',None,('note',1))],X='charter'); b.say(s1,p,'approve'); pre=b.all(); cp=b.land(k,None,change=[],X='charter',seen=pre)
    nov=b.land(k,p,X='charter',seen=b.all()); b.put(s0,'unshare',dict(of=k,honor={k:cp})); v=b.verdict(s2,p)
    late=b.land(k,p,X='charter',seen=[j for j in b.all() if j!=nov])
    ok('a checkpoint needs no verdicts; a change does',cp is not None and nov is None)
    ok('a revoked orderer cannot use a verdict that saw its revocation',b.m.true(v) and late is None)
    b2=Bk(genesis(J4,{'charter':cert(1,C1),'main':C1})); k=b2.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p=b2.propose(s1,[('note',None,('note',1))],X='charter'); b2.say(s1,p,'approve'); v=b2.verdict(s2,p); pre=b2.all(); b2.put(s0,'unshare',dict(of=k,honor={}))
    ok('one made before the revocation still lands an approved change (stated)',b2.land(k,p,X='charter',seen=pre) is not None)
    # verdicts sponsor nobody: a seat admitted under a certified charter is sponsored by its approvers
    b=Bk(genesis(J4,{'charter':cert(1,C1),'main':C1})); p=b.propose(s0,[('seat/n',None,('seat','kn',EVERY))],X='charter'); b.say(s1,p,'approve'); b.verdict(s2,p)
    cb=b.land(s0,p,X='charter')
    ok('verdicts sponsor nobody',cb is not None and b.m.blocks[cb].sponsors.get(('seat',cb,'n'))==frozenset([s1]))
    # a landed proposal keeps the judgment its block was made with, orderer apart
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); l=b.land(s0,p)
    at=b.m.landed(p,b.R(),b.ch())
    ok('a landed proposal keeps its judgment, the orderer apart',b.status(l)=='matched' and at[-1]==s0 and b.m.judge(*at)['open'] and not b.m.judge(p,b.R())['open'])
    # a later report of a landed block is judged onto the block before it, not onto the head
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); l=b.land(s0,p)
    q=b.propose(s1,[('b',None,1)]); b.say(s1,q,'approve'); b.verdict(s2,q); lq=b.land(s0,q); again=b.put(s3,'block',b.m.E[l].body)
    ok('a later report is judged onto the block before it',b.status(l)=='matched' and b.status(lq)=='matched' and again in b.m.valid and b.m.valid[again][1])
    # draft 2. Adoption walks into certified for the ends of changes ranges
    inner=('all',C1,('changes','','m',('count','approve',ALL,99,())))
    ok('draft 2: adoption finds the names a certified rule can change',M(genesis(J4,{'charter':cert(1,inner),'main':C1}),[]).fit and not M(genesis(J4,{'charter':cert(1,('all',C1,('count','approve',ALL,99,()))),'main':C1}),[]).fit)
    # a checkpoint doesn't stale a charter verdict; a change of any entry does, rule A to B to A included
    b=Bk(genesis(J4,{'charter':cert(2,VET),'main':C1})); p=b.propose(s1,[('note',None,('note',1))],X='charter'); b.say(s1,p,'approve'); b.verdict(s2,p); b.verdict(s3,p)
    cps=[b.land(s3,None,change=[],X='charter') for _ in range(3)]; y=b.opens(p); wrong=b.verdict(s2,p,at=cps[-1])
    q=b.propose(s1,[('other',None,('note',2))],X='charter'); b.say(s1,q,'approve'); b.verdict(s2,q); b.verdict(s3,q); cq=b.land(s0,q,X='charter')
    ok('A120 a checkpoint leaves charter verdicts standing, and is no at; a change of an entry stales them',all(cps) and y and wrong is not None and not b.m.true(wrong) and cq is not None and not b.opens(p))
    # A118: elsewhere, a rule or kernel version that comes back makes the old verdicts count again
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s3,p); A_=b.ch().state['rule/main']
    b.charter(s0,[('rule/main',A_,('rule',cert(1,('all',C1,C1))))],s1); y=b.opens(p); b.charter(s0,[('rule/main',b.ch().state['rule/main'],A_)],s1); z=b.opens(p)
    b.charter(s0,[('kernel',None,('kernel',2))],s1); y2=b.opens(p); b.charter(s0,[('kernel',('kernel',2),None)],s1)
    ok('A118 a rule or kernel version that changes and comes back ends old verdicts for good',not y and not z and not y2 and not b.opens(p))
    b2=Bk(genesis(J4,{'charter':C1,'main':cert(2,VET)})); p=b2.propose(s1,[('a',None,1)]); b2.say(s1,p,'approve'); b2.verdict(s2,p); b2.verdict(s3,p)
    vt=b2.say(s1,p,'veto'); quiet=lambda: [j for j in b2.all() if j!=vt]; A_=b2.ch().state['rule/main']
    def ch2(change):
        q=b2.propose(s0,change,X='charter',seen=quiet()); b2.put(s2,'ruling',dict(target=q,say='approve'),seen=quiet()); return b2.land(s0,q,X='charter',seen=quiet())
    ch2([('rule/main',A_,('rule',cert(2,('all',C1,C1,('none','veto',ALL,())))))]); ch2([('rule/main',b2.ch().state['rule/main'],A_)]); l=b2.land(s0,p,seen=quiet())
    ok('A118 a rule that comes back does not reopen the late-veto window',b2.status(l)=='unmatched')
    # A119: a kernel implements a set of versions; each block is judged under the version in force before it
    log=[]
    class Rec(M):
        def admit(s_,e): log.append(e); return super().admit(e)
    b=Book(genesis(J4,{'charter':C1,'main':C1}),Rec); up=b.charter(s0,[('kernel',None,('kernel',2))],s1); after=b.charter(s0,[('note',None,('note',1))],s1)
    def follow(impl):
        k=M(b.m.gen,[],impl); idx=[k.admit(e) for e in log]; return idx[up] is not None,idx[after] is not None
    ok('A119 a kernel follows an upgrade only if it implements both versions',up is not None and after is not None and follow({1})==(True,False) and follow({2})==(False,False) and follow({1,2})==(True,True))
    # A115: an act is permitted when the actor's own report onto the head would be matched, the actor apart
    g=genesis(acts,{'charter':C1,'main':C1,'acts':cert(1,C1,('n','o'))},more={'commons/acts':('commons',)})
    b=Bk(g); nb=b.charter(s3,[('seat/n',None,('seat','kn',EVERY))],s3); n=('seat',nb,'n')
    p=b.propose(s1,[('act/pay-1',None,'pay 1')],X='acts'); b.say(s1,p,'approve'); b.verdict(n,p)
    lone=b.m.permits(p,b.R(),s3); other=b.m.permits(p,b.R(),s2)
    q=b.propose(s1,[('act/pay-2',None,'pay 2')],X='acts'); b.say(s1,q,'approve'); b.verdict(n,q); lq=b.land(s2,q,X='acts')
    stale=b.m.permits(p,b.R(),s2); b.verdict(n,p); fresh=b.m.permits(p,b.R(),s2); lp=b.land(s2,p,X='acts')
    ok('A115 a judge only the actor sponsored permits nothing it does',not lone and other)
    ok('A115 after the commons moves, a verdict onto the new head both permits and matches',b.status(lq)=='matched' and not stale and fresh and b.status(lp)=='matched')
    # A117: a veto after t judges signed stays out, past later vetoes and the same judges' closed verdicts, until the
    # commons moves; then landing on the old head is a rival block, and the commons halts
    b=Bk(genesis(J4,{'charter':C1,'main':cert(2,VET)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); base=b.all(); v2=b.verdict(s2,p); v3=b.verdict(s3,p)
    b.say(s3,p,'veto'); b.say(s1,p,'veto'); b.verdict(s2,p); b.verdict(s3,p); R0=b.m.reach[v2]|b.m.reach[v3]
    for j in base: R0|=b.m.reach[j]
    late=b.m.judge(p,R0,None,1,s0)['open']
    q=b.propose(s2,[('x',None,1)]); b.say(s1,q,'approve'); b.verdict(s1,q); b.verdict(s3,q); lq=b.land(s2,q); lp=b.land(s0,p,seen=base+[v2,v3])
    ok('A117 a later veto, and the same judges closed, do not end the window; a move of the commons does, by a halt',late and b.status(lq)=='matched' and lp is not None and b.m.chain(b.R(),'main',b.ch())[1])
    # draft 3. Redundant rulings don't change the marks a verdict signs
    s4=S('s4'); G5=dict(J4); G5['s4']=('waive','rule','set-aside'); Rw=cert(2,('all',('met',),C1))
    for how in ('waive','set-aside'):
        b=Bk(genesis(G5,{'charter':C1,'main':Rw},[T])); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.say(s1,p,'waive',ob=oid(T))
        v2=b.verdict(s2,p)
        if how=='waive': b.say(s4,p,'waive',ob=oid(T))
        else: a=b.say(s4,p,'approve'); b.say(s4,a,'set-aside')
        v3=b.verdict(s3,p)
        if how=='waive': b.say(s4,p,'waive',ob=oid(T))
        else: a=b.say(s4,p,'approve'); b.say(s4,a,'set-aside')
        ok('A121 redundant rulings (%s) stale no verdict'%how,b.m.E[v2].body==b.m.E[v3].body and b.opens(p) and b.status(b.land(s0,p))=='matched')
    # A124: evidence given and taken back, by a key with no ruling power, stales no verdict, and the block is marked
    G6=dict(J4); G6['s4']=('evidence/test',); T2=ob('main','b','c',('test',))
    for obs in ([T],[T,T2]):
        b=Bk(genesis(G6,{'charter':C1,'main':Rw},obs)); p=b.propose(s1,[('a',None,1),('b',None,1)]); b.say(s1,p,'approve')
        for d in obs: b.say(s1,p,'waive',ob=oid(d))
        vs=[]
        for _ in range(3):
            vs.append(b.verdict(s2,p)); k=b.put(s4,'share',dict(acts=('evidence/test',),may=False,max=None,at=None)); b.evidence(k,T,'pass',p)
            vs.append(b.verdict(s3,p)); b.put(s4,'unshare',dict(of=k,honor={}))
        J=b.m.judge(p,b.R(),None,None,s0)
        ok('A124 evidence given and revoked by a key that may not rule stales nothing (%d obligations)'%len(obs),J['open'] and not J['bare'] and all(b.m.true(v) for v in vs) and b.status(b.land(s0,p))=='matched')
    # Q6: a set-aside of a pass before the judges sign: the certified decision is closed, open bare, and marked
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('met',))},[T])); p=b.propose(s1,[('a',None,1)]); e=b.evidence(s1,T,'pass',p,[(None,'a','b','full')])
    x=b.say(s2,e,'set-aside'); v=b.verdict(s3,p); J=b.m.judge(p,b.R(),None,None,s0)
    ok('A123 a verdict signed after a set-aside that closed counts bare, and the decision is marked',b.m.E[v].body['result']=='closed' and not J['open'] and J['bare'] and x in J['mark'])
    # A122: the version in force is the kernel entry; it and genesis must name versions the ledger lists
    gk=genesis(J4,{'charter':C1,'main':cert(1,C1)},more={'kernel':('kernel',3)}); b=Bk(gk); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.verdict(s2,p)
    ok('A122 the kernel entry is the version in force, genesis included',b.m.kv(b.ch())==3 and b.m.E[v].body['kernel']==3 and b.m.true(v) and not M(gk,[],None,(1,2)).fit and Book(gk,type('K2',(M,),{'__init__':lambda s_,g,e: M.__init__(s_,g,e,None,(1,2))})).propose(s1,[('a',None,1)]) is None
       and M(gk,[Ev('proposal',s1,0,None,[],dict(commons='main',change=(('a',None,1),),base=root_of({})))],None,(1,2)).E==[None])
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); typo=b.charter(s0,[('kernel',None,('kernel',22))],s1); fix=b.charter(s0,[('kernel',None,('kernel',2))],s1)
    ok('A122 a version the ledger does not list is refused, so a typo cannot stop all judging',typo is None and fix is not None and b.m.kv(b.ch())==2
       and all(not M(genesis(J4,{'charter':C1,'main':C1}),[],None,ks).fit for ks in ((3,1),(1,1),(),(0,1))))
    # A115: an act is permitted only if the actor's report could be an event: order, not revoked, not halted
    seats5=dict(J4); seats5['s4']=tuple(a for a in EVERY if a!='order'); g5=genesis(seats5,{'charter':C1,'main':C1,'acts':cert(1,C1)},more={'commons/acts':('commons',)})
    def fresh():
        b=Bk(g5); p=b.propose(s1,[('act/pay-1',None,'pay 1')],X='acts'); b.say(s1,p,'approve'); b.verdict(s2,p); return b,p
    b,p=fresh(); y=b.m.permits(p,b.R(),s3); pre=b.all(); b.land(s0,None,change=[('act/x',None,1)],X='acts',seen=pre); b.land(s1,None,change=[('act/y',None,1)],X='acts',seen=pre)
    halted=b.m.permits(p,b.R(),s3); b2,p2=fresh(); noord=b2.m.permits(p2,b2.R(),S('s4'))
    b3,p3=fresh(); k=b3.put(s3,'share',dict(acts=EVERY,may=False,max=None,at=None)); y3=b3.m.permits(p3,b3.R(),k); b3.put(s3,'unshare',dict(of=k,honor={}))
    ok('A115 an act is not permitted where its report could not be an event',y and not halted and not noord and y3 and not b3.m.permits(p3,b3.R(),k))
    b4=Bk(g5); pre4=b4.all(); nb=b4.charter(s0,[('seat/n',None,('seat','kn',EVERY))],s1); p4=b4.propose(s1,[('act/pay-1',None,'pay 1')],X='acts'); b4.say(s1,p4,'approve'); b4.verdict(s2,p4)
    R4=b4.R()&~(1<<nb)
    for j in range(len(b4.m.E)):
        if b4.m.E[j] is not None and (b4.m.reach[j]>>nb)&1: R4&=~(1<<j)
    ok('A115 an act is not permitted to an actor whose seat block is not in the reach',b4.m.permits(p4,b4.R(),('seat',nb,'n')) and not b4.m.permits(p4,R4,('seat',nb,'n')))
    # A119: a kernel that lacks the version in force holds: a report there is held, a verdict's truth unknown, a checkpoint valid
    log=[]
    class Rec2(M):
        def admit(s_,e): log.append(e); return super().admit(e)
    b=Book(genesis(J4,{'charter':C1,'main':cert(1,C1)}),Rec2); up=b.charter(s0,[('kernel',None,('kernel',2))],s1)
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.verdict(s2,p); vx=b.verdict(s3,p,at='nowhere'); l=b.land(s0,p); cp=b.land(s0,None,change=[],X='charter')
    k=M(b.m.gen,[],{1}); idx=[k.admit(e) for e in log]; Rk=sum(1<<i for i in idx if i is not None); chk=k.line(Rk)
    ok('A119 a kernel without the version in force holds what it cannot judge, and brands nobody',b.status(l)=='matched' and idx[l] is not None and k.status(Rk,'main',k.valid[idx[l]][0],chk)=='held' and k.true(idx[v]) is None and k.true(idx[vx]) is None and idx[cp] is not None)
    only=('all',C1,('changes','','kernel',('count','approve',ALL,99,())),('changes','kernel\0',None,('count','approve',ALL,99,())))
    ok('a rule that lets only kernel change is refused: kernel is no free name',not M(genesis(J4,{'charter':only,'main':C1}),[]).fit)
    # what isn't an event
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)])
    V_=lambda **k: dict(dict(p=p,at=G,rule=None,kernel=1,result='open'),**k)
    bad=[b.put(s2,'verdict',V_(result='maybe')),b.put(s2,'verdict',V_(marks=())),b.put(s2,'verdict',V_(kernel=-1)),b.put(s2,'verdict',V_(rule=5)),
         b.put(s2,'share',dict(acts=('rule',),may=False,max=None,at=None))]
    nog=b.put(bad[-1],'verdict',V_())
    ok('a verdict that does not read, or without a grant, is not an event',all(x is None for x in bad[:-1]) and nog is not None and not b.m.E[nog].covered)
    q=b.propose(s1,[('note',None,('note',1))],X='charter'); ca=b.put(s2,'verdict',dict(p=q,at='nowhere',rule=None,kernel=1,result='open'))
    ce=b.put(s2,'verdict',dict(p=q,at=10**6,rule=None,kernel=1,result='open')); oa=b.put(s2,'verdict',V_(at=q)); oz=b.put(s2,'verdict',V_(at=10**6))
    ok('a charter at is a reference, and must be an event; elsewhere an event id is no block, and false',ca is None and ce is None and oa is not None and not b.m.true(oa) and oz is not None and not b.m.true(oz))
    # A125: once pinned, a report that left out a charter block changing its rule or the kernel version is unmatched
    def omitted(what,reached):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(2,VET)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
        b.verdict(s2,p); b.verdict(s3,p); keep=b.all(); b.say(s1,p,'veto'); A_=b.ch().state['rule/main']
        if reached: l=b.land(s0,p,seen=keep)
        if what=='aba': b.charter(s1,[('rule/main',A_,('rule',cert(2,('all',C1,C1,('none','veto',ALL,())))))],s2); b.charter(s1,[('rule/main',b.ch().state['rule/main'],A_)],s2)
        elif what=='rule': b.charter(s1,[('rule/main',A_,('rule',cert(3,VET)))],s2)
        elif what=='kernel': b.charter(s1,[('kernel',None,('kernel',2))],s2)
        else: b.charter(s1,[('note',None,('note',1))],s2)
        if not reached: l=b.land(s0,p,seen=keep)
        before=b.status(l); cp=b.land(s2,None,change=[],X='charter'); return before,cp is not None,b.status(l)
    ok('A125 a landing that left out a change of its rule or kernel version is unmatched once pinned',all(omitted(w_,False)==('matched',True,'unmatched') for w_ in ('aba','rule','kernel')))
    ok('A125 a landing made before the change stays matched when pinned',all(omitted(w_,True)==('matched',True,'matched') for w_ in ('aba','rule','kernel')))
    ok('A125 past an unrelated change, it is judged again, and the veto the pin knew closes it',omitted('note',False)==('matched',True,'unmatched'))
    # A126: the change that made the rule certified, left out, with the veto: unmatched at the pin
    def upgrade(old):
        b=Bk(genesis(J4,{'charter':C1,'main':old})); A_=b.ch().state['rule/main']; q=b.propose(s3,[('b',None,1)]); b.say(s3,q,'approve'); keep=b.all()
        up=b.charter(s1,[('rule/main',A_,('rule',cert(2,VET)))],s1); b.say(s1,q,'veto'); l=b.land(s0,q,seen=keep); before=b.status(l)
        cp=b.land(s2,None,change=[],X='charter'); return up is not None and cp is not None and before=='matched' and b.status(l)=='unmatched'
    ok('A126 a lone orderer leaving out the change that made its rule certified is unmatched once pinned',upgrade(VET) and upgrade(C1))
    # A127: a left-out ending of a counted judge, or a left-out obligation, is judged at the pin
    def ended_left_out(how):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(2,('all',('met',),VET))})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s0,p); b.verdict(s2,p); b.verdict(s3,p); keep=b.all()
        if how=='end': e=b.charter(s1,[('seat/s3',b.ch().state['seat/s3'],None),('root/s3',('root',),None)],s1)
        else: e=b.charter(s1,[('oblige/9',None,('oblige',T))],s1)
        l=b.land(s0,p,seen=keep); before=b.status(l); cp=b.land(s2,None,change=[],X='charter')
        return e is not None and cp is not None and before=='matched' and b.status(l)=='unmatched'
    ok('A127 a left-out ending of a judge, or a left-out obligation, unmatches at the pin',ended_left_out('end') and ended_left_out('oblige'))
    # A128: an honest race. A concurrent change that changes nothing judged leaves it matched; a checkpoint is no change;
    # what came after the landing never counts against it; a change of the version needs judges who signed under it
    def race(what,veto_after=False):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,VET)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
        if what=='note': b.charter(s3,[('note',None,('note',1))],s3)
        elif what=='veto, then a change that saw the landing': b.say(s3,p,'veto')
        elif what=='note, then kernel': b.charter(s3,[('note',None,('note',1))],s3); b.charter(s3,[('kernel',None,('kernel',2))],s3)
        elif what=='checkpoint': b.say(s3,p,'veto'); b.land(s3,None,change=[],X='charter')
        else: b.charter(s3,[('kernel',None,('kernel',2))],s3)
        l=b.land(s0,p,seen=keep)
        if veto_after: b.say(s1,p,'veto')
        if what=='veto, then a change that saw the landing':                 # it reaches the landing but pins below it
            q=b.propose(s3,[('note',None,('note',1))],X='charter'); b.say(s3,q,'approve'); ch=b.ch(); new=model.apply(ch.state,b.m.E[q].body['change'])
            assert b.put(s3,'block',dict(commons='charter',prev=ch.at,change=b.m.E[q].body['change'],root=root_of(new),proposal=q,pins=dict(ch.pins))) is not None
        b.land(s2,None,change=[],X='charter'); return b.status(l)
    ok('A128 an honest race: unrelated change, checkpoint, later veto stay matched; a new kernel version unmatches',race('note')=='matched' and race('checkpoint')=='matched' and race('note',True)=='matched' and race('veto, then a change that saw the landing')=='matched' and race('kernel')=='unmatched' and race('note, then kernel')=='unmatched')
    blind=lambda b,xs: [j for j in b.all() if not any((b.m.reach[j]>>x)&1 for x in xs)]
    # A129: after an honest race, what anyone does later without having seen the landing never sinks it at the pin
    def later(kind):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('all',VET,('met',)))},[T])); jk=b.put(s2,'share',dict(acts=('verdict',),may=False,max=None,at=None))
        p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s1,T,'pass',p,[(None,'',None,'full')]); b.verdict(jk,p); keep=b.all()
        b.charter(s3,[('note',None,('note',1))],s3); l=b.land(s0,p,seen=keep); sn=blind(b,[l])
        if kind=='veto': b.put(s1,'ruling',dict(target=p,say='veto'),seen=sn)
        elif kind=='fail': b.evidence(s3,T,'fail',p,[(None,'',None,'full')],base=G,seen=sn)
        else: b.put(s2,'unshare',dict(of=jk,honor={}),seen=sn)
        b.land(s2,None,change=[],X='charter'); return b.status(l)
    ok('A129 a veto, a fail or a revocation after the landing, by a key that never saw it, changes nothing at the pin',all(later(k)=='matched' for k in ('veto','fail','revoke')))
    # A130: another commons that moves later, unaware of the landing, changes nothing at the pin
    TS=ob('main','',None,('test',),reads=('side',))
    def side_tick(by_change):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('all',C1,('met',))),'side':C1},[TS],more={'commons/side':('commons',)}))
        p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s1,TS,'pass',p,[(None,'',None,'full'),('side','',None,'full')],heads=[('side',G)]); b.verdict(s2,p); keep=b.all()
        if not by_change: b.charter(s3,[('note',None,('note',1))],s3)
        l=b.land(s0,p,seen=keep); b.land(s3,None,change=[('tick',None,1)],X='side',seen=blind(b,[l]))
        if by_change:
            sn=blind(b,[l]); q=b.propose(s3,[('note',None,('note',1))],X='charter',seen=sn); ap=b.put(s3,'ruling',dict(target=q,say='approve'),seen=sn+[q]); b.land(s3,q,X='charter',seen=sn+[q,ap])
        b.land(s2,None,change=[],X='charter'); return b.status(l)
    ok('A130 another commons that ticks later changes nothing at the pin, unless a left-out charter block held the tick',side_tick(False)=='matched' and side_tick(True)=='unmatched')
    # A131: a veto made before the landing, that no left-out charter block held, doesn't count at the pin (stated)
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,VET)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
    q=b.propose(s3,[('note',None,('note',1))],X='charter',seen=keep); ap=b.put(s3,'ruling',dict(target=q,say='approve'),seen=keep+[q]); b.land(s3,q,X='charter',seen=keep+[q,ap])
    b.put(s1,'ruling',dict(target=p,say='veto'),seen=keep); l=b.land(s0,p,seen=keep); b.land(s2,None,change=[],X='charter')
    ok('A131 a veto only the pin knew, not a left-out charter block, does not count against the landing',b.status(l)=='matched')
    # A132: a second orderer's report of the same block, from a reach that left out a change of the rule, shows matched
    # until the pin, which judges it again: the block is unmatched
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
    b.charter(s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,C1)))],s3); b.verdict(s2,p); b.verdict(s3,p); l=b.land(s0,p)
    rv=b.put(s1,'block',b.m.E[l].body,seen=keep); before=b.status(l); b.land(s2,None,change=[],X='charter')
    ok('A132 a co-orderer\'s report from a reach that left out a rule change unmatches the block at the pin',rv is not None and rv in b.m.valid and b.m.valid[rv][1] and before=='matched' and b.status(l)=='unmatched')
    # Q32: judged again under a version this kernel lacks, the block is held, never branded
    log=[]
    class Rec3(M):
        def admit(s_,e): log.append(e); return super().admit(e)
    b=Book(genesis(J4,{'charter':C1,'main':cert(1,C1)}),Rec3); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
    b.charter(s3,[('kernel',None,('kernel',2))],s3); l=b.land(s0,p,seen=keep); b.land(s2,None,change=[],X='charter')
    k1=M(b.m.gen,[],{1}); idx=[k1.admit(e) for e in log]; Rk=sum(1<<i for i in idx if i is not None)
    ok('Q32 judged again under a version a kernel lacks, a block is held there',b.status(l)=='unmatched' and k1.status(Rk,'main',k1.valid[idx[l]][0],k1.line(Rk))=='held')
    # Q31: re-judged where the block before isn't on the chain, the report is unmatched
    J3={'s0':EVERY,'s1':EVERY,'s2':EVERY}
    b=Bk(genesis(J3,{'charter':C1,'main':cert(1,C1)})); k=b.put(s1,'share',dict(acts=EVERY,may=False,max=None,at=None))
    c=b.charter(s2,[('memo',None,('memo',1))],s2); a=b.land(k,None,change=[('x',None,1)],X='main',seen=[k])   # a change of any entry (P250); a rule loosened here no longer helps p (P251)
    p=b.propose(s1,[('a',None,1)],seen=[a]); b.put(s1,'ruling',dict(target=p,say='approve'),[a,p]); v=b.verdict(s1,p,seen=[a,p]); l=b.land(s0,p,seen=[k,a,p,v])
    sn=blind(b,[l]); rev=b.put(s1,'unshare',dict(of=k,honor={}),sn); sn=blind(b,[l])
    q=b.propose(s2,[('note',None,('note',1))],X='charter',seen=sn); ap=b.put(s2,'ruling',dict(target=q,say='approve'),seen=sn+[q]); c2=b.land(s2,q,X='charter',seen=sn+[q,ap])
    again=b.put(s2,'block',dict(b.m.E[a].body)); pin=b.land(s0,None,change=[],X='charter')
    ok('Q31 where the synced set lacks the block before, it is taken as the pin settles it, and judged',None not in (c,a,l,rev,c2,again,pin) and b.status(l)=='matched')
    # A140: all honest: a rival below the landing, held by an unrelated change that pins below, doesn't sink it
    def rival_below(targets):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p1=b.propose(s1,[('a',None,1)]); b.say(s1,p1,'approve'); b.verdict(s2,p1); keep1=b.all()
        b1=b.land(s0,p1,seen=keep1); rv=b.land(s1,None,change=[('z',None,1)],seen=keep1)
        base=keep1+[b1]; p2=b.propose(s3,[('b',None,1)],seen=base); a2=b.put(s3,'ruling',dict(target=p2,say='approve'),seen=base+[p2])
        v2=b.verdict(s2,p2,seen=base+[p2,a2]); b2=b.land(s0,p2,seen=base+[p2,a2,v2])
        sn=blind(b,[b2]); q=b.propose(s3,[('note',None,('note',1))],X='charter',seen=sn); ap=b.put(s3,'ruling',dict(target=q,say='approve'),seen=sn+[q]); c=b.land(s3,q,X='charter',seen=sn+[q,ap])
        for t in targets:
            ch=b.ch(); bid={'b1':b.m.valid[b1][0],'b2':b.m.valid[b2][0]}[t]; b.put(s2,'block',dict(commons='charter',prev=ch.at,change=(),root=root_of(ch.state),proposal=None,pins={'main':bid}))
        return None not in (rv,c) and b.m.E[c].body['pins']['main']==G and b.status(b2)=='matched' and b.m.done(p2,'main',b.R(),b.ch())
    ok('A140 a halting rival below, held by an unrelated change, leaves an honest landing matched',rival_below(['b2']) and rival_below(['b1','b2']))
    def charter_blind(b,u,change,xs,pins_below=False):
        sn=blind(b,xs); q=b.propose(u,change,X='charter',seen=sn); a=b.put(u,'ruling',dict(target=q,say='approve'),seen=sn+[q])
        if not pins_below: return b.land(u,q,X='charter',seen=sn+[q,a])
        R_=0
        for j in sn+[q,a]: R_|=b.m.reach[j]
        ch=b.m.line(R_); new=model.apply(ch.state,b.m.E[q].body['change'])
        return b.put(u,'block',dict(commons='charter',prev=ch.at,change=b.m.E[q].body['change'],root=root_of(new),proposal=q,pins=dict(ch.pins)),seen=sn+[q,a])
    # A133: after a race, a later veto and a checkpoint by a key holding only order, both without the landing, change nothing
    def griefed(share):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,VET)})); g=b.put(s3,'share',dict(acts=('order',),may=False,max=None,at=None)) if share else s1
        p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all(); b.charter(s3,[('note',None,('note',1))],s3)
        l=b.land(s0,p,seen=keep); y=b.m.permits(p,b.m.reach[l]&~(1<<l),s0)
        v=b.put(s1,'ruling',dict(target=p,say='veto'),seen=blind(b,[l])); c2=b.land(g,None,change=[],X='charter',seen=blind(b,[l])); pin=b.land(s2,None,change=[],X='charter')
        return None not in (v,c2,pin) and b.status(l)=='matched'
    ok('A133 a checkpoint holding a later veto, without the landing, changes nothing at the pin',griefed(False) and griefed(True))
    # A134: a charter block that holds another first report of the same block is left out for none of them
    def two_reports(held):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
        l=b.land(s0,p,seen=keep); rv=b.put(s1,'block',dict(b.m.E[l].body),seen=keep)
        c=charter_blind(b,s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,C1)))],{'rv':[l],'none':[l,rv]}[held],True)
        pin=b.land(s2,None,change=[],X='charter'); return None not in (rv,c,pin) and rv in b.m.valid,b.status(l)
    ok('A134 a rule change that held another report of the block, not this one, applies to this one',two_reports('rv')==(True,'unmatched') and two_reports('none')==(True,'unmatched'))
    def two_note():
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
        l=b.land(s0,p,seen=keep); rv=b.put(s1,'block',dict(b.m.E[l].body),seen=keep); c=charter_blind(b,s3,[('note',None,('note',1))],[l],True)
        b.land(s2,None,change=[],X='charter'); return None not in (rv,c) and b.status(l)=='matched'
    ok('A134 an unrelated change that held one report and not the other leaves the block matched',two_note())
    # Q36: unmatched at a re-judgment comes before held; a kernel that lacks one re-judgment's version agrees
    log=[]
    class Rec4(M):
        def admit(s_,e): log.append(e); return super().admit(e)
    b=Book(genesis(J4,{'charter':C1,'main':cert(1,C1)}),Rec4); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
    l=b.land(s0,p,seen=keep); rv=b.put(s1,'block',dict(b.m.E[l].body),seen=keep)
    c1=charter_blind(b,s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,C1)))],[l,rv],True); c2=charter_blind(b,s3,[('kernel',None,('kernel',3))],[l],True)
    pin=b.land(s2,None,change=[],X='charter'); k2=M(b.m.gen,[],{1,2}); idx=[k2.admit(e) for e in log]; Rk=sum(1<<i for i in idx if i is not None)
    ok('Q36 unmatched at a re-judgment comes before held, and kernels agree',None not in (c1,c2,pin) and b.status(l)=='unmatched' and None not in idx and k2.status(Rk,'main',k2.valid[idx[l]][0],k2.line(Rk))=='unmatched')
    # A135: a block matched at its pin only through a ruling the left-out block held shows that ruling's mark
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('all',C1,('met',)))},[T])); ev=b.put(s3,'share',dict(acts=('evidence/test',),may=False,max=None,at=None))
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s1,T,'pass',p,[(None,'',None,'full')]); b.verdict(s2,p); keep=b.all()
    l=b.land(s0,p,seen=keep); f=b.evidence(ev,T,'fail',p,[(None,'',None,'full')],base=G,seen=blind(b,[l])); x=b.put(s1,'ruling',dict(target=f,say='set-aside'),seen=blind(b,[l]))
    c=charter_blind(b,s3,[('note',None,('note',1))],[l]); pin=b.land(s2,None,change=[],X='charter')
    R_,ch_=b.R(),b.ch(); bid=b.m.valid[l][0]; js=b.m.pin_judgments(b.m.reports(bid,1,R_,'main',ch_),'main',1,ch_)
    ok('A135 a block matched at its pin through a ruling it never saw carries that ruling\'s mark',None not in (f,x,c,pin) and b.status(l)=='matched' and any(J not in (None,'held') and J['open'] and x in J['mark'] for _,J in js) and x in b.m.block_marks(R_,'main',bid,ch_))
    ok('A185 its bare status reads the pin\'s re-judgment bare: unmatched bare, though its report was open bare',b.m.bstatus(R_,'main',bid,ch_)=='unmatched' and b.m.bare_match(l))
    # A136: a report that is no first report at the pin shields nothing: dead before the change, or revoked after it
    def shield(rule,verdict,when):
        b=Bk(genesis(J4,{'charter':C1,'main':rule})); k=b.put(s0,'share',dict(acts=('order',),may=False,max=None,at=None))
        p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
        if verdict: b.verdict(s2,p)
        keep=b.all(); c=b.m.chain(b.R(),'main',b.ch())[0]; new=model.apply(b.m.manifest(c[-1]),(('a',None,1),))
        j0=b.put(k,'block',dict(commons='main',height=len(c),prev=c[-1],change=(('a',None,1),),root=root_of(new),outside=None,proposal=None),seen=keep)
        if when=='before': b.put(s0,'unshare',dict(of=k,honor={}))
        b.say(s3,p,'veto'); c1=charter_blind(b,s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,VET)))],[],True)   # pins below
        if when=='after': b.put(s0,'unshare',dict(of=k,honor={}))
        l=b.land(s0,p,seen=keep); b.land(s2,None,change=[],X='charter')
        return None not in (j0,c1,l) and b.m.valid[j0][0]==b.m.valid[l][0] and b.status(l)=='unmatched' and not b.m.done(p,'main',b.R(),b.ch())
    ok('A136 a report dead before the change, or revoked after it, shields no landing from the pin',all(shield(r_,v_,w_) for r_,v_ in ((cert(1,VET),True),(VET,False)) for w_ in ('before','after')))
    # A137: a co-orderer's report of the same block, naming no proposal or made by a judge, sinks it: blocks §5, stated
    def rival(kind):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
        l=b.land(s0,p,seen=keep)
        if kind: body=dict(b.m.E[l].body); body['proposal']=None if kind=='none' else p; b.put(s2,'block',body,seen=keep)
        b.land(s3,None,change=[],X='charter'); return b.status(l)
    ok('A137 a rival report naming no proposal, or by the only judge, sinks an honest landing (stated)',rival(None)=='matched' and rival('none')=='unmatched' and rival('same')=='unmatched')
    # Q36: a kernel that lacks a version says unmatched where a report it can judge is unmatched, before and after the pin
    def order(pin):
        log=[]
        class Rec5(M):
            def admit(s_,e): log.append(e); return super().admit(e)
        b=Book(genesis(J4,{'charter':C1,'main':C1}),Rec5); p=b.propose(s1,[('a',None,1)]); early=b.all(); b.say(s1,p,'approve')
        b.charter(s3,[('kernel',None,('kernel',3))],s3); j1=b.land(s0,p); j2=b.put(s2,'block',dict(b.m.E[j1].body),seen=early)
        if pin: b.land(s3,None,change=[],X='charter')
        k=M(b.m.gen,[],{1,2}); idx=[k.admit(e) for e in log]; Rk=sum(1<<i for i in idx if i is not None)
        return b.status(j1),k.status(Rk,'main',k.valid[idx[j1]][0],k.line(Rk))
    ok('Q36 unmatched before held, where a report a kernel can judge is unmatched',order(False)==('unmatched','unmatched') and order(True)==('unmatched','unmatched'))
    # A777: a block matched in its reports, first pinned after a charter block that reached them and set a version a
    # kernel lacks, is held there by that kernel, which can't know what the version's pins judge; a full one, matched (P350)
    def lacking_pin():
        log=[]
        class Rec6(M):
            def admit(s_,e): log.append(e); return super().admit(e)
        b=Book(genesis(J4,{'charter':C1,'main':C1}),Rec6); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p)
        c=charter_blind(b,s3,[('kernel',None,('kernel',3))],[],True); pin=b.land(s2,None,change=[],X='charter')   # c reaches l, pins nothing new
        k=M(b.m.gen,[],{1,2}); idx=[k.admit(e) for e in log]; Rk=sum(1<<i for i in idx if i is not None)
        return None not in (l,c,pin) and None not in idx and (b.m.reach[c]>>l)&1==1 and b.status(l)=='matched' and k.status(Rk,'main',k.valid[idx[l]][0],k.line(Rk))=='held'
    ok('A777 a block first pinned under a version a kernel lacks is held there, not matched',lacking_pin())
    # A800, A1 of K1's second round: a version a kernel lacks, in force with rulings only through a waiver, the bare one
    # implemented. A proposal landed after it is held with rulings and matched bare: where it stands that kernel judges
    # no state with rulings and keeps each bare state, the landing's, closed both ways (P355, P363)
    def kept_bare():
        log=[]
        class Rec7(M):
            def admit(s_,e): log.append(e); return super().admit(e)
        TT=ob('main','',None,kinds=('test',)); RW=ob('charter','',None,kinds=('review',))
        b=Book(genesis(J4,{'charter':('all',C1,('met',)),'main':('all',C1,('met',))},[RW,TT]),Rec7)
        q=b.propose(s0,[('kernel',None,('kernel',3))],X='charter'); b.say(s1,q,'approve'); b.say(s2,q,'waive',ob=oid(RW)); c=b.land(s0,q,X='charter')
        p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s2,TT,'pass',p); l=b.land(s0,p)
        k=M(b.m.gen,[],{1,2}); idx=[k.admit(e) for e in log]; Rk=sum(1<<i for i in idx if i is not None)
        if None in (c,l) or None in idx: return False
        bid=k.valid[idx[l]][0]; J=k.judge(idx[p],Rk); st=J['states'].get(oid(TT))
        return (k.status(Rk,'main',bid,k.line(Rk)),k.bstatus(Rk,'main',bid,k.line(Rk)))==('held','matched') and st is not None and st[:2]==(None,'met') and not J['open'] and J['bare'] is False
    ok('A800 a landing held with rulings only keeps its bare states where it stands, a kernel lacking the version with rulings',kept_bare())
    # A138: another proposal's report of the same block, past its veto, is judged again for itself: no report shields another
    GATE=ob('main','',None,('test',),scope=('s0','s0\0'),standing=True,q='gate'); MET=('all',('met',),VET)
    def other(with_r1):
        b=Bk(genesis(J4,{'charter':C1,'main':MET})); p1=b.propose(s1,[('a',None,1)]); b.say(s1,p1,'approve')
        p2=b.propose(s0,[('a',None,1)],obliges=(GATE,)); b.say(s0,p2,'approve'); b.evidence(s0,GATE,'pass',p2,[(None,'',None,'full')]); keep=b.all()
        r1=b.land(s1,p1,seen=keep) if with_r1 else None; b.say(s3,p2,'veto')
        c=charter_blind(b,s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,MET)))],[],True); r2=b.land(s0,p2,seen=keep); b.land(s2,None,change=[],X='charter')
        return None not in (c,r2) and b.status(r2)=='unmatched' and not b.m.done(p2,'main',b.R(),b.ch())
    ok('A138 an honest report of the block for another proposal shields nothing',other(False) and other(True))
    # A137: any co-orderer's report of the block that isn't matched sinks it: before the verdict, before the approval,
    # another unapproved proposal, a later veto; no judge needed
    def sink(kind):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,VET,('s2','s2\0'))})); p=b.propose(s1,[('a',None,1)]); pre_ap=b.all(); b.say(s1,p,'approve'); pre_v=b.all(); b.verdict(s2,p); keep=b.all()
        l=b.land(s0,p,seen=keep); body=dict(b.m.E[l].body)
        if kind=='a': seen=pre_v
        elif kind=='b': seen=pre_ap
        elif kind=='c': q=b.propose(s3,[('a',None,1)],seen=keep); body['proposal']=q; seen=keep+[q]
        else: v=b.put(s1,'ruling',dict(target=p,say='veto'),seen=keep); seen=keep+[v]
        r=b.put(s3,'block',body,seen=seen); before=b.status(l); b.land(s1,None,change=[],X='charter')
        return r in b.m.valid and before=='unmatched' and b.status(l)=='unmatched'
    ok('A137 any unmatched co-report of the block, by a key that judges nothing, sinks it',all(sink(k) for k in 'abcd'))
    # A139: judged as if synced, a report sees what the left-out block held, co-reports included: an at-block ending
    # they trigger applies there
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); jk=b.put(s2,'share',dict(acts=('verdict',),may=False,max=None,at=('main',1)))
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); base=b.all(); vj=b.verdict(jk,p,seen=base); v3=b.verdict(s3,p,seen=base)
    l=b.land(s3,p,seen=base+[vj]); rv=b.put(s1,'block',dict(b.m.E[l].body),seen=base+[v3]); y=b.status(l)
    c=charter_blind(b,s2,[('note',None,('note',1))],[l],True); b.land(s0,None,change=[],X='charter')
    ok('A139 a co-report the left-out change held ends a share at that height in the synced judgment',None not in (rv,c) and b.m.valid[l][1] and b.m.valid[rv][1] and y=='matched' and b.status(l)=='unmatched')
    def pin_to(b,pins):
        ch=b.ch(); P_=dict(ch.pins); P_.update(pins); return b.put(s2,'block',dict(commons='charter',prev=ch.at,change=(),root=root_of(ch.state),proposal=None,pins=P_))
    # A142: at the pin too, standing obligations come only from blocks below the report (judging section 7, A141)
    St3=ob('main','c','z',('test',),standing=True); RULE3=cert(1,('all',('met',),C1))
    b=Bk(genesis(J4,{'charter':C1,'main':RULE3})); p1=b.propose(s1,[('c',None,1)]); b.say(s1,p1,'approve'); b.verdict(s2,p1); keep1=b.all()
    j=b.land(s0,p1,seen=keep1); j2=b.put(s1,'block',dict(b.m.E[j].body),seen=keep1); base=[x for x in b.all() if x!=j]
    p3=b.propose(s3,[('x',None,1)],seen=base,obliges=(St3,)); a3=b.put(s3,'ruling',dict(target=p3,say='approve'),seen=base+[p3])
    e3=b.evidence(s3,St3,'pass',p3,[(None,'c','z','full')],base=j2,seen=base+[p3,a3]); v3=b.verdict(s2,p3,seen=base+[p3,a3,e3]); b2=b.land(s1,p3,seen=base+[p3,a3,e3,v3])
    c=charter_blind(b,s3,[('note',None,('note',1))],[j],True); pin=pin_to(b,{'main':b.m.valid[b2][0]})
    ok('A142 a standing obligation from a block above binds no report at its pin',None not in (j2,b2,c,pin) and b.status(j)=='matched' and b.status(b2)=='matched')
    # A143: all honest, another commons the evidence read has a rival the left-out change held; the pin settled it
    TS2=ob('main','',None,('test',),reads=('side',))
    def side_rival(rival,change):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('all',C1,('met',))),'side':C1},[TS2],more={'commons/side':('commons',)}))
        y1=b.land(s0,None,change=[('t',None,1)],X='side',seen=[]); yr=b.land(s3,None,change=[('u',None,1)],X='side',seen=[]) if rival else None
        keep=[y1]; p=b.propose(s1,[('a',None,1)],seen=keep); a=b.put(s1,'ruling',dict(target=p,say='approve'),seen=keep+[p])
        ev=b.evidence(s1,TS2,'pass',p,[(None,'',None,'full'),('side','',None,'full')],base=G,heads=[('side',y1)],seen=keep+[p,a]); v=b.verdict(s2,p,seen=keep+[p,a,ev]); l=b.land(s0,p,seen=keep+[p,a,ev,v])
        if change: c=charter_blind(b,s3,[('note',None,('note',1))],[l,y1],True)
        pin=pin_to(b,{'main':b.m.valid[l][0],'side':b.m.valid[y1][0]})
        return pin is not None and b.m.valid[l][1] and b.status(l)=='matched' and b.m.done(p,'main',b.R(),b.ch())
    ok('A143 a rival on another commons, held by an unrelated change, leaves an honest landing matched: the pin settles it',side_rival(False,True) and side_rival(True,False) and side_rival(True,True))
    # A143, nested: a re-judgment on a chain the pin settles reads a block below, itself judged again at its own pin on
    # a chain that pin settles; the outer one's settled chain still holds after, for the judged decision its verdicts sign
    def nested():
        s4=S('s4'); b=Bk(genesis({'s%d'%i:EVERY for i in range(5)},{'charter':C1,'main':cert(1,('all',C1,('met',))),'side':C1},[TS2],more={'commons/side':('commons',)}))
        y1=b.land(s0,None,change=[('t',None,1)],X='side',seen=[]); b.land(s3,None,change=[('u',None,1)],X='side',seen=[])
        keep=[y1]; p1=b.propose(s1,[('a',None,1)],seen=keep); a1=b.put(s1,'ruling',dict(target=p1,say='approve'),seen=keep+[p1])
        e1=b.evidence(s1,TS2,'pass',p1,[(None,'',None,'full'),('side','',None,'full')],base=G,heads=[('side',y1)],seen=keep+[p1,a1]); v1=b.verdict(s2,p1,seen=keep+[p1,a1,e1])
        j1=b.land(s0,p1,seen=keep+[p1,a1,e1,v1]); c1=charter_blind(b,s3,[('note',None,('note',1))],[j1,y1],True); pin1=pin_to(b,{'main':b.m.valid[j1][0],'side':b.m.valid[y1][0]})
        y2=b.land(s0,None,change=[('t2',None,1)],X='side'); p2=b.propose(s1,[('b',None,1)]); b.say(s1,p2,'approve')
        e2=b.evidence(s1,TS2,'pass',p2,[(None,'',None,'full'),('side','',None,'full')],base=j1,heads=[('side',y2)]); v2=b.verdict(s2,p2); j2=b.land(s0,p2)
        yr2=b.land(s4,None,change=[('u2',None,1)],X='side',seen=[y1]); c2=charter_blind(b,s4,[('note2',None,('note',1))],[j2],True)
        pin2=pin_to(b,{'main':b.m.valid[j2][0],'side':b.m.valid[y2][0]})
        m2=M(dict(b.m.gen),[])                                               # and on a fresh model, the upper block first, so
        for e in b.m.E: m2.admit(e) if e is not None else (m2.E.append(None),m2.reach.append(0))   # the lower is judged inside it (P258)
        m2.pinmemo.clear(); m2.memo={}; R2=sum(1<<i for i,e in enumerate(m2.E) if e is not None); up=m2.status(R2,'main',m2.valid[j2][0],m2.line(R2))
        return None not in (c1,pin1,e2,v2,j2,yr2,c2,pin2) and b.m.true(v2) and b.status(j1)=='matched' and b.status(j2)=='matched' and up=='matched'
    ok('A143 a re-judgment nested in another leaves the outer one its settled chains',nested())
    # A144: a block off the chain its first pin settles isn't judged again; its status stays as blocks section 5 gives it
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); g=b.all(); a1=b.land(s0,None,change=[('a',None,1)],seen=g); r1=b.land(s1,None,change=[('r',None,1)],seen=g)
    a2=b.land(s0,None,change=[('a2',None,1)],seen=g+[a1]); base=g+[r1]; p=b.propose(s3,[('q',None,1)],seen=base); ap=b.put(s3,'ruling',dict(target=p,say='approve'),seen=base+[p])
    v=b.verdict(s2,p,seen=base+[p,ap]); r2=b.land(s1,p,seen=base+[p,ap,v]); c=charter_blind(b,s3,[('note',None,('note',1))],[r2],True); pre=b.status(r2)
    pin=pin_to(b,{'main':b.m.valid[a2][0]}); bid=b.m.valid[r2][0]
    ok('A144 a block off the chain its pin settles is not judged again',None not in (a2,r2,c,pin) and bid not in b.m.chain(b.R(),'main',b.ch())[0] and pre==b.status(r2)=='matched' and b.m.pin_judgments(b.m.reports(bid,2,b.R(),'main',b.ch()),'main',2,b.ch())==[])
    # Q28: a landing unmatched at its pin carries nothing out, and its standing obligations don't bind
    STAND=ob('main','',None,('review',),standing=True)
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)],obliges=(STAND,)); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
    b.charter(s3,[('kernel',None,('kernel',2))],s3); l=b.land(s0,p,seen=keep); q=b.propose(s1,[('b',None,1)]); x=oid(STAND) in b.m.obligations(q,b.R(),b.ch())
    b.land(s2,None,change=[],X='charter'); q2=b.propose(s1,[('c',None,1)])
    ok('Q28 unmatched at its pin, a landing carries nothing out and binds no standing obligation',x and b.status(l)=='unmatched' and oid(STAND) not in b.m.obligations(q2,b.R(),b.ch()) and not b.m.done(p,'main',b.R(),b.ch()))
    # Q24: a verdict counts again when a closed decision reopens on the same block, rule and version
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,VET)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); x=b.say(s3,p,'veto'); y=b.opens(p); b.say(s0,x,'set-aside')
    ok('Q24 a verdict counts again once the decision reopens',not y and b.opens(p))
    # ---- draft 13: verdicts, versions and pins on the bare line
    RV=ob('charter','',None,kinds=('review',)); RC=('all',C1,('met',))
    def via(b,change,u=s0):
        q=b.propose(u,change,X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); return b.land(u,q,X='charter'),w
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,C1)},[RV])); cb,w=via(b,[('rule/main',b.ch().state['rule/main'],('rule',cert(1,('any',C1,('met',)))))])
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.verdict(s2,p); J=b.m.judge(p,b.R(),None,None,s0); t=b.m.twin(b.ch())
    ok('A205 a verdict under a rule in force only through a waiver was judged by what the waiver changed: current with rulings, unknown bare, so open, unknown bare and marked by the waiver',cb is not None and b.m.true(v) and not t.inforce
       and J['open'] and J['bare'] is UNK and w in J['mark'] and model.rdig(t,'main')!=b.m.E[v].body['rule'] and b.m.bare_call(b.m.vunknown,v))
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,C1)},[RV])); cb,w=via(b,[('kernel',None,('kernel',2))])
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.verdict(s2,p); J=b.m.judge(p,b.R(),None,None,s0); t=b.m.twin(b.ch())
    ok('A206 a kernel version in force only through a waiver: bare, the version before, so a verdict under the new one was judged by what the waiver changed, and is unknown bare; the waiver marks it',cb is not None and b.m.kv(b.ch())==2 and b.m.kv(t)==1
       and b.m.E[v].body['kernel']==2 and J['open'] and J['bare'] is UNK and w in J['mark'])
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,C1)},[RV])); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all(); l=b.land(s0,p,seen=keep)
    sn=blind(b,[l]); q=b.propose(s3,[('kernel',None,('kernel',2))],X='charter',seen=sn); a=b.put(s3,'ruling',dict(target=q,say='approve'),seen=sn+[q]); w=b.put(s2,'ruling',dict(target=q,say='waive',ob=oid(RV)),seen=sn+[q,a])
    c=b.land(s3,q,X='charter',seen=sn+[q,a,w]); pin=b.land(s2,None,change=[],X='charter'); R_=b.R(); ch_=b.ch(); bid=b.m.valid[l][0]
    ok('A207 a left-out change in force only through a waiver: judged again at the pin under its version, unmatched; bare it changed nothing, so matched bare, marked by the waiver',None not in (c,pin)
       and b.status(l)=='unmatched' and b.m.bstatus(R_,'main',bid,ch_)=='matched' and w in b.m.block_marks(R_,'main',bid,ch_) and not b.m.twin(b.m.blocks[c]).inforce)
    VT=('all',C1,('none','veto',ALL,()))
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,VT)},[RV])); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all(); l=b.land(s0,p,seen=keep)
    sn=blind(b,[l]); vt=b.put(s3,'ruling',dict(target=p,say='veto'),seen=sn); sn=blind(b,[l]); q=b.propose(s3,[('note',None,('note',1))],X='charter',seen=sn); a=b.put(s3,'ruling',dict(target=q,say='approve'),seen=sn+[q])
    w=b.put(s2,'ruling',dict(target=q,say='waive',ob=oid(RV)),seen=sn+[q,a]); c=b.land(s3,q,X='charter',seen=sn+[q,a,w]); pin=b.land(s2,None,change=[],X='charter'); R_=b.R(); ch_=b.ch(); bid=b.m.valid[l][0]
    ok('A207 a left-out change in force only through a waiver, holding a veto: judged again with rulings and unmatched; bare it changed nothing and the veto it held counts for nothing there',None not in (vt,c,pin)
       and (b.m.reach[c]>>vt)&1 and b.status(l)=='unmatched' and b.m.bstatus(R_,'main',bid,ch_)=='matched')
    NR={'s%d'%i:EVERY+('narrow/review',) for i in range(4)}
    b=Bk(genesis(NR,{'charter':('all',cert(1,C1),('met',)),'main':C1},[RV])); q0=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q0,'approve'); w=b.say(s2,q0,'waive',ob=oid(RV)); b.verdict(s3,q0); cb=b.land(s0,q0,X='charter')
    q=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q,'approve'); b.evidence(s3,RV,'pass',q,[(None,'note2','note2\0','full')]); v=b.verdict(s2,q); J=b.m.judge(q,b.R(),None,None,s0); t=b.m.twin(b.ch())
    c2=b.land(s0,q,X='charter'); t2=b.m.twin(b.m.blocks[c2]) if c2 is not None else None
    ok('A216 a charter verdict names the last change with rulings, one in force only through a waiver: bare it is unknown, never read on the bare line, so the honest change it certified is unknown in force bare and the waiver is named',
       cb is not None and b.m.true(v) and b.m.E[v].body['at']==cb and model.last_change(t)==G and J['open'] and J['bare'] is UNK and J['mark']=={w} and J['states'][oid(RV)][:2]==('met','met')
       and c2 is not None and t2 is UNKLINE)
    # A216: the same with review evidence read on the whole charter, under a certified rule/charter: every later honest change in force bare
    b=Book(JS0.genesis(J4,{'charter':('all',cert(1,C1),('met',)),'main':('count','approve',ALL,2,())},[RV]),M); q0=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q0,'approve'); w=b.say(s2,q0,'waive',ob=oid(RV)); b.verdict(s3,q0); c1=b.land(s0,q0,X='charter')
    cs=[]
    for chg in ([('note2',None,('note',2))],[('rule/main',b.ch().state['rule/main'],('rule',C1))]):
        q=b.propose(s1,chg,X='charter'); b.say(s1,q,'approve'); b.evidence(s3,RV,'pass',q,[]); b.verdict(s2,q); cs.append(b.land(s0,q,X='charter'))
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); J=b.m.judge(p,b.R(),None,None,s0)
    ok('A216 under a certified rule/charter, after one waiver: each later honest change is unknown in force bare, and a main proposal under the rule one set is open, unknown bare, marked by the waiver',
       None not in [c1]+cs and b.m.inforce(b.m.blocks[c1]) is False and all(b.m.inforce(b.m.blocks[c]) is UNK for c in cs) and J['open'] and J['bare'] is UNK and J['mark']=={w})
    # A219: an act bare: a seat set only through a waiver is permitted with rulings and not bare; one removed only through a waiver, the reverse
    b=Bk(genesis(J4,{'charter':RC,'main':C1},[RV])); cb,w=via(b,[('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))]); s4=('seat',cb,'s4'); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
    b2=Bk(genesis(J4,{'charter':RC,'main':C1},[RV])); cb2,w2=via(b2,[('root/s3',('root',),None),('seat/s3',b2.ch().state['seat/s3'],None)]); p2=b2.propose(s1,[('a',None,1)]); b2.say(s1,p2,'approve')
    ok('A219 an act bare: a seat set only through a waiver may act with rulings and not bare; a seat removed only through one, bare and not with rulings',None not in (cb,cb2)
       and b.m.permits(p,b.R(),s4) and b.m.bare_permits(p,b.R(),s4) is False and not b2.m.permits(p2,b2.R(),s3) and b2.m.bare_permits(p2,b2.R(),s3) is True)
    # ---- draft 15: a verdict judged by what a charter ruling changed is unknown bare; one that wasn't stays known
    def note(b): return via(b,[('note',None,('note',1))])
    # A237: a verdict made before a waiver landed a note, and one made after, on main, under a rule the note didn't change: both known, so a decision needing two is open both ways
    b=Bk(genesis(J4,{'charter':RC,'main':cert(2,C1)},[RV])); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v1=b.verdict(s2,p); cb,w=note(b); v2=b.verdict(s3,p); J=b.m.judge(p,b.R(),None,None,s0)
    ok('A237 verdicts on main, before and after a waiver that landed only a note: neither was judged by what it changed, so both count bare, and the decision is open both ways, unmarked',
       cb is not None and not b.m.bare_call(b.m.vunknown,v1) and not b.m.bare_call(b.m.vunknown,v2) and J['open'] and J['bare'] is True and not J['mark'])
    # A238: a verdict whose judged decision, bare in its own reach, is unknown: unknown bare; Kleene's rules count it
    OC=ob('main','',None,kinds=('test',),reads=('charter',))
    def oc(t):
        b=Bk(genesis(J4,{'charter':RC,'main':cert(t,('all',C1,('met',)))},[RV,OC])); cb,w=note(b); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
        b.evidence(s3,OC,'pass',p,[],heads=(('charter',cb),)); v1=b.verdict(s2,p); return b,p,v1,w
    b,p,v1,w=oc(1); J=b.m.judge(p,b.R(),None,None,s0)
    ok('A238 a verdict whose judged decision is unknown bare in its own reach: its currency is unknown bare, so a decision needing it is open, unknown bare, marked by the waiver',
       b.m.ownbare[v1] is UNK and J['open'] and J['bare'] is UNK and w in J['mark'])
    b,p,v1,w=oc(2); J=b.m.judge(p,b.R(),None,None,s0)
    ok('A238 one verdict whose currency is unknown bare, where two are needed: closed both ways, unmarked, since however it would count, it falls short',not J['open'] and J['bare'] is False and not J['mark'])
    b2=Bk(genesis(J4,{'charter':RC,'main':cert(1,C1)},[RV])); cb2,w2=note(b2); p2=b2.propose(s1,[('a',None,1)]); b2.say(s1,p2,'approve'); x1=b2.verdict(s2,p2)
    q=b2.propose(s1,[('rule/main',b2.ch().state['rule/main'],('rule',cert(2,C1)))],X='charter'); b2.say(s1,q,'approve'); b2.evidence(s3,RV,'pass',q,[]); c2=b2.land(s0,q,X='charter')
    ok('A239 after a change unknown in force bare, every bare value on the line is unknown: the decision, the version, and whether an act is permitted',c2 is not None and b2.m.inforce(b2.m.blocks[c2]) is UNK
       and b2.m.judge(p2,b2.R(),None,None,s0)['bare'] is UNK and b2.m.bare_permits(p2,b2.R(),s0) is UNK and b2.m.twin(b2.ch()) is UNKLINE)
    # A240: a kernel lacking a version, whose walk meets a held block naming the proposal below a matched one naming it too:
    # it can't say where the proposal landed, so it judges none (as a proof holds, proofs A169)
    b=Book(genesis(J4,{'charter':C1,'main':C1}),JS0.recorded(M)); m=b.m
    sw=b.charter(s2,[('kernel',None,('kernel',2))],s3); k0=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None),seen=[]); p=b.propose(s1,[('a',None,1)],seen=[])
    lo1=b.land(k0,p,seen=[k0,p]); ap=b.put(s1,'ruling',dict(target=p,say='approve'),seen=[p]); mid=b.land(s0,None,change=[('a',1,None)],seen=[lo1])
    hi=b.land(s0,p,seen=[mid,ap]); lo2=b.put(s3,'block',dict(m.E[lo1].body),seen=[sw,ap,lo1]); un=b.put(s0,'unshare',dict(of=k0,honor={}))
    k=M(m.gen,[],{1},m.kernels)
    for e in m.log: k.admit(e)
    R_=b.R(); Jk=k.judge(p,R_); Jf=m.judge(p,R_); bid=m.valid[lo2][0]
    ok('A240 a kernel lacking a version meets a held block naming the proposal below a matched one: it judges none, where a full kernel has it landed by the lower block',None not in (sw,lo1,hi,lo2,un)
       and m.landed_at(p,R_,b.ch())==lo2 and k.status(R_,'main',bid,k.line(R_))=='held' and k.landed_at(p,R_,k.line(R_))=='held' and 'landed' not in Jk and not Jk['open'] and Jf.get('landed')==(lo2,lo2))
    # A245: a re-judgment at a pin whose bare result is unknown: a fail that read what a waiver changed, held by the
    # left-out change and not by the report, leaves the block's bare status unknown, never unmatched
    OCn=ob('main','',None,kinds=('test',),reads=('charter',))
    b=Bk(genesis(NR,{'charter':RC,'main':cert(1,('all',C1,('met',)))},[RV,OCn])); cb,w=note(b)
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s3,OCn,'pass',p,[(None,'a','a\0','full')]); b.verdict(s2,p); keep=b.all(); l=b.land(s0,p,seen=keep)
    sn=blind(b,[l]); X_=b.m.mani(cb,'charter'); f=b.put(s3,'evidence',dict(ob=oid(OCn),result='fail',kind='test',p=p,base=G,heads=(('charter',cb),),slices=(('charter','note','note\0','full',b.m.rr(X_,'note','note\0','full')),),unpinned=False,commons='main'),seen=sn)
    sn=blind(b,[l]); q=b.propose(s1,[('note2',None,('note',2))],X='charter',seen=sn); a_=b.put(s1,'ruling',dict(target=q,say='approve'),seen=sn+[q])
    ev=b.put(s3,'evidence',dict(ob=oid(RV),result='pass',kind='review',p=q,base=cb,heads=(),slices=((None,'note2','note2\0','full',b.m.rr(model.apply(X_,b.m.E[q].body['change']),'note2','note2\0','full')),),unpinned=False,commons='charter'),seen=sn+[q])
    c=b.land(s1,q,X='charter',seen=sn+[q,a_,ev]); pin=b.land(s2,None,change=[],X='charter'); R_=b.R(); ch_=b.ch(); bid=b.m.valid[l][0]
    ok('A245 a re-judgment at a pin whose bare result is unknown, from a fail that read what a waiver let in, held by the left-out change: unmatched with rulings, its bare status unknown, never unmatched bare',
       None not in (cb,f,c,pin) and b.m.inforce(b.m.blocks[c]) is True and b.status(l)=='unmatched' and b.m.bstatus(R_,'main',bid,ch_) is UNK)
    # A246: a charter verdict signed before a waiver landed a note counts bare: there the last change is still the block it names
    b=Bk(genesis(NR,{'charter':('all',cert(1,C1),('met',)),'main':C1},[RV])); q=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q,'approve'); b.evidence(s3,RV,'pass',q,[]); v=b.verdict(s2,q)
    q0=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,q0,'approve'); w=b.say(s2,q0,'waive',ob=oid(RV)); b.verdict(s3,q0); cb=b.land(s0,q0,X='charter'); J=b.m.judge(q,b.R(),None,None,s0)
    ok('A246 a charter verdict signed before a waiver landed a note: stale with rulings, and bare it counts, since the bare last change is the block it names; closed, open bare, marked by the waiver',
       cb is not None and not b.m.bare_call(b.m.vunknown,v) and not J['open'] and J['bare'] is True and w in J['mark'])
    # ---- draft 16: unknown is exact
    # A254: a verdict whose at isn't on the bare chain in its own reach: unknown bare, and its judged decision bare there,
    # onto that block, isn't read, so "closed bare in its own reach" never makes it known not to count
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,C1)},[RV])); cb,w=via(b,[('seat/s9',None,('seat','ks9',EVERY))]); s9=('seat',cb,'s9')
    b1=b.land(s9,None,change=[('z',None,1)]); b2=b.land(s0,None,change=[('z',1,None)]); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.verdict(s2,p); J=b.m.judge(p,b.R(),None,None,s0)
    ok('A254 a verdict onto a block that bare is on no chain, its reporter a seat only a waiver set: unknown bare, never known not to count by its judged decision there, so open, unknown bare, marked by the waiver',
       None not in (cb,b1,b2,v) and b.m.true(v) and b.m.ownbare[v] is UNK and b.m.bare_call(b.m.vunknown,v) and J['open'] and J['bare'] is UNK and w in J['mark'])
    # A255: a charter verdict naming a block in force bare whose bare charter differs from its charter with rulings: unknown
    # bare, though that block is in force bare (Q72: the same charter is every entry the same)
    RCR=('all',C1,('met',),('changes','rule/','rule0',cert(1,C1)))
    b=Bk(genesis(NR,{'charter':RCR,'main':C1},[RV])); cb,w=via(b,[('note',None,('note',1))]); q2=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q2,'approve')
    b.evidence(s3,RV,'pass',q2,[(None,'note2','note2\0','full')]); c2=b.land(s0,q2,X='charter'); q3=b.propose(s1,[('rule/main',('rule',C1),('rule',VET))],X='charter'); b.say(s1,q3,'approve')
    b.evidence(s3,RV,'pass',q3,[(None,'rule/main','rule/main\0','full')]); v3=b.verdict(s2,q3); J3=b.m.judge(q3,b.R(),None,None,s0)
    ok('A255 a charter verdict naming a change in force bare whose bare charter lacks what a waiver let in: unknown bare, so the change it certifies is open, unknown bare, marked by the waiver',
       None not in (cb,c2,v3) and b.m.E[v3].body['at']==c2 and b.m.inforce(b.m.blocks[c2]) is True and b.m.bare_call(b.m.vunknown,v3) and J3['open'] and J3['bare'] is UNK and w in J3['mark'])
    # A256: a kernel lacking a version whose bare walk alone meets a held block naming the proposal: unmatched with rulings
    # by a report it can judge, so the walk with rulings passes it; bare that report is matched and the other held, so bare
    # the block may be where it landed, and it judges none
    TT=ob('main','',None,('test',))
    b=Book(JS0.genesis(J4,{'charter':C1,'main':('all',C1,('met',))},[TT]),JS0.recorded(M)); m=b.m
    p=b.propose(s1,[('a',None,1)]); ap=b.say(s1,p,'approve'); P=b.evidence(s3,TT,'pass',p,[]); x=b.say(s0,P,'set-aside'); pre=[p,ap,P,x]
    sw=b.charter(s2,[('kernel',None,('kernel',2))],s3); rA=b.land(s0,p,seen=pre); rB=b.put(s3,'block',dict(m.E[rA].body),seen=[sw])
    k=M(m.gen,[],{1},m.kernels)
    for e in m.log: k.admit(e)
    R_=b.R(); Jk=k.judge(p,R_); Jf=m.judge(p,R_); bid=m.valid[rA][0]; kc=k.line(R_)
    ok('A256 a kernel lacking a version whose bare walk alone meets a held block naming the proposal: it judges none, where a full kernel has it landed bare and where it stands with rulings',
       None not in (sw,rA,rB) and m.valid[rB][0]==bid and k.status(R_,'main',bid,kc)=='unmatched' and k.bstatus(R_,'main',bid,kc)=='held' and k.bare_landed(p,R_,kc)=='held'
       and not Jk['states'] and not Jk['open'] and Jf.get('landed',(0,0))[0] is None and Jf['landed'][1] in (rA,rB) and not Jf['open'] and Jf['bare'] is False)
    # A257: a block's marks, found against the line as it is, take its pin's re-judgment made that way: a set-aside the
    # left-out change held, of a fail by a seat only a waiver set, changes nothing on the bare line and is named in the
    # half's marks, and so in a later decision that reads the block and differs
    SOv=ob('main','b','c',kinds=('review',),standing=True); TT=ob('main','',None,('test',))
    b=Bk(genesis(NR,{'charter':RC,'main':cert(1,('all',C1,('met',)))},[RV,TT])); cb,w=via(b,[('seat/s4',None,('seat','ks4',EVERY))]); s4=('seat',cb,'s4')
    O1=ob('main','',None,('test',),q='p1')
    p1=b.propose(s1,[('a',None,1)],obliges=(SOv,O1)); b.say(s1,p1,'approve'); b.evidence(s3,TT,'pass',p1,[]); b.evidence(s3,O1,'pass',p1,[]); b.evidence(s3,SOv,'pass',p1,[]); b.verdict(s2,p1); keep=b.all(); l1=b.land(s0,p1,seen=keep)
    sn=blind(b,[l1]); F=b.evidence(s4,O1,'fail',p1,[],seen=sn,base=G); xS=b.put(s1,'ruling',dict(target=F,say='set-aside'),seen=sn+[F])
    q2=b.propose(s3,[('note2',None,('note',2))],X='charter',seen=sn+[F,xS]); a2=b.put(s1,'ruling',dict(target=q2,say='approve'),seen=sn+[F,xS,q2])
    e2=b.evidence(s3,RV,'pass',q2,[(None,'note2','note2\0','full')],seen=sn+[F,xS,q2,a2]); c2=b.land(s3,q2,X='charter',seen=sn+[F,xS,q2,a2,e2]); pin=b.land(s2,None,change=[],X='charter')
    p2=b.propose(s1,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,SOv,'pass',p2,[]); w2=b.say(s0,p2,'waive',ob=oid(TT)); b.verdict(s2,p2)
    R_=b.R(); ch_=b.ch(); bid=b.m.valid[l1][0]; js=b.m.pin_judgments(b.m.reports(bid,1,R_,'main',ch_),'main',1,ch_); jh=b.m.pin_judgments(b.m.reports(bid,1,R_,'main',ch_),'main',1,ch_,'half'); J2=b.m.judge(p2,R_,None,None,s0)
    ok('A257 a set-aside held by the left-out change, of a fail by a seat only a waiver set: no mark in the pin\'s re-judgment bare, one in the re-judgment with the line as it is, and so named in a later decision that reads the block',
       None not in (cb,l1,F,xS,c2,pin) and b.m.inforce(b.m.blocks[c2]) is True and len(js)==1 and xS not in js[0][1]['mark'] and len(jh)==1 and xS in jh[0][1]['mark']
       and J2['open'] and J2['bare'] is False and {w2,xS}<=J2['mark'])
    # ---- draft 17
    # A264: the judgment against which marks are found reads a verdict's judged decision in its own reach with the line as it
    # is, never on the bare line: an A254 verdict is current there, so a set-aside of a fail by a seat only a waiver set,
    # which changes nothing, is named nowhere
    TR=ob('main','',None,kinds=('review',)); OC=ob('main','',None,kinds=('test',),reads=('charter',))
    b=Bk(genesis(J4,{'charter':RC,'main':('any',('met',),cert(1,C1))},[RV,TR,OC])); cb,w=via(b,[('seat/s9',None,('seat','ks9',EVERY))]); s9=('seat',cb,'s9')
    b1=b.land(s9,None,change=[('z',None,1)]); b2=b.land(s0,None,change=[('z',1,None)]); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
    b.evidence(s3,OC,'pass',p,[],base=G,heads=(('charter',cb),)); b.evidence(s3,TR,'pass',p,[],base=G); f=b.evidence(s9,TR,'fail',p,[],base=G); x=b.say(s0,f,'set-aside')
    v=b.verdict(s2,p); J=b.m.judge(p,b.R(),None,None,s0); H=b.m.jd(p,b.R(),b.ch(),None,False,(s0,False),'half')
    ok('A264 a verdict onto a block the bare chain doesn\'t hold, current with the line as it is: the decision is open, unknown bare; the judgment with the line as it is, open too, names nothing, so the set-aside is named only as the verdict\'s own judged decision names it (A268)',
       None not in (cb,b1,b2,v,x) and b.m.ownbare[v] is UNK and b.m.ownhalf[v] is True and J['open'] and J['bare'] is UNK and H['open'] and H['bare'] is True and not H['mark'] and J['mark']=={w,x}
       and x in b.m.judge(*b.m.ownctx[v],None,True)['mark'])
    # A265: a verdict unknown bare from a voice not live where the proposal was made is known not to count: that test is
    # among those listed
    b=Bk(genesis(NR,{'charter':RC,'main':cert(2,C1)},[RV])); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); cb,w=via(b,[('seat/s9',None,('seat','ks9',EVERY))]); s9=('seat',cb,'s9')
    q5=b.propose(s1,[('root/s5',None,('root',)),('seat/s5',None,('seat','ks5',EVERY))],X='charter'); b.say(s1,q5,'approve'); b.evidence(s3,RV,'pass',q5,[(None,'root/s5','root/s5\0','full'),(None,'seat/s5','seat/s5\0','full')]); c5=b.land(s0,q5,X='charter'); s5=('seat',c5,'s5')
    b1=b.land(s9,None,change=[('z',None,1)]); b2=b.land(s0,None,change=[('z',1,None)]); v2=b.verdict(s2,p); v5=b.verdict(s5,p); J=b.m.judge(p,b.R(),None,None,s0)
    ok('A265 two verdicts unknown bare under certified(2), one from a seat admitted after the proposal: that one is known not to count, so closed both ways, unmarked',
       None not in (cb,c5,b1,b2,v2,v5) and b.m.inforce(b.m.blocks[c5]) is True and b.m.true(v5) and b.m.bare_call(b.m.vunknown,v5) and not J['open'] and J['bare'] is False and not J['mark'])
    # A226: a verdict that signed closed counts bare where its judged decision was open bare in its own reach (A123). The
    # inert world, in which it signed closed, never counted it; now each world built lets it sign what that world computes
    # in its own reach, as section 4 reads it, and the oracle compares worlds with verdicts
    SO=ob('main','b','c',kinds=('review',),standing=True); TT=ob('main','',None,('test',))
    b=Book(JS0.genesis(J4,{'charter':C1,'main':cert(1,('all',C1,('met',)))},[TT]),JS0.recorded(M)); p1=b.propose(s1,[('a',None,1)],obliges=(SO,)); b.say(s1,p1,'approve'); b.evidence(s3,TT,'pass',p1,[])
    w=b.say(s0,p1,'waive',ob=oid(SO)); b.verdict(s2,p1); l1=b.land(s0,p1); p2=b.propose(s1,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,TT,'pass',p2,[]); v2=b.verdict(s2,p2); l2=b.land(s0,p2)
    R_=b.R(); ch_=b.ch(); bid=b.m.valid[l2][0]; st={}; bad=[]; JS0.ORACLE.compare(b.m,R_,ch_,JS0.contexts,M,st,bad,0)
    ok('A226 a verdict that signed closed, open bare in its own reach: it counts bare and its block is matched bare, and the worlds with rulings inert, each verdict signing what that world computes, agree',
       None not in (l1,v2,l2) and b.m.E[v2].body['result']=='closed' and b.m.true(v2) and b.status(l2)=='unmatched' and b.m.bstatus(R_,'main',bid,ch_)=='matched' and w in b.m.block_marks(R_,'main',bid,ch_)
       and st.get('worlds with verdicts')==1 and st.get('single removals',0)>0 and not bad)
    # ---- draft 18: a verdict's own reach in the mark
    # A268: a set-aside x of the only pass closed the judged decision in the verdict's own reach, so its judge truthfully
    # signed closed; a later pass meets the obligation. It counts bare only, so the decision differs only through x
    TT=ob('main','',None,kinds=('test',)); OC=ob('main','',None,kinds=('test',),reads=('charter',)); RV=ob('charter','',None,kinds=('review',))
    def a268(line=False,rv=False):
        b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':cert(1,('met',))},[TT]+([RV] if line or rv else [])+([OC] if line else [])),JS0.recorded(M)); w=z=None
        if line:                                                              # a waiver lands a note; a fail that read it, waived
            q=b.propose(s0,[('y',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
        p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,TT,'pass',p,[(None,'a','b','full')])
        if line: b.evidence(s3,OC,'fail',p,[],heads=(('charter',cb),)); z=b.say(s0,p,'waive',ob=oid(OC))
        x=b.say(s2,k1,'set-aside'); v=b.verdict(s3,p); b.evidence(s2,TT,'pass',p,[(None,'a','b','full')])
        return b,p,x,v,w,z
    b,p,x,v,w,z=a268(); J=b.m.judge(p,b.R(),None,None,None); st={}; bad=[]; JS0.ORACLE.compare(b.m,b.R(),b.ch(),JS0.contexts,M,st,bad,0)
    ok('A268 a set-aside that closed the judged decision in a verdict\'s own reach, the verdict truthfully closed, a later pass meeting the obligation: closed, open bare, marked by the set-aside, and the inert worlds agree',
       None not in (x,v) and b.m.E[v].body['result']=='closed' and b.m.true(v) and not J['open'] and J['bare'] is True and J['mark']=={x} and not bad)
    l=b.land(s0,p); R_=b.R(); bid=b.m.valid[l][0]
    ok('A268 landed so, its block is unmatched, matched bare, and its marks name the set-aside',
       l is not None and b.status(l)=='unmatched' and b.m.bstatus(R_,'main',bid,b.ch())=='matched' and b.m.block_marks(R_,'main',bid,b.ch())=={x})
    b,p,x,v,w,z=a268(True); J=b.m.judge(p,b.R(),None,None,None); H=b.m.jd(p,b.R(),b.ch(),None,False,(None,False),'half'); st={}; bad=[]; JS0.ORACLE.compare(b.m,b.R(),b.ch(),JS0.contexts,M,st,bad,0)
    ok('A268 the same, after a waiver landed a note and with a fail that read it, waived: the verdict\'s judged decision in its own reach is unknown bare, so is its currency and the decision; with the line as it is both are closed, so only the verdict\'s own judged decision names the set-aside, beside both waivers',
       None not in (x,v,w,z) and b.m.true(v) and b.m.E[v].body['result']=='closed' and b.m.ownbare[v] is UNK and not b.m.ownhalf[v] and not J['open'] and J['bare'] is UNK and not H['open'] and not H['bare'] and J['mark']=={w,x,z} and not bad)
    b,p,x,v,w,z=a268(True); q2=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q2,'approve'); b.evidence(s3,RV,'pass',q2,[]); c2=b.land(s0,q2,X='charter')
    J=b.m.judge(p,b.R(),None,None,None); H=b.m.jd(p,b.R(),b.ch(),None,False,(None,False),'half')
    ok('A268 the same, then a change reviewed by everything after the waiver: the bare line is unknown, so every verdict\'s currency is, and the set-aside its own judged decision names is named, though the judgment with the line as it is names nothing',
       None not in (x,v,c2) and b.m.twin(b.ch()) is UNKLINE and not J['open'] and J['bare'] is UNK and not H['mark'] and {w,x,z}<=J['mark'])
    # ---- draft 19: a verdict false only by its result
    # A275: A268 with the judge signing open, which a set-aside in its own reach made false: bare, with the set-aside left
    # out, that decision is open, and nobody can say what the judge would have signed there, so its currency is unknown
    def a275(lie='flip',later=True,line=False):
        b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':cert(1,('met',))},[TT]+([RV] if line else [])),JS0.recorded(M)); w=None
        if line: q=b.propose(s0,[('y',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter')
        p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,TT,'pass',p,[]); x=b.say(s2,k1,'set-aside'); v=b.verdict(s3,p,lie=lie)
        if later: b.evidence(s2,TT,'pass',p,[])
        if line: q2=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q2,'approve'); b.evidence(s3,RV,'pass',q2,[]); b.land(s0,q2,X='charter')
        return b,p,x,v,w
    def worlds_open(b,p,muted=()):
        Ws=JS0.ORACLE.worlds(b.m,M,inert=not muted,muted=muted); R_=b.R(); return [x.judge(p,R_,x.line(R_))['open'] for x in Ws]
    b,p,x,v,w=a275(later=False); J=b.m.judge(p,b.R(),None,None,None); st={}; bad=[]; JS0.ORACLE.compare(b.m,b.R(),b.ch(),JS0.contexts,M,st,bad,0)
    ok('A275 a verdict that signed open onto a decision a set-aside in its own reach closed: false with rulings only by its result, and open bare in its own reach, so its currency is unknown bare: closed, unknown bare, marked by the set-aside; the inert worlds, it signing as made and turned over, disagree',
       None not in (x,v) and b.m.E[v].body['result']=='open' and b.m.true(v) is False and b.m.tbr[v] and b.m.ownbare[v] is True and not J['open'] and J['bare'] is UNK and x in J['mark']
       and set(worlds_open(b,p))=={True,False} and not bad)
    b,p,x,v,w=a275(); J=b.m.judge(p,b.R(),None,None,None); l=b.land(s0,p); R_=b.R(); bid=b.m.valid[l][0]; st={}; bad=[]; JS0.ORACLE.compare(b.m,R_,b.ch(),JS0.contexts,M,st,bad,0)
    ok('A275 the same with a later pass meeting the obligation both ways: closed, unknown bare, marked by the set-aside through the verdict\'s own judged decision alone; landed, its block is unmatched, of unknown bare status, its marks the set-aside',
       None not in (x,v,l) and J['states'][oid(TT)][:2]==('met','met') and not J['open'] and J['bare'] is UNK and J['mark']=={x}
       and b.status(l)=='unmatched' and b.m.bstatus(R_,'main',bid,b.ch()) is UNK and b.m.block_marks(R_,'main',bid,b.ch())=={x} and not bad)
    b,p,x,v,w=a275(line=True); J=b.m.judge(p,b.R(),None,None,None)
    ok('A275 the same, then a change reviewed by everything after a waiver: the bare line is unknown, and the set-aside is named through the verdict false only by its result, beside the waiver',
       None not in (x,v,w) and b.m.twin(b.ch()) is UNKLINE and b.m.true(v) is False and not J['open'] and J['bare'] is UNK and {w,x}<=J['mark'])
    b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':cert(1,('met',))},[TT]),JS0.recorded(M)); p=b.propose(s1,[('a',None,1)]); b.evidence(s1,TT,'pass',p,[]); v=b.verdict(s3,p,lie='flip')
    J=b.m.judge(p,b.R(),None,None,None); st={}; bad=[]; JS0.ORACLE.compare(b.m,b.R(),b.ch(),JS0.contexts,M,st,bad,0)
    ok('A275 a verdict that signed closed onto a decision open both ways in its own reach: false both ways, so known not to count bare, never counted by its judged decision bare: closed both ways, unmarked',
       v is not None and b.m.E[v].body['result']=='closed' and b.m.true(v) is False and b.m.tbr[v] and b.m.ownbare[v] is True and b.m.ownruled[v] is True and not J['open'] and J['bare'] is False and not J['mark'] and not bad)
    # A278: a verdict counted with rulings and not bare. Under certified(1, any[by(s0, approve), met]), a pass and a fail,
    # the fail set aside, a judge signs open, truthfully; bare its own reach is disputed and closed. A later fail and s0's
    # approval make the inner term hold both ways: open, closed bare, and only that verdict's own reach names the set-aside
    b=Book(JS0.genesis(J4,{'charter':C1,'main':cert(1,('any',('by','s0','approve'),('met',)))},[TT]),JS0.recorded(M)); p=b.propose(s1,[('a',None,1)]); b.evidence(s1,TT,'pass',p,[]); f=b.evidence(s2,TT,'fail',p,[]); x=b.say(s3,f,'set-aside')
    v=b.verdict(s3,p); b.evidence(s2,TT,'fail',p,[]); b.say(s0,p,'approve'); J=b.m.judge(p,b.R(),None,None,None); st={}; bad=[]; JS0.ORACLE.compare(b.m,b.R(),b.ch(),JS0.contexts,M,st,bad,0)
    ok('A278 a verdict true and current with rulings whose own reach a set-aside opened, closed bare there: open, closed bare, the state disputed both ways, so the set-aside is named only through the verdict, counted with rulings and not bare',
       None not in (x,v) and b.m.true(v) and b.m.ownbare[v] is False and J['states'][oid(TT)][:2]==('disputed','disputed') and J['open'] and J['bare'] is False and J['mark']=={x} and not bad)
    # ---- draft 20: a verdict false with rulings only by what a ruling changed; every verdict's own reach in the mark
    def clean(b):
        st={}; bad=[]; JS0.ORACLE.compare(b.m,b.R(),b.ch(),JS0.contexts,M,st,bad,0); return not bad
    # A279: a waiver lands a change of rule/main or of the kernel version; a judge signs the rule or version the bare
    # charter has. With rulings it is false by them, bare they are its own reach's: what it would have signed nobody can say
    def a279(change,sign,aside=False):
        b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':cert(1,('met',))},[RV,TT]),JS0.recorded(M)); r0=model.rdig(b.ch(),'main'); k0=b.m.kv(b.ch())
        q=b.propose(s0,change(b.ch().state),X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter')
        p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,TT,'pass',p,[]); x=b.say(s2,k1,'set-aside') if aside else None
        v=b.verdict(s3,p,**sign(r0,k0))
        if aside: b.evidence(s2,TT,'pass',p,[])
        return b,p,w,v,x
    rule_to=lambda r: (lambda st: [('rule/main',st['rule/main'],('rule',r))])
    kernel2=lambda st: [('kernel',None,('kernel',2))]
    b,p,w,v,x=a279(rule_to(('met',)),lambda r0,k0: dict(rule=r0)); J=b.m.judge(p,b.R(),None,None,None)
    ok('A279 a judge signs the rule the bare charter has, after a waiver landed another: false with rulings by its rule only, and bare its rule is its own reach\'s, so its currency is unknown: open, unknown bare, marked by the waiver, and the inert worlds, it as made and turned over, disagree',
       None not in (w,v) and b.m.true(v) is False and not b.m.tbr[v] and b.m.bare_call(b.m.bare_tbr,v) is True and J['open'] and J['bare'] is UNK and J['mark']=={w} and set(worlds_open(b,p))=={True,False} and clean(b))
    l=b.land(s0,p); R_=b.R(); bid=b.m.valid[l][0]
    ok('A279 landed so, its block is matched, of unknown bare status, its marks the waiver',
       l is not None and b.status(l)=='matched' and b.m.bstatus(R_,'main',bid,b.ch()) is UNK and b.m.block_marks(R_,'main',bid,b.ch())=={w} and clean(b))
    b,p,w,v,x=a279(rule_to(cert(2,('met',))),lambda r0,k0: dict(rule=r0)); J=b.m.judge(p,b.R(),None,None,None)
    ok('A279 the same where the waiver landed certified(2, met): closed, unknown bare, marked by the waiver',
       None not in (w,v) and not J['open'] and J['bare'] is UNK and J['mark']=={w} and clean(b))
    b,p,w,v,x=a279(kernel2,lambda r0,k0: dict(kernel=k0)); J=b.m.judge(p,b.R(),None,None,None)
    ok('A279 a judge signs the kernel version the bare charter has, after a waiver landed version 2: unknown currency, closed, unknown bare, marked by the waiver',
       None not in (w,v) and b.m.true(v) is False and not b.m.tbr[v] and not J['open'] and J['bare'] is UNK and J['mark']=={w} and clean(b))
    b,p,w,v,x=a279(kernel2,lambda r0,k0: dict(kernel=3)); J=b.m.judge(p,b.R(),None,None,None)
    ok('A279 a judge signs version 3, which neither charter has: false both ways, a known test, so closed both ways, unmarked',
       None not in (w,v) and b.m.bare_call(b.m.bare_tbr,v) is False and not J['open'] and J['bare'] is False and not J['mark'] and clean(b))
    b,p,w,v,x=a279(rule_to(('met',)),lambda r0,k0: dict(rule=r0),True); J=b.m.judge(p,b.R(),None,None,None)
    ok('A279 the first with a set-aside of the pass before the verdict and a later pass: its currency unknown, it brings its own judged decision\'s marks, so the set-aside is named beside the waiver',
       None not in (w,v,x) and J['open'] and J['bare'] is UNK and J['mark']=={w,x} and clean(b))
    # A280: the same on the charter. Under any[certified(1, met), all[count(approve, 2), met]], a note lands through a
    # waiver; a judge signs an honest change open, naming genesis, the bare line's last change
    b=Book(JS0.genesis(J4,{'charter':('any',cert(1,('met',)),('all',('count','approve',ALL,2,()),('met',))),'main':('met',)},[RV]),JS0.recorded(M))
    q=b.propose(s0,[('y',None,('note','bad'))],X='charter'); b.say(s1,q,'approve'); b.say(s3,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); c=b.land(s0,q,X='charter')
    q2=b.propose(s1,[('n2',None,('note',2))],X='charter'); b.evidence(s3,RV,'pass',q2,[(None,'n2','n2\0','full')]); v=b.verdict(s3,q2,at=G); J=b.m.judge(q2,b.R(),None,None,None)
    ok('A280 a charter verdict naming genesis, the bare line\'s last change, after a waiver landed a note: false with rulings by its block only, so unknown currency: closed, unknown bare, marked by the waiver',
       None not in (c,w,v) and b.m.true(v) is False and not b.m.tbr[v] and b.m.bare_call(b.m.bare_tbr,v) is True and not J['open'] and J['bare'] is UNK and J['mark']=={w} and clean(b))
    b=Book(JS0.genesis(J4,{'charter':('any',cert(1,('met',)),('all',('count','approve',ALL,2,()),('met',))),'main':('met',)},[RV]),JS0.recorded(M))
    q=b.propose(s0,[('y',None,('note','good'))],X='charter'); b.say(s1,q,'approve'); b.say(s3,q,'approve'); b.evidence(s2,RV,'pass',q,[(None,'y','y\0','full')]); c=b.land(s0,q,X='charter')
    q2=b.propose(s1,[('n2',None,('note',2))],X='charter'); b.evidence(s3,RV,'pass',q2,[(None,'n2','n2\0','full')]); v=b.verdict(s3,q2,at=G); J=b.m.judge(q2,b.R(),None,None,None)
    ok('A280 the same naming genesis after an honest change, in force both ways: false both ways by its block, so known not to count: closed both ways, unmarked',
       None not in (c,v) and b.m.twin(b.ch()) is b.ch() and b.m.true(v) is False and b.m.bare_call(b.m.bare_tbr,v) is False and not J['open'] and J['bare'] is False and not J['mark'] and clean(b))
    # A281: two set-asides cancel in a verdict's own reach. R0 = any[by(s0, approve), met] at genesis; a waiver lands
    # R1 = certified(1, R0). A pass and a fail on p, each set aside: the judged decision there closed both ways, the
    # state unmet and disputed bare. A later pass, fail and s0's approval: closed, open bare through the line
    R0=('any',('by','s0','approve'),('met',))
    def a281(lie):
        b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':R0},[RV,TT]),JS0.recorded(M))
        q=b.propose(s0,[('rule/main',b.ch().state['rule/main'],('rule',cert(1,R0)))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter')
        p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,TT,'pass',p,[]); f1=b.evidence(s2,TT,'fail',p,[]); x=b.say(s0,k1,'set-aside'); y=b.say(s0,f1,'set-aside')
        v=b.verdict(s3,p,lie=lie); b.evidence(s0,TT,'pass',p,[]); b.evidence(s3,TT,'fail',p,[]); b.say(s0,p,'approve'); return b,p,w,v,x,y
    for lie,how in ((None,'truthfully signs closed'),('flip','signs open, false with rulings only by its result')):
        b,p,w,v,x,y=a281(lie); J=b.m.judge(p,b.R(),None,None,None); Jo=b.m.ruled_call(b.m.judge,*b.m.ownctx[v],None,True)
        ok('A281 two set-asides that cancel in a verdict\'s own reach, its judge %s, beside a decision that differs through the line: its judged decision there is closed both ways, but the state differs, so both set-asides are named through it beside the waiver'%how,
           None not in (w,v,x,y) and not Jo['open'] and Jo['bare'] is False and not Jo['mark'] and J['states'][oid(TT)][:2]==('disputed','disputed') and not J['open'] and J['bare'] is True and J['mark']=={w,x,y} and clean(b))
    # A281: a verdict's own reach the same with rulings and bare, but not with the line as it is. Genesis rule/main
    # count(approve, 1); a waiver lands a seat s9 and certified(1, met). s9's pass, set aside; a judge signs open. Bare
    # s9 has no seat, so the state is unmet both ways; with the line as it is, rulings left out, met. Then s0 approves
    b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':C1},[RV,TT]),JS0.recorded(M))
    q=b.propose(s0,[('seat/s9',None,('seat','ks9',EVERY)),('rule/main',b.ch().state['rule/main'],('rule',cert(1,('met',))))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); c=b.land(s0,q,X='charter')
    p=b.propose(s1,[('a',None,1)]); k=b.evidence(('seat',c,'s9'),TT,'pass',p,[]); x=b.say(s2,k,'set-aside'); v=b.verdict(s3,p,lie='flip'); b.say(s0,p,'approve'); J=b.m.judge(p,b.R(),None,None,None)
    ok('A281 a verdict whose judged decision in its own reach is closed with rulings and bare, open with the line as it is: the set-aside shows only where marks are found there, and is named through the verdict beside the waiver',
       None not in (c,w,k,x,v) and b.m.true(v) is False and b.m.ownruled[v] is False and b.m.ownbare[v] is False and b.m.ownhalf[v] is True and not J['open'] and J['bare'] is True and J['mark']=={w,x} and clean(b))
    k2=b.evidence(('seat',c,'s9'),TT,'pass',p,[]); x2=b.say(s2,k2,'set-aside'); J=b.m.judge(p,b.R(),None,None,None)
    ok('A281 the same with a second pass by s9, set aside after the verdict: where marks are found the verdict still counts for nothing; that set-aside changes no result, and the decision names it as an own ruling of its state (P145)',
       None not in (k2,x2) and not J['open'] and J['bare'] is True and J['mark']=={w,x,x2} and clean(b))
    # A288: a ruling full in a verdict's own reach and closing in R, its share revoked, is named only through the verdict.
    # Under any[certified(1, met), all[by(s1, approve), met]], after a waiver landed a note, A285's obligation O binds bare
    # only; a later proposal's waiver of O by a share; a judge signs open; the share is revoked
    O=ob('main','b','c',kinds=('review',),standing=True); RM=('any',cert(1,('met',)),('all',('by','s1','approve'),('met',)))
    b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':RM},[RV,TT]),JS0.recorded(M))
    q=b.propose(s0,[('y',None,('note',1))],X='charter'); b.say(s1,q,'approve'); wn=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter'); kk=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p1=b.propose(s1,[('a',None,1)],obliges=(O,)); b.say(s1,p1,'approve'); P=b.evidence(s3,TT,'pass',p1,[]); b.evidence(s2,O,'pass',p1,[]); x=b.say(s0,P,'set-aside'); l=b.land(s0,p1)
    p2=b.propose(s2,[('b',None,1)]); b.evidence(s3,TT,'pass',p2,[]); w=b.say(kk,p2,'waive',ob=oid(O)); v=b.verdict(s3,p2)
    b.put(s0,'unshare',dict(of=kk,honor={}),seen=[]); b.say(s1,b.propose(s1,[('z',None,1)]),'note'); J=b.m.judge(p2,b.R(),None,None,None)
    ok('A288 a waiver full in a verdict\'s own reach, closing in R once its share is revoked: open, closed bare, and the waiver, put back on the bare line in the verdict\'s own judged decision, is named through it beside the set-aside and the waiver on the charter',
       None not in (wn,l,w,v) and b.m.level(w,b.R(),b.ch())==1 and b.m.true(v) and J['open'] and J['bare'] is False and J['states'][oid(O)][:3]==(None,'unmet',{x,wn}) and J['mark']=={wn,x,w} and clean(b))
    b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':('none','veto',ALL,())},[TT]),JS0.recorded(M)); kk=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p=b.propose(s1,[('a',None,1)]); b.evidence(s1,TT,'pass',p,[]); f=b.evidence(s2,TT,'fail',p,[]); y=b.say(kk,f,'set-aside'); v=b.verdict(s3,p)
    V=b.say(s3,p,'veto'); z=b.say(s0,V,'set-aside'); b.put(s0,'unshare',dict(of=kk,honor={}),seen=[]); b.say(s1,b.propose(s1,[('z',None,1)]),'note'); J=b.m.judge(p,b.R(),None,None,None)
    ok('A288 under a rule with no certified term, a set-aside full in a verdict\'s own reach and closing in R: open, closed bare by a veto\'s set-aside, which alone is named; no verdict counts, so none brings its marks',
       None not in (y,v,z) and b.m.level(y,b.R(),b.ch())==1 and J['states'][oid(TT)][:2]==('disputed','disputed') and J['open'] and J['bare'] is False and J['mark']=={z} and clean(b))
    # A286: the known tests on a line that doesn't differ bare, and on an unknown line. Under certified(1, met), A275's
    # set-aside of the only pass; a judge signs open, onto a block, under a rule or a version that isn't its own reach's
    # either way: known not to count
    def a286(line=False,**kw):
        b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':cert(1,('met',))},[TT]+([RV] if line else [])),JS0.recorded(M)); w=None
        if line: q=b.propose(s0,[('y',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter')
        p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,TT,'pass',p,[]); x=b.say(s2,k1,'set-aside')
        if kw.get('rule')=='other': kw['rule']=model.rdig(b.ch(),'charter')
        v=b.verdict(s3,p,lie='flip',**kw)
        if line: b.evidence(s2,TT,'pass',p,[]); q2=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q2,'approve'); b.evidence(s3,RV,'pass',q2,[]); b.land(s0,q2,X='charter')
        return b,p,v,x,w
    for kw,what in ((dict(rule='other'),'a rule'),(dict(kernel=2),'a version'),(dict(at='nowhere'),'a block')):
        b,p,v,x,w=a286(**kw); J=b.m.judge(p,b.R(),None,None,None)
        ok('A286 a verdict false both ways by %s neither charter has, its own reach closed by a set-aside: known not to count, so closed both ways, unmarked'%what,
           None not in (v,x) and b.m.true(v) is False and not b.m.tbr[v] and b.m.bare_call(b.m.bare_tbr,v) is False and not J['open'] and J['bare'] is False and not J['mark'] and clean(b))
    b,p,v,x,w=a286(True,rule='other'); J=b.m.judge(p,b.R(),None,None,None)
    ok('A286 the first on A275\'s unknown line, with a later pass: the verdict is false both ways, so it brings no marks; the set-aside is named as an own ruling of the state (P145)',
       None not in (v,x,w) and b.m.twin(b.ch()) is UNKLINE and not J['open'] and J['bare'] is UNK and {w,x}<=J['mark'] and clean(b))
    def share(b,u=s0): return b.put(u,'share',dict(acts=EVERY,may=False,max=None,at=None))
    def revoke(b,kk,u=s0): b.put(u,'unshare',dict(of=kk,honor={}),seen=[]); b.say(s1,b.propose(s1,[('zz',None,1)]),'note')
    b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':cert(1,('met',))},[TT,RV]),JS0.recorded(M)); kk=share(b)
    q=b.propose(s0,[('y',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter')
    p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,TT,'pass',p,[]); f=b.evidence(s2,TT,'fail',p,[]); x=b.say(kk,f,'set-aside'); v=b.verdict(s3,p,lie='flip',rule=model.rdig(b.ch(),'charter'))
    b.evidence(s2,TT,'pass',p,[]); q2=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q2,'approve'); b.evidence(s3,RV,'pass',q2,[]); b.land(s0,q2,X='charter'); revoke(b,kk); J=b.m.judge(p,b.R(),None,None,None)
    ok('A286 the same with the verdict\'s own reach opened by a set-aside of a fail made by a share, revoked later, so in R it applies to nothing: the verdict false both ways brings no marks, and that set-aside is named nowhere',
       None not in (v,x,w) and b.m.level(x,b.R(),b.ch())==1 and b.m.twin(b.ch()) is UNKLINE and not J['open'] and J['bare'] is UNK and w in J['mark'] and x not in J['mark'] and clean(b))
    # ---- draft 21
    def cland(b,u,q):                                                     # lands q, pinning every commons it has, a new one at genesis
        m=b.m; R=b.R(); ch=m.line(R); change=m.E[q].body['change']; new=model.apply(ch.state,change)
        pins={Y:m.chain(R,Y,ch)[0][-1] for Y in ch.pins if 'commons/'+Y in new}
        for n_ in new:
            if n_.startswith('commons/') and n_[8:] not in pins: pins[n_[8:]]=G
        return b.put(u,'block',dict(commons='charter',prev=ch.at,change=change,root=model.root_of(new),proposal=q,pins=pins))
    def viaw(b,change,u=s0):
        q=b.propose(u,change,X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); return cland(b,u,q),w
    RC=('all',C1,('met',))
    # A291: the bare certificate is null where any verdict of the term has unknown currency, whatever its voice. Under
    # certified(1, met) a pass, set aside; s2 signs closed truthfully, and counts bare; then s2 signs open, false with
    # rulings only by its result, its own reach open bare: unknown currency
    b=Book(JS0.genesis(J4,{'charter':RC,'main':cert(1,('met',))},[RV,TT]),JS0.recorded(M))
    p=b.propose(s1,[('a',None,1)]); k=b.evidence(s0,TT,'pass',p,[]); x=b.say(s2,k,'set-aside'); v1=b.verdict(s2,p); v2=b.verdict(s2,p,lie='flip')
    m=b.m; R=b.R(); c=b.ch(); t=cert(1,('met',)); J=m.judge(p,R,None,None,None); X_=m.bare_call(m.judges,t,p,R,m.twin(c),None,None)
    ok('A291 a voice with a verdict that counts bare and another of unknown currency: the decision closed, open bare, marked by the set-aside, and the bare certificate unknown, not the one verdict',
       None not in (k,x,v1,v2) and m.true(v1) and m.true(v2) is False and X_[2]=={v1} and X_[4]=={v2} and m.bare_certified(t,p,R,c,None,None) is UNK and not J['open'] and J['bare'] is True and J['mark']=={x} and clean(b))
    # A292: a landing on a commons the bare charter lacks has no version bare (judging A292). Genesis has rule/side, and in
    # the second an obligation on side, but no commons/side; a waiver lands commons/side; p on side, landed at height 1
    TS=ob('side','',None,kinds=('test',))
    for case in ('plain','ob'):
        b=Book(JS0.genesis(J4,{'charter':RC,'main':('met',),'side':('met',)},[RV]+([TS] if case=='ob' else [])),JS0.recorded(M))
        cb,w=viaw(b,[('commons/side',None,('commons',))])
        p=b.propose(s1,[('a',None,1)],X='side'); k=b.evidence(s0,TS,'pass',p,[]) if case=='ob' else None; l=b.land(s0,p,X='side')
        m=b.m; R=b.R(); r=m.reach[l]&~(1<<l); Jl=m.judge(p,r,m.line(r),1,m.vo(m.seat_of(l))); bid=m.valid[l][0]
        ok('A292 a landing on a commons only a waiver added, %s: bare no version, so its judgment is open, closed bare, marked by the waiver; the block matched, unmatched bare, its marks the waiver'%('its obligation met by a pass' if k else 'no obligation'),
           None not in (cb,l) and m.bare_call(m.version,p,r,m.twin(m.line(r)),1) is None and Jl['open'] and Jl['bare'] is False and Jl['mark']=={w} and {i:v_[:3] for i,v_ in Jl['states'].items()}==({oid(TS):('met',None,{w})} if k else {})
           and b.status(l)=='matched' and m.bstatus(R,'side',bid,b.ch())=='unmatched' and m.block_marks(R,'side',bid,b.ch())=={w} and clean(b))
    # A293: a verdict false with rulings by its rule, the bare charter's, is read no further: its currency is unknown bare
    # whatever its result and its judged decision. A waiver lands R1; s3 signs R0, the rule bare has. Signing open onto
    # its own reach closed both ways, then signing closed onto it open both ways
    R0=cert(1,('met',)); R1=('any',cert(1,('met',)),('by','s3','approve'))
    for case in ('closed','open'):
        b=Book(JS0.genesis(J4,{'charter':RC,'main':R0},[RV,TT]),JS0.recorded(M)); r0=model.rdig(b.ch(),'main')
        cb,w=viaw(b,[('rule/main',b.ch().state['rule/main'],('rule',R1))]); p=b.propose(s1,[('a',None,1)])
        if case=='open': k1=b.evidence(s1,TT,'pass',p,[]); v=b.verdict(s3,p,rule=r0,result='closed')
        else: v=b.verdict(s3,p,rule=r0,result='open'); k1=b.evidence(s1,TT,'pass',p,[])
        m=b.m; R=b.R(); J=m.judge(p,R,None,None,None); X_=m.bare_call(m.judges,cert(1,('met',)),p,R,m.twin(b.ch()),None,None)
        same=(m.ownruled[v],m.ownbare[v])==((False,False) if case=='closed' else (True,True))
        ok('A293 a verdict false with rulings by its rule, the bare one, signing %s onto its own reach %s both ways: read no further, its currency unknown bare, so closed, unknown bare, marked by the waiver'%('open' if case=='closed' else 'closed',case),
           None not in (cb,v,k1) and m.true(v) is False and not m.tbr[v] and m.bare_call(m.bare_tbr,v) is True and same and v in X_[4] and not J['open'] and J['bare'] is UNK and J['mark']=={w} and clean(b))
    # A294 to A299: worlds for the port's surviving mutants (P144, P150). Each ruling a mutant would name is a set-aside or
    # waiver made by a share, full in a verdict's own reach and revoked later, so it applies to nothing in R and P145
    # doesn't name it there
    O=ob('side','',None,kinds=('test',))
    b=Book(JS0.genesis(J4,{'charter':RC,'main':('met',)},[RV,TT]),JS0.recorded(M)); kk=share(b)
    cb,w=viaw(b,[('commons/side',None,('commons',)),('rule/side',None,('rule',cert(1,('met',))))])
    p=b.propose(s1,[('a',None,1)],X='side',obliges=(O,)); b.evidence(s1,O,'pass',p,[]); f=b.evidence(s2,O,'fail',p,[]); x=b.say(kk,f,'set-aside')
    v2=b.verdict(s3,p,rule=None); revoke(b,kk); y=b.say(s0,f,'set-aside'); b.evidence(s1,O,'pass',p,[]); v1=b.verdict(s0,p); m=b.m; J=m.judge(p,b.R(),None,None,None)
    ok('A294 a verdict at genesis of a commons only a waiver added, under the rule bare has there, none: genesis is on no bare chain where the commons isn\'t pinned, so it is false both ways and brings no marks: open, closed bare, the share\'s set-aside named nowhere',
       None not in (cb,x,v2,y,v1) and m.true(v2) is False and m.bare_call(m.bare_tbr,v2) is False and m.true(v1) and J['open'] and J['bare'] is False and J['mark']=={w,y} and clean(b))
    def unknown_line(b):
        q=b.propose(s0,[('y',None,('note',1))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter')
        q2=b.propose(s1,[('note2',None,('note',2))],X='charter'); b.say(s1,q2,'approve'); b.evidence(s3,RV,'pass',q2,[]); b.land(s0,q2,X='charter'); return w
    b=Book(JS0.genesis(J4,{'charter':RC,'main':cert(1,('met',))},[TT,RV]),JS0.recorded(M)); kk=share(b); w=unknown_line(b)
    p=b.propose(s1,[('a',None,1)]); b.evidence(s1,TT,'pass',p,[]); f=b.evidence(s2,TT,'fail',p,[]); x=b.say(kk,f,'set-aside')
    v=b.verdict(s3,p,rule=model.rdig(b.ch(),'charter'),result='open'); revoke(b,kk); b.evidence(s2,TT,'pass',p,[]); v1=b.verdict(s0,p); m=b.m; J=m.judge(p,b.R(),None,None,None)
    ok('A295 a verdict false with rulings by its rule, its own reach on an unknown bare line: whether the mismatch holds bare is unknown, so it brings its marks: closed, unknown bare, the share\'s set-aside named through it beside the waiver',
       None not in (w,x,v,v1) and m.twin(b.ch()) is UNKLINE and m.true(v) is False and m.bare_call(m.bare_tbr,v) is UNK and not J['open'] and J['bare'] is UNK and J['mark']=={w,x} and clean(b))
    NO=tuple(a_ for a_ in EVERY if a_!='order')
    for res in ('open','closed'):
        b=Book(JS0.genesis(J4,{'charter':RC,'main':cert(1,('met',))},[RV]),JS0.recorded(M)); cb,w=viaw(b,[('seat/s1',b.ch().state['seat/s1'],('seat','ks1',NO))])
        B1=b.put(s1,'block',dict(commons='main',height=1,prev=G,change=(('t',None,1),),root=model.root_of({'t':1}),outside=None,proposal=None)); m=b.m; bid=model.B.block_id(m.E[B1].body)
        p=b.propose(s2,[('a',None,1)],base=model.root_of({'t':1})); v=b.verdict(s3,p,at=bid,result=res); J=m.judge(p,b.R(),None,None,None)
        ok('A296 a verdict signing %s onto a block a seat without order with rulings reported, on the bare chain only: false with rulings by its block, unknown currency bare, so closed, unknown bare, marked by the waiver'%res,
           None not in (cb,B1,v) and bid not in m.chain(b.R(),'main',b.ch())[0] and m.true(v) is False and m.bare_call(m.bare_tbr,v) is True and not J['open'] and J['bare'] is UNK and J['mark']=={w} and clean(b))
    b=Book(JS0.genesis(J4,{'charter':RC,'main':cert(1,('met',))},[TT,RV]),JS0.recorded(M)); kk=share(b); w=unknown_line(b)
    p=b.propose(s1,[('a',None,1)]); b.evidence(s1,TT,'pass',p,[]); f=b.evidence(s2,TT,'fail',p,[]); x=b.say(kk,f,'set-aside'); v=b.verdict(s3,p)
    q3=b.propose(s1,[('rule/main',b.ch().state['rule/main'],('rule',('met',)))],X='charter'); b.say(s1,q3,'approve'); b.evidence(s3,RV,'pass',q3,[(None,'rule/main','rule/main\0','full')]); c3=b.land(s0,q3,X='charter')
    b.evidence(s2,TT,'pass',p,[]); revoke(b,kk); m=b.m; J=m.judge(p,b.R(),None,None,None)
    ok('A297 a true verdict, then an honest change to a rule with no certified term, on an unknown bare line: the line is unknown, so the gate stands open and it brings its marks: closed, unknown bare, the share\'s set-aside named through it',
       None not in (w,x,v,c3) and m.twin(b.ch()) is UNKLINE and m.true(v) and not J['open'] and J['bare'] is UNK and J['mark']=={w,x} and clean(b))
    # A297's world with p made after the change to met (P251): under A297 as it was, certified(1, met) stays on p's span,
    # so that rule opens the gate. Here no rule on p's span with rulings has a certified term, and the unknown bare line
    # alone opens it
    b=Book(JS0.genesis(J4,{'charter':RC,'main':cert(1,('met',))},[TT,RV]),JS0.recorded(M)); kk=share(b); w=unknown_line(b)
    q3=b.propose(s1,[('rule/main',b.ch().state['rule/main'],('rule',('met',)))],X='charter'); b.say(s1,q3,'approve'); b.evidence(s3,RV,'pass',q3,[(None,'rule/main','rule/main\0','full')]); c3=b.land(s0,q3,X='charter')
    p=b.propose(s1,[('a',None,1)]); b.evidence(s1,TT,'pass',p,[]); f=b.evidence(s2,TT,'fail',p,[]); x=b.say(kk,f,'set-aside'); v=b.verdict(s3,p)
    b.evidence(s2,TT,'pass',p,[]); revoke(b,kk); m=b.m; J=m.judge(p,b.R(),None,None,None)
    ok('A297 the same, p made after the change, so no rule on its span has a certified term with rulings: the unknown bare line alone keeps the gate open, closed, unknown bare, the share\'s set-aside named through the verdict',
       None not in (w,x,v,c3) and m.twin(b.ch()) is UNKLINE and m.true(v) and not J['open'] and J['bare'] is UNK and J['mark']=={w,x} and clean(b))
    SO=ob('main','b','c',kinds=('review',),standing=True); O4=ob('main','',None,kinds=('test',),q='q4'); O3=ob('main','',None,kinds=('test',),q='own'); INNER=('all',C1,('met',))
    b=Book(JS0.genesis(J4,{'charter':RC,'main':('all',C1,('met',),('by','s3','approve'))},[RV]),JS0.recorded(M)); r0=model.rdig(b.ch(),'main'); kk=share(b)
    cb,w=viaw(b,[('rule/main',b.ch().state['rule/main'],('rule',cert(1,INNER)))])
    q=b.propose(s2,[('a',None,1)],obliges=(SO,O4)); b.say(s1,q,'approve'); k0=b.evidence(s3,SO,'pass',q,[]); z3=b.say(s2,k0,'set-aside'); b.evidence(s3,O4,'pass',q,[])
    z2=b.say(kk,q,'waive',ob=oid(O4)); v1=b.verdict(s1,q,lie='flip'); v=b.verdict(s3,q,rule=r0); revoke(b,kk); b.evidence(s3,SO,'pass',q,[]); l=b.land(s0,q)
    p=b.propose(s1,[('b',None,1)],obliges=(O3,)); b.say(s1,p,'approve'); w3=b.say(s2,p,'waive',ob=oid(O3)); v3=b.verdict(s0,p); m=b.m; J=m.judge(p,b.R(),None,None,None)
    r=m.reach[l]&~(1<<l); Jq=m.judge(q,r,m.line(r),1,m.vo(m.seat_of(l))); Hq=m.jd(q,r,m.line(r),1,False,(m.vo(m.seat_of(l)),False),'half')
    ok('A298 a block below whose report is closed every way, with the line as it is too, beside a verdict false with rulings by its rule and one false only by its result: neither counts where marks are found, but the report\'s closure holds the verdicts its rule reads, so the share\'s waiver in the second\'s own reach is named through it: open, closed bare (P152)',
       None not in (cb,z3,z2,v1,v,l,w3,v3) and m.true(v) is False and m.true(v1) is False and m.tbr[v1] and (Jq['open'],Jq['bare'],Hq['open'],Hq['bare'])==(False,False,False,False) and not Jq['mark'] and z2 in m.closure(Jq) and J['open'] and J['bare'] is False and J['mark']=={w,z3,w3,z2} and clean(b))
    for n17 in (True,False):
        R0=INNER if n17 else ('any',cert(1,INNER),INNER); R1=cert(1,INNER) if n17 else INNER
        b=Book(JS0.genesis(J4,{'charter':RC,'main':R0},[RV]),JS0.recorded(M)); r0=model.rdig(b.ch(),'main'); kk=share(b)
        cb,w=viaw(b,[('seat/s9',None,('seat','ks9',EVERY)),('rule/main',b.ch().state['rule/main'],('rule',R1))]); s9=('seat',cb,'s9')
        q=b.propose(s2,[('a',None,1)],obliges=(SO,)); b.say(s1,q,'approve'); b.evidence(s3,SO,'pass',q,[]); f9=b.evidence(s9,SO,'fail',q,[]); z1=b.say(s2,f9,'set-aside')
        z2=b.say(kk,q,'waive',ob=oid(SO)); v=b.verdict(s3,q,rule=r0) if n17 else b.verdict(s3,q,lie='flip'); revoke(b,kk); v1=b.verdict(s1,q); l=b.land(s0,q)
        p=b.propose(s1,[('b',None,1)],obliges=(O3,)); b.say(s1,p,'approve'); b.evidence(s3,SO,'pass',p,[]); w3=b.say(s2,p,'waive',ob=oid(O3)); v3=b.verdict(s0,p); m=b.m; J=m.judge(p,b.R(),None,None,None)
        r=m.reach[l]&~(1<<l); Jq=m.judge(q,r,m.line(r),1,m.vo(m.seat_of(l))); Hq=m.jd(q,r,m.line(r),1,False,(m.vo(m.seat_of(l)),False),'half')
        ok('A299 a block below whose report is open with rulings and bare, closed with the line as it is, beside a verdict %s: where marks are found it brings nothing, but the report\'s closure with rulings and bare holds it, so the share\'s waiver in its own reach is named: open, closed bare (P152)'%('false with rulings by its rule, the bare one' if n17 else 'true but for its result, under a rule whose certified term is the bare one\'s only'),
           None not in (cb,z1,z2,v,v1,l,w3,v3) and m.true(v) is False and bool(m.tbr[v])!=n17 and (Jq['open'],Jq['bare'],Hq['open'],Hq['bare'])==(True,True,True,False) and z2 in m.closure(Jq) and J['open'] and J['bare'] is False and J['mark']=={w,z1,w3,z2} and clean(b))
        p2=b.propose(s1,[('b5',None,1)]); b.say(s1,p2,'approve'); kp=b.evidence(s3,SO,'pass',p2,[]); zz=b.say(s0,kp,'set-aside'); m=b.m; J2=m.judge(p2,b.R(),None,None,None); st2=J2['states'].get(oid(SO))
        ok('A299 and a later proposal bound by that block, its pass set aside: its state of the standing obligation differs, and takes the block\'s marks with the line as it is, which hold %s'%('no verdict false with rulings by its rule' if n17 else 'no verdict gated only by the bare rule'),
           None not in (p2,kp,zz) and st2 is not None and st2[:2]==('unmet','met') and zz in st2[2] and z2 not in st2[2] and clean(b))
    # A300: A281's own reach with its rulings made by a share, revoked later: a set-aside of a fail, which changes the
    # state there, and a set-aside of one of two fails on another obligation, which changes nothing; neither applies in
    # R, so only the verdict names them, through its judged decision's states and their own rulings
    O5=ob('main','',None,kinds=('test',),q='o5'); R0=('any',('by','s0','approve'),('met',))
    b=Book(JS0.genesis(J4,{'charter':('all',C1,('met',)),'main':R0},[RV,TT,O5]),JS0.recorded(M)); kk=share(b)
    q=b.propose(s0,[('rule/main',b.ch().state['rule/main'],('rule',cert(1,R0)))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); b.land(s0,q,X='charter')
    p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,TT,'pass',p,[]); f1=b.evidence(s2,TT,'fail',p,[]); x=b.say(s0,k1,'set-aside'); y=b.say(kk,f1,'set-aside')
    f5=b.evidence(s1,O5,'fail',p,[]); b.evidence(s3,O5,'fail',p,[]); z=b.say(kk,f5,'set-aside'); v=b.verdict(s3,p); revoke(b,kk)
    b.evidence(s0,TT,'pass',p,[]); b.evidence(s3,TT,'fail',p,[]); b.say(s0,p,'approve'); m=b.m; J=m.judge(p,b.R(),None,None,None); Jo=m.ruled_call(m.judge,*m.ownctx[v],None,True)
    ok('A300 two set-asides cancelling in a verdict\'s own reach, one of them and a set-aside of one of two fails made by a share revoked since: closed, open bare, the decision naming both through the verdict, by its judged decision\'s state and own rulings, beside the waiver and the set-aside that applies in R',
       None not in (x,y,z,v) and m.true(v) and m.level(y,b.R(),b.ch())<2 and not Jo['open'] and Jo['bare'] is False and not Jo['mark'] and not J['open'] and J['bare'] is True and J['mark']=={w,x,y,z} and clean(b))
    # A301: a verdict on p whose judged decision in its own reach is the same with rulings and bare, and differs only with
    # the line as it is, there reading A299's block below, whose report differs only there and brings a share's waiver
    # through a verdict on its own proposal; in R, p's judgment with the line as it is is the same both ways, so only the
    # verdict's judged decision where marks are found names that waiver
    INNER=('all',C1,('met',))
    b=Book(JS0.genesis(J4,{'charter':RC,'main':('all',C1,('met',),('by','s3','approve'))},[RV]),JS0.recorded(M)); kk=share(b)
    cb,w=viaw(b,[('seat/s9',None,('seat','ks9',EVERY)),('rule/main',b.ch().state['rule/main'],('rule',cert(1,INNER)))]); s9=('seat',cb,'s9')
    q=b.propose(s2,[('a',None,1)],obliges=(SO,)); b.say(s1,q,'approve'); b.say(s3,q,'approve'); b.evidence(s3,SO,'pass',q,[]); f9=b.evidence(s9,SO,'fail',q,[]); z1=b.say(s2,f9,'set-aside')
    z2=b.say(kk,q,'waive',ob=oid(SO)); vq=b.verdict(s3,q,lie='flip'); revoke(b,kk); v1=b.verdict(s1,q); l=b.land(s0,q)
    p=b.propose(s1,[('b',None,1)],obliges=(O3,)); b.say(s1,p,'approve'); b.say(s3,p,'approve'); b.evidence(s3,SO,'pass',p,[]); b.evidence(s3,O3,'pass',p,[])
    g9=b.evidence(s9,O3,'fail',p,[]); y=b.say(s2,g9,'set-aside'); v3=b.verdict(s0,p); b.evidence(s9,O3,'fail',p,[]); m=b.m; R=b.R(); J=m.judge(p,R,None,None,None); H=m.jd(p,R,b.ch(),None,False,(None,False),'half')
    c_=m.ownctx[v3]; Jf=m.ruled_call(m.judge,c_[0],c_[1],c_[2],c_[3],None,True); Jh=m.ruled_call(m.jd,c_[0],c_[1],c_[2],c_[3],False,(None,True),'half')
    ok('A301 a verdict whose judged decision in its own reach differs only where marks are found, reading a block below that brings a share\'s waiver there: in R, closed, open bare, the same both ways where marks are found, and the waiver named through that judged decision alone',
       None not in (cb,z1,z2,vq,v1,l,y,v3) and m.true(v3) and (Jf['open'],Jf['bare'],Jh['open'],Jh['bare'])==(True,True,True,False) and (H['open'],H['bare'])==(False,False)
       and not J['open'] and J['bare'] is True and J['mark']=={w,z1,z2,y} and clean(b))
    # ---- draft 22: a judgment's closure (P152), the bare certificate over the bare rule (P153), own rulings only of
    # evidence that reaches the proposal (P154), and the port's survivors' worlds (P155)
    # A304: f4's two set-asides that cancel in the own reach of a verdict on q, below p: the main rule any[certified(1,
    # met), all[by(s0, approve), met]]; q obliges a standing SO; on q's T a pass set aside by x, a pass on q2 carrying by
    # slice a, a fail on r silencing it, set aside by y, made by a share; vq signs open, true; the share revoked (or not); a
    # fresh pass on q; s0 lands q, matched both ways. p is bound by SO, its pass set aside. y alone inert closes vq's own
    # reach, so vq signs closed and doesn't count, q's report closes, its block is unmatched, and p opens
    T4=ob('main','',None,kinds=('test',)); SO4=ob('main','b','c',kinds=('review',),standing=True); R4=('any',cert(1,('met',)),('all',('by','s0','approve'),('met',)))
    for rv in (True,False):
        b=Book(JS0.genesis(J4,{'charter':RC,'main':R4},[RV,T4]),JS0.recorded(M)); kk=share(b)
        q=b.propose(s2,[('a',None,1)],obliges=(SO4,)); q2=b.propose(s3,[('a',None,1),('b9',None,1)]); r_=b.propose(s1,[('a',None,1),('c9',None,1)]); b.evidence(s3,SO4,'pass',q,[])
        k1=b.evidence(s1,T4,'pass',q,[(None,'a','a\0','full')]); x=b.say(s0,k1,'set-aside')
        c=b.evidence(s3,T4,'pass',q2,[(None,'a','a\0','full')]); f=b.evidence(s0,T4,'fail',r_,[(None,'c9','c9\0','full')]); y=b.say(kk,f,'set-aside'); vq=b.verdict(s3,q)
        if rv: revoke(b,kk)
        b.evidence(s1,T4,'pass',q,[]); l=b.land(s0,q)
        p=b.propose(s1,[('b',None,1)]); b.say(s0,p,'approve'); b.evidence(s1,T4,'pass',p,[]); kp=b.evidence(s3,SO4,'pass',p,[]); z=b.say(s2,kp,'set-aside')
        m=b.m; J=m.judge(p,b.R(),None,None,None); r=m.reach[l]&~(1<<l); Jq=m.judge(q,r,m.line(r),1,m.vo(m.seat_of(l)))
        ok('A304 two set-asides that cancel in the own reach of a verdict on a proposal below, one by a share%s: q\'s report the same both ways and unmarked, its closure holding the verdict\'s own reach; p, closed, open bare, names both beside its own set-aside (P152)'%(' revoked since' if rv else ''),
           None not in (x,y,vq,l,z) and m.true(vq) and (Jq['open'],Jq['bare'])==(True,True) and not Jq['mark'] and {x,y}<=m.closure(Jq) and not J['open'] and J['bare'] is True and J['mark']=={x,y,z} and clean(b))
    # A305: the same in the own reach of a charter verdict whose block is in force bare: the charter rule all[certified(1,
    # count(approve, 1)), met]; q sets rule/main from by(s0, approve) to met, the two set-asides on its review; vq signs
    # open; the share revoked (or not); a fresh pass; s0 lands q, in force bare, its decision the same both ways. p on main
    # differs by its own waiver. y alone inert: vq signs closed, q's block is no charter block, and p is closed
    O5=ob('main','',None,kinds=('test',),q='o3')
    for rv in (True,False):
        b=Book(JS0.genesis(NR,{'charter':('all',cert(1,C1),('met',)),'main':('by','s0','approve')},[RV]),JS0.recorded(M)); kk=share(b)
        ch5=[('rule/main',b.ch().state['rule/main'],('rule',('met',)))]
        q=b.propose(s2,ch5,X='charter'); b.say(s1,q,'approve'); q2=b.propose(s3,ch5+[('n1',None,('note',1))],X='charter'); r_=b.propose(s1,ch5+[('n2',None,('note',2))],X='charter')
        k1=b.evidence(s1,RV,'pass',q,[(None,'rule/main','rule/main\0','full')]); x=b.say(s0,k1,'set-aside')
        c=b.evidence(s3,RV,'pass',q2,[(None,'rule/main','rule/main\0','full')]); f=b.evidence(s0,RV,'fail',r_,[(None,'n2','n2\0','full')]); y=b.say(kk,f,'set-aside'); vq=b.verdict(s3,q)
        if rv: revoke(b,kk)
        b.evidence(s1,RV,'pass',q,[]); cb5=b.land(s0,q,X='charter')
        p=b.propose(s1,[('b',None,1)],obliges=(O5,)); w3=b.say(s2,p,'waive',ob=oid(O5)); m=b.m; J=m.judge(p,b.R(),None,None,None)
        Jc=m.judge(q,m.reach[cb5]&~(1<<cb5),m.blocks[cb5].up,None,m.vo(m.seat_of(cb5))) if cb5 in m.blocks else None
        ok('A305 two set-asides that cancel in the own reach of a charter verdict whose block is in force bare, one by a share%s: the block\'s decision the same both ways; p, open, closed bare, names both through the line\'s closure beside its waiver (P152)'%(' revoked since' if rv else ''),
           None not in (x,y,vq,cb5,w3,Jc) and m.true(vq) and m.inforce(m.blocks[cb5]) is True and (Jc['open'],Jc['bare'])==(True,True) and not Jc['mark'] and J['open'] and J['bare'] is False and J['mark']=={x,y,w3} and clean(b))
    # A306: the bare certificate is over the bare rule's certified terms (P153). A waiver lands rule/main certified(1,
    # met) over bare met, and s1 signs open on p; or genesis has certified(1, met) and a waiver lands met, s1 signing before
    C6=cert(1,('met',))
    for case in ('landed','lifted'):
        b=Book(JS0.genesis(J4,{'charter':RC,'main':('met',) if case=='landed' else C6},[RV,TT]),JS0.recorded(M))
        if case=='landed': cw,w=viaw(b,[('rule/main',b.ch().state['rule/main'],('rule',C6))]); p=b.propose(s1,[('a',None,1)]); b.evidence(s0,TT,'pass',p,[]); v=b.verdict(s1,p)
        else: p=b.propose(s1,[('a',None,1)]); b.evidence(s0,TT,'pass',p,[]); v=b.verdict(s1,p); cw,w=viaw(b,[('rule/main',b.ch().state['rule/main'],('rule',('met',)))])
        b.say(s3,p,'note'); m=b.m; R=b.R(); c=b.ch(); t_=m.twin(c); br=t_.state['rule/main'][1]; rr=c.state['rule/main'][1]
        bare=[m.bare_certified(t,p,R,c,None,None) for t in model.cterms(br)]; ruled=[sorted(m.judges(t,p,R,c,None,None)[2]) for t in model.cterms(rr)]
        ok('A306 the bare certificate over the bare rule\'s certified terms, %s: %s'%('a waiver landed certified(1, met) over bare met, so bare there is no term, and the certificate is empty, known, though the verdict\'s currency bare is unknown' if case=='landed' else 'a waiver landed met over certified(1, met), so bare the one term counts the verdict, though with rulings no term does',
                                                                                     'with rulings the term counts the verdict' if case=='landed' else 'the decision open both ways'),
           None not in (cw,w,v) and m.true(v) and (bare==[] and ruled==[[v]] if case=='landed' else bare==[{v}] and ruled==[]) and clean(b))
    # A308 (the port's M10): a waiver lands seat s5; a charter proposal q, approved and reviewed; a share's set-aside of a
    # fail on q of a kind its review doesn't count, which changes nothing; s5 lands q, not in force bare; the share
    # revoked (or not). q at R is carried out with rulings and judged where it stands bare: it differs, and the set-aside
    # is an own ruling only of the side with rulings, its landing's judgment
    for rv in (True,False):
        b=Book(JS0.genesis(NR,{'charter':RC,'main':('met',)},[RV]),JS0.recorded(M)); kk=share(b)
        cw,w0=viaw(b,[('seat/s5',None,('seat','ks5',EVERY+('narrow/review',)))]); s5=('seat',cw,'s5')
        q=b.propose(s2,[('y',None,('note',1))],X='charter'); b.say(s1,q,'approve'); b.evidence(s3,RV,'pass',q,[(None,'y','y\0','full')])
        f=b.evidence(s0,RV,'fail',q,[(None,'y','y\0','full')],kind='test'); x=b.say(kk,f,'set-aside'); c8=cland(b,s5,q)
        if rv: revoke(b,kk)
        m=b.m; J=m.judge(q,b.R(),None,None,None); Jl=m.judge(q,m.reach[c8]&~(1<<c8),m.blocks[c8].up,None,m.vo(m.seat_of(c8))) if c8 in m.blocks else None
        ok('A308 a charter proposal carried out with rulings by a block not in force bare and judged where it stands bare, a share\'s set-aside of a fail on it that counts for nothing%s: closed, open bare, marked by the waiver and by the set-aside, an own ruling of its landing\'s judgment alone'%(', the share revoked' if rv else ''),
           None not in (cw,w0,x,c8,Jl) and m.inforce(m.blocks[c8]) is False and (Jl['open'],Jl['bare'])==(True,True) and x in Jl['ownall'] and not J['open'] and J['bare'] is True and J['mark']=={w0,x} and clean(b))
        if rv:                                                              # Q108: a verdict on it after the share's revocation
            v8=b.verdict(s3,q); m=b.m; m.true(v8); c_=m.ownctx.get(v8); Jv=m.ruled_call(m.judge,c_[0],c_[1],c_[2],c_[3],None,True) if c_ else None
            ok('A308 and a verdict on it after the share is revoked: its judged decision is landed with rulings and judged where it stands bare, and names the set-aside, an own ruling of the landing read in the landing\'s reach, though in the verdict\'s own reach it applies to nothing (Q108)',
               None not in (v8,Jv) and m.level(x,c_[1],c_[2])<2 and not Jv['open'] and Jv['bare'] is True and Jv['mark']=={w0,x} and clean(b))
    # A309 (the port's M13): q adds note y, landed through a waiver (not in force bare); an honest change removes y and sets
    # a certified charter rule (not in force bare: its change doesn't apply bare); a share's set-aside of q's approval; a
    # verdict on q, true; the share revoked; a pass on q at genesis. In the verdict's own reach q where it stands is closed
    # both ways, the set-aside among its set-asides of rulings on q; at R it is open bare
    NEW9=('all',cert(1,C1),('met',))
    b=Book(JS0.genesis(NR,{'charter':RC,'main':('met',)},[RV]),JS0.recorded(M)); kk=share(b)
    q=b.propose(s2,[('y',None,('note',1))],X='charter'); a=b.say(s1,q,'approve'); w1=b.say(s2,q,'waive',ob=oid(RV)); c1=cland(b,s0,q)
    q3=b.propose(s1,[('y',('note',1),None),('rule/charter',b.ch().state['rule/charter'],('rule',NEW9))],X='charter'); b.say(s1,q3,'approve'); b.evidence(s3,RV,'pass',q3,[(None,'rule/charter','rule/charter\0','full'),(None,'y','y\0','full')]); c2=cland(b,s0,q3)
    sv=b.say(kk,a,'set-aside'); v=b.verdict(s3,q); revoke(b,kk); b.evidence(s3,RV,'pass',q,[],base=G); m=b.m; J=m.judge(q,b.R(),None,None,None)
    ok('A309 a charter proposal landed through a waiver, its change removed by an honest block, a share\'s set-aside of its approval and a verdict on it after: closed, open bare where it stands, marked by the waiver and the set-aside of a ruling on it where it stands',
       None not in (w1,c1,c2,sv,v) and m.true(v) and m.inforce(m.blocks[c1]) is False and not J['open'] and J['bare'] is True and J['mark']=={w1,sv} and clean(b))
    # A310 (the port's M25): A299's shape under a pin. Main rule any[certified(1, met), met]; q obliges a standing SO; z2
    # waives O, defined by an obligation event on another proposal; a share's set-aside of a fail elsewhere; v signs open;
    # the share revoked. A waiver lands rule/main any[certified(2, met), met] and oblige/O; s3 reports q not seeing it; an
    # honest block pins the report, whose re-judgment differs only with the line as it is, its mark there z2. p is bound by
    # SO, its pass set aside (or its own O3 waived): p's state of SO, which differs, takes the block's marks with the line
    # as it is, those of the pin's re-judgment with the line as it is
    T10=ob('main','',None,kinds=('test',)); O10=ob('main','a','b',kinds=('test',),q='o'); O13=ob('main','',None,kinds=('test',),q='o3')
    R10=('any',cert(1,('met',)),('met',)); Rc10=('any',cert(2,('met',)),('met',))
    for own in (False,True):
        b=Book(JS0.genesis(NR,{'charter':RC,'main':R10},[RV,T10]),JS0.recorded(M)); kk=share(b)
        p9=b.propose(s1,[('zz9',None,1)]); b.put(s1,'obligation',{'target':p9,'def':O10})
        q=b.propose(s2,[('a',None,1)],obliges=(SO,)); b.evidence(s1,T10,'pass',q,[]); b.evidence(s3,SO,'pass',q,[])
        q9=b.propose(s1,[('x9',None,1)]); f=b.evidence(s1,T10,'fail',q9,[]); y=b.say(kk,f,'set-aside')
        z2=b.say(s2,q,'waive',ob=oid(O10)); v=b.verdict(s1,q); revoke(b,kk); before=b.all()
        cw,w=viaw(b,[('rule/main',b.ch().state['rule/main'],('rule',Rc10)),('oblige/'+oid(O10),None,('oblige',O10))])
        j=b.land(s3,q,seen=before)
        qn=b.propose(s1,[('n1',None,('note',1))],X='charter'); b.say(s1,qn,'approve'); b.evidence(s3,RV,'pass',qn,[(None,'n1','n1\0','full')]); cp=cland(b,s0,qn)
        p=b.propose(s1,[('b',None,1)],obliges=(O13,) if own else ()); b.evidence(s1,T10,'pass',p,[]); kp=b.evidence(s3,SO,'pass',p,[])
        z=b.say(s2,p,'waive',ob=oid(O13)) if own else b.say(s0,kp,'set-aside')
        m=b.m; R=b.R(); c=b.ch(); J=m.judge(p,R,None,None,None); bid=m.valid[j][0] if j in m.valid else None
        ok('A310 a block whose pin\'s re-judgment differs only with the line as it is, %s: %s'%('p\'s own O3 waived' if own else 'p\'s pass on the standing obligation set aside',
             'open, closed bare, marked by the waivers' if own else 'closed, open bare, its state of SO taking the block\'s marks with the line as it is, which name z2'),
           None not in (y,z2,v,cw,j,cp,bid,z) and m.status(R,'main',bid,c)=='matched' and m.bstatus(R,'main',bid,c)=='matched' and m.bstatus(R,'main',bid,c,'half')=='unmatched' and m.block_marks(R,'main',bid,c,'half')=={z2}
           and (J['open'] and J['bare'] is False and J['mark']=={z2,w,z} if own else not J['open'] and J['bare'] is True and J['mark']=={z2,w,z} and J['states'][oid(SO)][:3]==('unmet','met',{z2,w,z})) and clean(b))
    # A310's third world: A140's rival below, with a verdict on p2 and a share's set-aside of an uncounted fail on p2
    # made after p2's block is reported, and the share revoked, before the unrelated charter change that pins below; so
    # only p2's re-judgment on the chains the pin settles reads that verdict, and p3, bound by p2's standing obligation,
    # its pass set aside, names the set-aside through that re-judgment's closure
    SO3=ob('main','c','d',kinds=('review',),standing=True)
    b=Book(genesis(J4,{'charter':C1,'main':cert(1,('all',C1,('met',)))}),JS0.recorded(M)); kk=b.put(s1,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p1=b.propose(s1,[('a',None,1)]); b.say(s1,p1,'approve'); b.verdict(s2,p1); keep1=b.all()
    b1=b.land(s0,p1,seen=keep1); rv=b.land(s1,None,change=[('z',None,1)],seen=keep1)
    base=keep1+[b1]; p2=b.propose(s3,[('b',None,1)],obliges=(SO3,),seen=base); a2=b.put(s3,'ruling',dict(target=p2,say='approve'),seen=base+[p2])
    k2=b.evidence(s2,SO3,'pass',p2,[],base=b1,seen=base+[p2,a2]); base=base+[k2]
    v2=b.verdict(s2,p2,seen=base+[p2,a2]); b2=b.land(s0,p2,seen=base+[p2,a2,v2]); sn=blind(b,[b2])
    f=b.evidence(s1,SO3,'fail',p2,[],kind='test',base=b1,seen=sn+[p2]); y=b.put(kk,'ruling',dict(target=f,say='set-aside'),seen=sn+[p2,f])
    v3=b.verdict(s1,p2,seen=sn+[p2,a2,f,y]); sn=blind(b,[b2]); b.put(s1,'unshare',dict(of=kk,honor={}),seen=sn); sn=blind(b,[b2])
    q=b.propose(s3,[('note',None,('note',1))],X='charter',seen=sn); ap=b.put(s3,'ruling',dict(target=q,say='approve'),seen=sn+[q]); c=b.land(s3,q,X='charter',seen=sn+[q,ap])
    ch=b.ch(); pin=b.put(s2,'block',dict(commons='charter',prev=ch.at,change=(),root=root_of(ch.state),proposal=None,pins={'main':b.m.valid[b2][0]}))
    p3=b.propose(s1,[('c',None,1)]); b.say(s1,p3,'approve'); kp=b.evidence(s3,SO3,'pass',p3,[]); z=b.say(s0,kp,'set-aside'); b.verdict(s2,p3)
    m=b.m; R=b.R(); J=m.judge(p3,R,None,None,None)
    ok('A310 a block whose re-judgment on the chains its pin settles reads a verdict its report didn\'t, whose own reach holds a share\'s set-aside revoked since: closed, open bare, the set-aside named through that re-judgment\'s closure beside p3\'s own',
       None not in (b2,f,y,v3,c,pin,z) and b.status(b2)=='matched' and not (m.reach[b2]>>v3)&1 and m.level(y,R,b.ch())<2 and not J['open'] and J['bare'] is True and J['mark']=={y,z} and clean(b))
    # ---- draft 23: what round 13 established, pinned
    # A311 (round 13's pair, P156): two rulings that matter only together, through a rule neither the line with rulings
    # nor the bare line holds. Main rule all[by(s0, approve), met] (R0), T on main. A waiver a1 lands R1 = all[certified(1,
    # met), met]; on p a share's waiver b of T; a judge signs p open, true; the share revoked; a fresh pass meets T; a
    # waiver a2 lands met. At R p is open, closed bare under R0; neither met nor R0 has a certified term, so no verdict is
    # read either way and b is named nowhere; a1 and a2 are, the line's marks. Left out alone, b changes nothing (met reads
    # no verdict) and a2 changes nothing (under R1 the judge signs open, b waiving T in its own reach); both together leave
    # R1, the judge's own reach closed: p closes. The promise is single-ruling, and this pins it (judging §9)
    T13=ob('main','',None,kinds=('test',)); R0=('all',('by','s0','approve'),('met',)); R1=('all',cert(1,('met',)),('met',))
    b=Book(JS0.genesis(J4,{'charter':RC,'main':R0},[RV,T13]),JS0.recorded(M)); kk=share(b)
    c1,a1=via(b,[('rule/main',('rule',R0),('rule',R1))])
    p=b.propose(s1,[('b',None,1)]); bw=b.say(kk,p,'waive',ob=oid(T13)); v=b.verdict(s3,p); revoke(b,kk)
    k2=b.evidence(s1,T13,'pass',p,[]); c2,a2=via(b,[('rule/main',('rule',R1),('rule',('met',)))])
    m=b.m; R=b.R(); J=m.judge(p,R,None,None,None)
    def left_out(ks):
        W=JS0.ORACLE.worlds(m,M,muted=set(ks)); return None if W is None else {w.judge(p,R,w.line(R))['open'] for w in W}
    # Draft 25 (P251): p was made under R1, so R1 stays on its span after a2 lands met, and v, signed before a2, counts for
    # nothing after it: closed with rulings as bare, unmarked. Left out alone, a2 opens it again (A220: rulings that cancel
    # in a decision the same both ways go unmarked); the waiver alone still changes nothing. The rule between is now one
    # the line with rulings holds, so this world no longer shows P156's pair (O60)
    ok('A311 a line ruling lands a rule with a certified term, and a second one replaces it after a verdict: the first stays on the proposal\'s span, the verdict counts for nothing past the second, closed with rulings as bare and unmarked; the waiver in the verdict\'s own reach changes nothing alone (P156, P251)',
       None not in (c1,a1,bw,v,k2,c2,a2) and m.true(v) and J['open'] is False and J['bare'] is False and not J['mark']
       and left_out([bw])=={False} and left_out([a2])=={True} and left_out([a2,bw])=={False} and clean(b))
    # A312 (the port's C16, C19 and C22): p landed bare only, at a report valid only bare, which has no stored closure.
    # Main rule all[certified(1, met), met]; a pass meets T; a share's waiver x of T for p, which changes nothing; a judge
    # signs open, true; the share revoked. A waiver lands the removal of seat s4; s4 then reports p's block, invalid with
    # rulings (no seat), valid and matched bare. p stands open with rulings and is landed bare, closed: its judgment names
    # x through the verdict its bare landing's closure reads; its judged decision reads no verdict, so names only the
    # waiver. And the same with a later honest change setting rule/main to met
    MAINR=('all',cert(1,('met',)),('met',))
    for after in (False,True):
        b=Book(JS0.genesis(dict(NR,s4=EVERY+('narrow/review',)),{'charter':RC,'main':MAINR},[RV,T13]),JS0.recorded(M)); kk=share(b)
        p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s2,T13,'pass',p,[]); x=b.say(kk,p,'waive',ob=oid(T13)); v=b.verdict(s3,p); revoke(b,kk)
        crm,wr=via(b,[('root/s4',('root',),None),('seat/s4',b.ch().state['seat/s4'],None)]); ev=b.land(S('s4'),p); ch=True
        if after:
            q=b.propose(s1,[('rule/main',('rule',MAINR),('rule',('met',)))],X='charter'); b.say(s1,q,'approve')
            b.evidence(s3,RV,'pass',q,[(None,'rule/main','rule/main\0','full')]); ch=b.land(s0,q,X='charter')
        m=b.m; R=b.R(); c=b.ch(); J=m.judge(p,R,c,None,None); D_=m.judge(p,R,c,None,None,True)
        ok('A312 a proposal landed bare only, by a report valid only bare, a share\'s waiver that changes nothing in a verdict\'s own reach%s, and its judged decision naming only the seat\'s removal'%(', then an honest change to met: closed both ways and unmarked, the certified rule still on its span (P251)' if after else ': open, closed bare, its judgment naming the waiver through its bare landing\'s closure'),
           None not in (k1,x,v,crm,wr,ev,ch) and m.true(v) and ev not in m.valid and (J['open'] and J['bare'] is False and J['mark']=={x,wr} if not after else J['open'] is False and J['bare'] is False and not J['mark'])
           and D_['open'] and D_['bare'] is False and D_['mark']=={wr} and J.get('landed')==(None,ev)==D_.get('landed') and clean(b))   # after: MAINR stays on p's span, and v counts for nothing past the change (P251)
    # A313 (the port's C17, round 13's nest14 fork): a rival branch of the charter line. p with its own waiver z; an
    # honest charter change, a review pass beside one set aside (w, an own ruling that changes nothing), in force bare;
    # a fifth seat's checkpoint on genesis, seeing nothing of that block; then a checkpoint on it, not seeing the rival.
    # Past the change p is open, closed bare, naming w through its line's closure beside z; on the rival leaf the line
    # holds no such block, and p names z alone
    class HBook(Book):
        def __init__(s,*a): super().__init__(*a); s.hide=set()
        def all(s): return [i for i in super().all() if i not in s.hide]
    def checkpoint(b,u,c,seen=None):
        m=b.m; R=b.R(); pins={Y:m.chain(R,Y,c)[0][-1] for Y in c.pins} if c is m.line(R) else dict(c.pins)
        return b.put(u,'block',dict(commons='charter',prev=c.at,change=(),root=model.root_of(c.state),proposal=None,pins=pins),seen)
    O13=ob('main','',None,kinds=('review',),q='own')
    b=HBook(JS0.genesis(dict(NR,s4=EVERY+('narrow/review',)),{'charter':RC,'main':('met',)},[RV,T13]),JS0.recorded(M))
    p=b.propose(s1,[('a',None,1)],obliges=(O13,)); b.evidence(s1,T13,'pass',p,[]); z=b.say(s3,p,'waive',ob=oid(O13))
    q=b.propose(s1,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); b.evidence(s3,RV,'pass',q,[(None,'note','note\0','full')])
    k=b.evidence(s2,RV,'pass',q,[(None,'note','note\0','full')]); w=b.say(s0,k,'set-aside'); cn=b.land(s0,q,X='charter')
    c=b.ch(); before=[i for i in b.all() if not (b.m.reach[i]>>c.at)&1 and i!=c.at]
    f=checkpoint(b,S('s4'),b.m.path(c)[-2],seen=before); b.hide.add(f); c3=checkpoint(b,s0,b.ch())
    m=b.m; R=b.R(); J=m.judge(p,R,None,None,None); lf=[l for l in m.leaves() if l.at==f]; Jf=m.judge(p,m.on(lf[0]),lf[0],None,None) if lf else None
    ok('A313 a rival checkpoint on the charter block before the last, and a checkpoint on the last after it, an honest change with a set-aside that changes nothing between: past it, open, closed bare, naming the set-aside through the line\'s closure beside the own waiver; on the rival leaf, the waiver alone',
       None not in (cn,w,f,c3,z,Jf) and b.ch().at==c3 and len(m.leaves())==2 and m.inforce(m.blocks[cn]) is True and J['open'] and J['bare'] is False and J['mark']=={w,z}
       and Jf['open'] and Jf['bare'] is False and Jf['mark']=={z} and clean(b))
    # A314 (proofs section 13's item 5, made in section 6): a first report naming a proposal of another commons. q on acts,
    # whose block at height 1 gives it a version at main's height 2, with a waiver of its own obligation w; s0 reports main's
    # block at height 2 naming q. Judged there q would be open, marked by w: no judgment is made, so the block is unmatched,
    # not uncertified, bare too, with no marks, and q is carried out by nothing. Then the same report leaves out a charter
    # block making main's rule certified(2), and a checkpoint pins it: no re-judgment, still no marks. And under kernel
    # version 2, offered to a kernel that implements only 1: the report needs no judgment, so it isn't held, and its block
    # is unmatched both ways where it was held
    TA=ob('acts','',None,('test',))
    def cross(pin,lack=False):
        g=genesis(J4,{'charter':C1,'main':cert(1,C1),'acts':('all',C1,('met',))},[TA],more={'commons/acts':('commons',)})
        b=Book(g,JS0.recorded(M)); m=b.m
        if lack: b.charter(s2,[('kernel',None,('kernel',2))],s3)
        a1=b.propose(s1,[('x0',None,1)],X='acts'); b.say(s1,a1,'approve'); b.evidence(s2,TA,'pass',a1,[]); la=b.land(s0,a1,X='acts')
        p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); l=b.land(s0,p)
        q=b.propose(s1,[('x',None,1)],X='acts'); b.say(s1,q,'approve'); w=b.say(s3,q,'waive',ob=oid(TA)); keep=b.all()
        if pin: b.charter(s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,C1)))],s3)
        r=b.put(s0,'block',dict(commons='main',height=2,prev=m.valid[l][0],change=(('b',None,1),),root=model.root_of({'a':1,'b':1}),outside=None,proposal=q),seen=keep)
        cp=b.land(s2,None,change=[],X='charter') if pin else 0
        k=m
        if lack:
            k=M(m.gen,[],{1},m.kernels)
            for e in m.log: k.admit(e)
        R=b.R(); ch=k.line(R); bid=k.valid[r][0] if r in k.valid else None; h=2; r0=m.reach[r]&~(1<<r)
        Jq=m.judge(q,r0,m.line(r0),h,m.vo(m.seat_of(r)))                     # what judging it there would give
        return (None not in (la,l,q,w,r,cp) and bid is not None and Jq['open'] and w in Jq['mark'] and k.valid[r][1] is False and k.valid[r][2] is True
                and r not in k.unknown and k.status(R,'main',bid,ch)=='unmatched' and k.bstatus(R,'main',bid,ch)=='unmatched' and not k.block_marks(R,'main',bid,ch)
                and not k.full_marks(R,'main',bid,ch) and not k.pin_judgments(k.reports(bid,h,R,'main',ch),'main',h,ch) and m.judge(q,R)['open'] and 'landed' not in m.judge(q,R)
                and (lack or clean(b)))
    ok('A314 a first report naming another commons\' proposal, which judged there would be open and marked by a waiver: unmatched, not uncertified, bare too, with no judgment and no marks, and the proposal carried out by nothing',cross(False))
    ok('A314 the same report leaving out a charter block that makes the rule certified, at its pin: judged nowhere again, still no marks',cross(True))
    ok('A314 under a version a kernel lacks: never held, its block unmatched both ways',cross(False,True))
    # ---- draft 25: a tightened rule binds like an oblige/ entry (P250, P251)
    # A630: a report that left out a change of kernel version, under a rule with no certified term: judged again at the
    # pin under the new version, matched; a kernel that implements only version 1 holds the block there
    log=[]
    class Rec4(M):
        def admit(s_,e): log.append(e); return super().admit(e)
    b=Book(genesis(J4,{'charter':C1,'main':C1}),Rec4); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); keep=b.all()
    kc=b.charter(s3,[('kernel',None,('kernel',2))],s3); l=b.land(s0,p,seen=keep); pre=b.status(l); pin=b.land(s2,None,change=[],X='charter')
    k1=M(b.m.gen,[],{1}); idx=[k1.admit(e) for e in log]; Rk=sum(1<<i for i in idx if i is not None)
    ok('A630 a report that left out a change of kernel version, no certified term: judged again under the new version, matched; held by a kernel lacking it',
       None not in (kc,l,pin) and pre=='matched' and b.status(l)=='matched' and len(b.m.pin_judgments(b.m.reports(b.m.valid[l][0],1,b.R(),'main',b.ch()),'main',1,b.ch()))==1
       and k1.status(Rk,'main',k1.valid[idx[l]][0],k1.line(Rk))=='held')
    # A631: a proposal made under a certified rule, landed after a change to an uncertified one: the certified rule stays
    # on its span, so judges sign again after the change; a verdict signed before it counts for nothing
    for fresh in (False,True):
        b=Book(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.verdict(s2,p)
        c=b.charter(s3,[('rule/main',('rule',cert(1,C1)),('rule',C1))],s3); v2=b.verdict(s3,p) if fresh else 0; l=b.land(s0,p)
        ok('A631 a proposal made under certified(1, count 1), landed after main\'s rule became count 1, %s: %s'%('with a verdict signed after the change' if fresh else 'with only a verdict signed before it','matched' if fresh else 'unmatched'),
           None not in (v,c,v2,l) and b.status(l)==('matched' if fresh else 'unmatched'))
    # A632: verdict marks when only an earlier rule on the span has a certified term: p made under
    # all[certified(1, met), met]; an honest change to met; a share's waiver of T for p, a judge signs open, the share
    # revoked, a pass meets T. Open, closed bare, the waiver named through the verdict
    T13=ob('main','',None,kinds=('test',)); R1=('all',cert(1,('met',)),('met',))
    b=Book(JS0.genesis(J4,{'charter':C1,'main':R1},[T13]),JS0.recorded(M)); kk=share(b); p=b.propose(s1,[('b',None,1)])
    c=b.charter(s3,[('rule/main',('rule',R1),('rule',('met',)))],s3); bw=b.say(kk,p,'waive',ob=oid(T13)); v=b.verdict(s3,p); revoke(b,kk); k2=b.evidence(s1,T13,'pass',p,[])
    m=b.m; J=m.judge(p,b.R(),None,None,None)
    ok('A632 a certified term only on an earlier rule of the span still reads verdicts: open, closed bare, a revoked share\'s waiver in the verdict\'s own reach named',
       None not in (c,bw,v,k2) and m.true(v) and J['open'] and J['bare'] is False and bw in J['mark'] and clean(b))
    # ---- draft 26, from round 1 on draft 25
    # A660 (round 1's D1): main certified(1, all[count 1, met]) with T; a pass set aside; s0 signs p open, false with rulings
    # by its result only, so of unknown currency bare: a report of p is unknown bare in its own reach. The charter then
    # tightens main to count 9, or removes it, unread by the report; a checkpoint pins it. Bare the re-judgment is closed,
    # whatever the verdict does: known not matched, so unmatched bare (P257)
    T=ob('main','',None,('test',)); RU=cert(1,('all',C1,('met',)))
    for to in (('rule',('count','approve',ALL,9,())),None):
        b=Book(genesis(J4,{'charter':C1,'main':RU},[T]),JS0.recorded(M)); m=b.m
        p=b.propose(s2,[('a',None,1)]); b.say(s1,p,'approve'); e=b.evidence(s2,T,'pass',p,[]); x=b.say(s3,e,'set-aside')
        v=b.verdict(s0,p,lie='flip'); before=b.all(); q=b.propose(s3,[('rule/main',('rule',RU),to)],X='charter'); b.say(s3,q,'approve'); c=b.land(s3,q,X='charter')
        j=b.land(s1,p,seen=before); pin=b.land(s2,None,change=[],X='charter'); R=b.R(); ch=b.ch(); bid=m.valid[j][0]; r=m.reach[j]&~(1<<j)
        own=m.judge(p,r,m.line(r),1,m.vo(m.seat_of(j)))
        ok('A660 a report unknown bare in its own reach and known closed bare at its pin (main %s): unmatched bare'%('tightened to count 9' if to else 'removed'),
           None not in (p,e,x,v,c,j,pin) and own['bare'] is UNK and b.status(j)=='unmatched' and m.bstatus(R,'main',bid,ch)=='unmatched' and m.bstatus(R,'main',bid,ch,'half')=='unmatched' and clean(b))
    # A661 (round 1's D2): main's entry absent on the span with rulings: no rule there, so no gate and no verdict marks on
    # that side; bare the span holds count 1 alone. A waiver-landed certified rule, a verdict whose own reach holds a
    # revoked share's waiver, then a waiver-landed removal of main's entry: closed, open bare, marked by the two line
    # rulings only (judging section 7, verdicts sections 4 and 5)
    CR=cert(1,('all',C1,('met',))); RVc=ob('charter','',None,kinds=('review',))
    b=Book(genesis(J4,{'charter':('all',C1,('met',)),'main':C1},[RVc,T]),JS0.recorded(M)); m=b.m
    def waived(change):
        q=b.propose(s0,change,X='charter'); b.say(s1,q,'approve'); w_=b.say(s2,q,'waive',ob=oid(RVc)); return b.land(s0,q,X='charter'),w_
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); B1,w1=waived([('rule/main',('rule',C1),('rule',CR))])
    kk=b.put(s2,'share',dict(acts=EVERY,may=False,max=None,at=None)); w=b.say(kk,p,'waive',ob=oid(T)); v=b.verdict(s3,p)
    b.put(s2,'unshare',dict(of=kk,honor={}),seen=[]); b.say(s1,b.propose(s1,[('zz',None,1)]),'note'); B2,w2=waived([('rule/main',('rule',CR),None)])
    J=m.judge(p,b.R(),b.ch())
    ok('A661 a rule entry absent on the span reads no rules on that side: closed, open bare, marked by the line rulings, no verdict marks',
       None not in (B1,w,v,B2) and m.true(v) and J['open'] is False and J['bare'] is True and J['mark']=={w1,w2} and not m.verdict_marks(p,b.R(),b.ch(),None,(None,False)) and clean(b))
    # A662 (round 1's A5, O60): A311's world with p made after a2. With rulings p's span is [met], bare [R0]; only the world
    # with a2 alone left out holds R1. Open, closed bare, marked by a1 and a2; bw alone changes nothing, and a2 and bw
    # together close p, through R1, which neither reading holds: bw is named nowhere. P156's pair survives in this shape
    T13=ob('main','',None,kinds=('test',)); R0=('all',('by','s0','approve'),('met',)); R1=('all',cert(1,('met',)),('met',))
    b=Book(JS0.genesis(J4,{'charter':RC,'main':R0},[RV,T13]),JS0.recorded(M)); kk=share(b)
    c1,a1=via(b,[('rule/main',('rule',R0),('rule',R1))]); r1=model.rdig(b.ch(),'main'); c2,a2=via(b,[('rule/main',('rule',R1),('rule',('met',)))])
    p=b.propose(s1,[('b',None,1)]); bw=b.say(kk,p,'waive',ob=oid(T13)); v=b.verdict(s3,p,rule=r1); revoke(b,kk); k2=b.evidence(s1,T13,'pass',p,[])
    m=b.m; R=b.R(); J=m.judge(p,R,None,None,None)
    def left_out2(ks):
        W=JS0.ORACLE.worlds(m,M,muted=set(ks)); return None if W is None else {w_.judge(p,R,w_.line(R))['open'] for w_ in W}
    ok('A662 P156\'s pair after P251 (O60): p made after the second line ruling; open, closed bare, marked by the line rulings; bw alone changes nothing, bw with a2 closes p, and bw is named nowhere',
       None not in (c1,a1,c2,a2,bw,v,k2) and J['open'] and J['bare'] is False and J['mark']=={a1,a2} and bw not in J['mark'] and left_out2([bw])=={True} and left_out2([a2,bw])=={False} and clean(b))
    # A663 (the world oracle.py 1200 2 verdicts reached at 1089, on draft 26 as first committed): bare, a report judged at
    # its pin in its own reach reads a block below whose bare line is unknown at the pin and whose height no known charter
    # block pinned before, so its bare status as pinned is unknown, and its only first report in the report's own reach
    # names no proposal. Its status and first reports are read from one place, and a report naming none carries nothing
    # out: no error, and the oracle's worlds agree with every known bare value
    b=globals()['ruled'](JS0.recorded(M),random.Random(2*7489+1089)); m=b.m; bad=[]
    try: JS0.ORACLE.compare(m,b.R(),b.ch(),JS0.contexts,M,{},bad,1089); err=None
    except Exception as x: err=x
    ok('A663 a block below read as final where the bare line is unknown at the pin, its own-reach report naming nothing: judged without error, every known bare value as the inert worlds give it',
       m.fit and err is None and not bad)
    # A695 (round 3's R2): a certified rule doesn't stop A1 by itself: two honest judges sign p open in a reach where a
    # throwaway report keeps b1 unmatched; the throwaway revoked after the landing; at the pin b1 is final matched, S binds
    # p, and the judgment with it as final closes the landing (P265)
    St=ob('main','a','a\0',('test',),standing=True); RULE=cert(2,('all',C1,('met',)),ALL,('author',)); s4=S('s4')
    b=Book(genesis({'s%d'%i:EVERY for i in range(5)},{'charter':C1,'main':RULE})); m=b.m
    g0=b.put(s0,'share',dict(acts=EVERY,may=True,max=None,at=None)); g=b.put(g0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p1=b.propose(s2,[('x',None,1)],obliges=(St,)); b.say(s2,p1,'approve'); b.evidence(s1,St,'pass',p1,[]); b.verdict(s4,p1); b.verdict(s3,p1); before=b.all()
    k1=b.land(s1,p1); g1=b.put(g,'block',dict(m.E[k1].body,proposal=None),seen=before); p=b.propose(s2,[('a',None,1)]); b.say(s2,p,'approve')
    w1=b.verdict(s4,p); w2=b.verdict(s3,p); j=b.land(s0,p); pre=b.status(j); rv=b.put(g0,'unshare',dict(of=g,honor={})); pin=b.land(s2,None,change=[],X='charter')
    ok('A695 under a certified rule, honest judges who signed in a reach where a throwaway report kept b1 unmatched: matched before the pin, unmatched at it',
       None not in (k1,g1,w1,w2,j,rv,pin) and m.E[w1].body['result']=='open' and pre=='matched' and (b.status(k1),b.status(j))==('matched','unmatched') and 'landed' not in b.judge(p))
    return out
# ---- a second computation, from the text: verdicts, their truth, the certified term, and marks, on Plain's judging
def strip2(r):
    if r[0]=='certified': return strip2(r[4])
    if r[0] in('all','any'): return (r[0],)+tuple(map(strip2,r[1:]))
    return (r[0],r[1],r[2],strip2(r[3])) if r[0]=='changes' else r
_acts2=JS.acts2
JS.acts2=lambda r: JS.acts2(r[4]) if r[0]=='certified' else _acts2(r)
class Plain(JS.Plain):
    def __init__(s,m): super().__init__(m); s.ctx=[]; s.tr={}; s.tb={}; s.ownbare={}; s.own={}; s.jm={}; s.jsm={}; s.jo={}; s.jc={}; s.only=None; s.lr={}; s.jon={}; s.lnd={}; s.cl={}
    def kv(s,ch): return ch.state['kernel'][1] if 'kernel' in ch.state else s.m.kernels[0]
    def rd(s,ch,X): return digest('rule',ch.state['rule/'+X]) if 'rule/'+X in ch.state else None
    def smarks(s,p,R,ch,st,below=None,own=None,allown=None):
        """The marks of the states that differ: own rulings only of evidence that reaches p (P154)."""
        m=s.m; A=s.asides(R,ch); out=set(); X=m.E[p].body['commons']
        for i,(a,b) in st.items():
            if a!=b and None in (a,b):                                       # binds one way: the blocks below that brought it
                out|=s.below_marks(R,X,ch,below,lambda h,x: any(m.E[k].body['proposal'] is not None and m.E[m.E[k].body['proposal']].kind=='proposal' and i in {oid(d) for d in m.E[m.E[k].body['proposal']].body.get('obliges',())} for k in m.reports(x,h,R,X,ch)))
                out|=(own or {}).get(i,set())                                 # and its own rulings, where they change it
            elif a!=b: out|=(allown or {}).get(i,set())
        return out
    def line_rulings(s,ch):
        """Every charter block on the line, each in force here: what its decision would name were it to differ, read
        again off the text (P152)."""
        m=s.m
        if ch.at not in s.lr:
            out=set()
            for c in m.path(ch)[1:]:
                q=m.E[c.at].body['proposal']
                if q is not None: out|=s.closure(q,c.reach&~(1<<c.at),c.up,None,c.at,False,False)
            s.lr[ch.at]=out
        return s.lr[ch.at]
    def closure(s,p,R,ch,below,j,strip,here):
        """Everything a judgment's decision would name were it to differ (P152): its own marks, its states' marks and own
        rulings, the set-asides of rulings on it, and the closure of what it reads: each landing it keeps and where it
        stands, the blocks below it reads, every charter block on its line, and the verdicts its rule reads."""
        key=(p,R,ch.at,below,j,strip,here)
        if key not in s.cl:
            keep=s.only; s.only=None
            try:
                mk=s.judge(p,R,ch,below,j,strip,here)[2]; k2=(p,R,ch.at,below,j,strip,None,here)
                out=set(mk)|s.jsm.get(k2,set())|s.jo.get(k2,set())|s.jon.get(k2,set())
                L=s.lnd.get(k2)
                if L is not None:
                    out|=s.closure(*L,strip,False)
                    if not s.done(p,s.m.E[p].body['commons'],R,ch,None,True): out|=s.closure(p,R,ch,None,j,strip,True)
                    out|=s.reads(p,R,ch,None)
                else:
                    out|=s.reads(p,R,ch,below)
                    rules=s.span_rules(p,ch) or ()                                    # every rule on the span (P251)
                    if not strip and rules: out|=s.vmarks(p,R,ch,below,j,('all',)+tuple(x[1] for x in rules))
            finally: s.only=keep
            s.cl[key]=out
        return s.cl[key]
    def reads(s,p,R,ch,below):
        """The closure of the blocks below a judgment reads and of the charter line."""
        m=s.m; X=m.E[p].body['commons']; out=set(s.line_rulings(ch))
        names=[n for n,_,_ in m.E[p].body['change']]
        binds=lambda d: D(d)['standing'] and D(d)['commons']==X and any(inr(n,D(d)['lo'],D(d)['hi']) for n in names)
        if X!='charter' and X in ch.pins:
            for h,x in enumerate(m.chain(R,X,ch)[0][1:below],1):
                if m.body[x]['change']==m.E[p].body['change'] or any(m.E[k].body['proposal'] is not None and m.E[m.E[k].body['proposal']].kind=='proposal' and any(binds(d) for d in m.E[m.E[k].body['proposal']].body.get('obliges',())) for k in m.reports(x,h,R,X,ch)):
                    out|=m.full_marks(R,X,x,ch)
        return out
    def marks(s,p,R,ch,st,below=None,dd=False,own=None,allown=None):
        m=s.m; A=s.asides(R,ch); X=m.E[p].body['commons']; out=s.smarks(p,R,ch,st,below,own,allown)|s.line_rulings(ch)
        if dd: out|=s.below_marks(R,X,ch,below,lambda h,x: m.body[x]['change']==m.E[p].body['change'])
        names=[n for n,_,_ in m.E[p].body['change']]
        binds=lambda d: D(d)['standing'] and D(d)['commons']==X and any(inr(n,D(d)['lo'],D(d)['hi']) for n in names)
        if X!='charter' and X in ch.pins:                                    # the blocks below it reads, every mark in them
            for h,x in enumerate(m.chain(R,X,ch)[0][1:below],1):
                if m.body[x]['change']==m.E[p].body['change'] or any(m.E[k].body['proposal'] is not None and m.E[m.E[k].body['proposal']].kind=='proposal' and any(binds(d) for d in m.E[m.E[k].body['proposal']].body.get('obliges',())) for k in m.reports(x,h,R,X,ch)):
                    out|=m.full_marks(R,X,x,ch)
        return out|{x for t,xs in A.items() if m.E[t].kind=='ruling' and m.E[t].body['target']==p for x in xs}
    def below_marks(s,R,X,ch,below,hit):
        m=s.m; out=set()
        if X=='charter' or X not in ch.pins: return out
        for h,x in enumerate(m.chain(R,X,ch)[0][1:below],1):
            if hit(h,x) and m.status(R,X,x,ch)!=s.bst(R,X,x,ch): out|=m.block_marks(R,X,x,ch)
        return out
    def bare_ok(s,j,X,h):
        m=s.m; p=m.E[j].body['proposal']
        if p is None or m.E[p].kind!='proposal' or m.E[p].body['commons']!=X or m.E[p].body['change']!=m.E[j].body['change']: return False
        r=m.reach[j]&~(1<<j); keep=s.only; s.only=None
        try: return s.judge(p,r,m.line(r),h,j)[1]
        finally: s.only=keep
    def bst(s,R,X,b,ch):
        """The bare status: judging's (the first reports' own judgments read here, the pin's re-judgments as the model
        makes them, each by its bare result), and held where a report can't be judged in its own reach."""
        m=s.m; h=len(m.back(b))-1; evs=m.reports(b,h,R,X,ch)
        if m.unknown and any(k in m.unknown for k in evs):
            js=m.pin_judgments(evs,X,h,ch); sunk=any(J is None or J!='held' and not J['bare'] for _,J in js)
            return 'unmatched' if sunk or any(not m.valid[k][2] or not s.bare_ok(k,X,h) for k in evs if k not in m.unknown) else 'held'
        return super().bst(R,X,b,ch)
    def changed(s,ch):
        """The last charter block on the line whose change set an entry, read off the events."""
        for c in s.m.path(ch)[::-1]:
            if c.up is None or s.m.E[c.at].body['change']: return c.at
    def block_judged(s,p,R,ch,below):
        m=s.m; b=m.E[p].body; X=b['commons']
        if X=='charter': return s.changed(ch)
        if X not in ch.pins: return None
        c=m.chain(R,X,ch)[0]
        if below is not None: return c[below-1]
        on=[x for x in c if root_of(m.manifest(x))==b['base']]
        return on[-1] if on else None
    def judge(s,p,R,ch,below=None,j=None,strip=False,here=False):
        """(open, bare, mark) with the voice that made block j apart, or the judged decision if strip. here: where it
        stands, though it landed."""
        key=(p,R,ch.at,below,j,strip,s.only,here)
        if key in s.jm: return s.jm[key]
        m=s.m; X=m.E[p].body['commons']; none=(False,False,set())
        if below is None and not here:
            if X=='charter': mine=[c for c in m.path(ch)[1:] if m.E[c.at].body['proposal']==p]
            else: mine=[k for h,x in enumerate(m.chain(R,X,ch)[0][1:],1) if m.status(R,X,x,ch)=='matched' for k in m.reports(x,h,R,X,ch) if m.E[k].body['proposal']==p] if X in ch.pins else []
            if mine:
                k=mine[0]; L=(p,k.reach&~(1<<k.at),k.up,None,k.at) if X=='charter' else (p,m.reach[k]&~(1<<k),m.line(m.reach[k]&~(1<<k)),m.E[k].body['height'],k)
                s.lnd[key]=L                                                     # the landing it keeps: its closure is read
                if not s.done(p,X,R,ch,None,True):
                    o,b,mk=s.judge(p,R,ch,None,j,strip,True)
                    none=(False,b,(mk|s.closure(*L,strip,False)|s.closure(p,R,ch,None,j,strip,True)) if b else set())
                s.jm[key]=none; return none
        rules=s.span_rules(p,ch); V=s.version(p,R,ch,below)
        if V is None: s.jm[key]=none; return none
        A=s.asides(R,ch); st={}; own={}; allown={}; obs=s.obligations(p,R,ch,below); obb=s.obligations(p,R,ch,below,True)
        for i in set(obs)|set(obb):
            d=obs.get(i,obb.get(i))
            ws={k for k in bits(R) if m.E[k].kind=='ruling' and m.E[k].body['say']=='waive' and m.E[k].body['target']==p and m.E[k].body['ob']==i and m.level(k,R,ch)==2}; w=bool(ws)
            st[i]=(s.state(d,p,R,ch,V,set(A),w)[0] if i in obs else None,s.state(d,p,R,ch,V,set(),False)[0] if i in obb else None)
            allown[i]=ws|{x for t,xs in A.items() if m.E[t].kind=='evidence' and m.E[t].body['ob']==i and s.reaches(t,d,p,R,V) for x in xs}   # P154
            if i in obs and i not in obb and st[i][0]!=s.state(d,p,R,ch,V,set(),False)[0]: own[i]=allown[i]
            s.jo[key]=s.jo.get(key,set())|allown[i]                              # every own ruling, either way (P145)
        if rules is None or m.level(p,R,ch)<2: s.jm[key]=none; return none
        dr,db=s.done(p,X,R,ch,below,False),s.done(p,X,R,ch,below,True)
        rule=(None,('all',)+tuple(x[1] for x in rules))                        # every rule on the span (P251)
        r=strip2(rule[1]) if strip else rule[1]
        s.ctx.append((below,j)); o=not dr and s.holds(r,p,R,ch,st,True); b=not db and s.holds(r,p,R,ch,st,False); s.ctx.pop()
        s.jsm[key]=s.smarks(p,R,ch,st,below,own,allown); s.jon[key]={x for t,xs in A.items() if m.E[t].kind=='ruling' and m.E[t].body['target']==p for x in xs}
        out=(o,b,s.marks(p,R,ch,st,below,dr!=db,own,allown)|s.jo.get(key,set())|(set() if strip else s.vmarks(p,R,ch,below,j,rule[1])) if o!=b else set()); s.jm[key]=out; return out
    def vmarks(s,p,R,ch,below,j,r):
        """A123's mark, read off the text: every mark of the judged decision, in its own reach, its states' included, and
        every own ruling of its states (P145), of every verdict on the proposal true but for its result, where the rule has
        a certified term (P142)."""
        out=set(); m=s.m
        if not terms(r): return out
        for k in bits(R):
            if m.E[k].kind!='verdict' or m.E[k].body['p']!=p: continue
            s.true(k)
            if not s.tb.get(k): continue
            pk,rk,ck,bk=s.own[k]; out|=s.closure(pk,rk,ck,bk,None,True,False)
        return out
    def holds(s,r,p,R,ch,st,ruled):
        if r[0]!='certified': return super().holds(r,p,R,ch,st,ruled)
        if not s.holds(r[4],p,R,ch,st,ruled): return False
        below,j=s.ctx[-1]; V,gone=s.voices(r,p,R,ch,below,j,ruled); E,roots=s.graph(R,ch)
        return s.count(E,roots,V,gone)>=r[2]
    def voices(s,r,p,R,ch,below,j,ruled,ids=False):
        m=s.m; _,sc,t,ap,_=r; E,roots=s.graph(R,ch); gone=set(s.apart(ap,p,ch,E))|({s.seat(j)} if j is not None else set())
        keep=s.only; s.only=None; o,b,mk=s.judge(p,R,ch,below,None,True); s.only=keep
        if not(o if ruled else b): return set() if ids else (set(),gone)
        X=m.E[p].body['commons']; at=s.block_judged(p,R,ch,below); w=lambda x: 'open' if x else 'closed'
        subj=s.apart(('subjects',),p,ch,E); L=s.living(s.made_at(p))&s.living(ch); V=set()
        for k in bits(R):
            e=m.E[k]
            if e.kind!='verdict' or e.body['p']!=p or m.level(k,R,ch)!=2: continue
            v=s.seat(k); bd=e.body
            if v in gone or v not in L or not(v in subj if sc=='subjects' else inr(v[2],*sc)) or s.only is not None and v not in s.only: continue
            if bd['at']!=at or not s.true(k): continue
            if ruled and bd['result']!='open' or not ruled and not s.ownbare[k]: continue
            span=[]; c=ch; cv=m.line(m.reach[k]&~(1<<k))
            while True:
                span.append(c)
                if c is cv or c.up is None: break
                c=c.up
            if all(s.rd(c,X)==bd['rule'] and s.kv(c)==bd['kernel'] for c in span): V.add(k if ids else v)
        return V if ids else (V,gone)
    def true(s,k):
        if k not in s.tr:
            m=s.m; b=m.E[k].body; p=b['p']; r=m.reach[k]&~(1<<k); ch=m.line(r); X=m.E[p].body['commons']
            if X=='charter': below=None if b['at']==s.changed(ch) else False
            else:
                c=m.chain(r,X,ch)[0] if X in ch.pins else []
                below=[h+1 for h,x in enumerate(c) if x==b['at']]; below=below[0] if below else False
            if below is False: s.tr[k]=False
            else:
                keep=s.only; s.only=None; o,bb,mk=s.judge(p,r,ch,below,None,True); s.only=keep; s.ownbare[k]=bb; s.own[k]=(p,r,ch,below)
                s.tr[k]=(b['rule'],b['kernel'],b['result'])==(s.rd(ch,X),s.kv(ch),'open' if o else 'closed'); s.tb[k]=(b['rule'],b['kernel'])==(s.rd(ch,X),s.kv(ch))
        return s.tr[k]
def needs(r,names):
    """Whether a rule can't hold for a change to these names unless some certified term holds."""
    if r[0]=='all': return any(needs(x,names) for x in r[1:])
    if r[0]=='any': return all(needs(x,names) for x in r[1:])
    if r[0]=='changes': return any(inr(n,r[1],r[2]) for n in names) and needs(r[3],names)
    return r[0]=='certified'
def terms(r):
    if r[0] in('all','any'): return [y for x in r[1:] for y in terms(x)]
    if r[0]=='changes': return terms(r[3])
    return [r]+terms(r[4]) if r[0]=='certified' else []
# ---- random worlds: the judging sim's, with judges, certified rules and kernel versions
_rand_rule=JS.rand_rule
def rand_rule(r,X):
    inner=_rand_rule(r,X); k=r.random()
    if k<.3: return inner
    sc=r.choice([ALL,ALL,('s0','s2'),('s1',None)]); t=r.choice([1,1,2]); ap=r.choice([(),(),('author',)])
    if k<.8: return cert(t,inner,sc,ap)
    if k<.9: return ('all',inner,cert(t,('met',),sc,ap))
    return ('any',('by','s0','approve'),cert(t,inner,sc,ap)) if r.random()<.5 else ('all',C1,('changes','a','c',cert(t,inner,sc,ap)))
JS.EVERY=EVERY; JS.rand_rule=rand_rule
LIES=('flip','kernel','rule','at','copy','copy')
class World(JS.World):
    def __init__(s,r,M=Model): s.vlies=set(); s.busy=False; super().__init__(r,M)
    def charter_change(s,ch,K,u=None):
        if s.r.random()<.05: v=ch.state.get('kernel'); return (('kernel',v,('kernel',(v[1] if v else 1)+1)),)
        return super().charter_change(ch,K,u)
    def sign(s,u,p,K,fork=False,lie=None,old=False):
        """A judge signs a verdict on a proposal, from what it knows, on the head or an older block."""
        m=s.m
        if 'verdict' not in m.grants[u]['acts']: return None
        K=K|m.reach[p]; t=s.tip(K if fork else K|s.mine(u,K),u)
        R=K|(m.reach[t] if t is not None else 0)|(m.reach[u] if not isinstance(u,tuple) else 0); ch=m.line(R)
        if ch is None: return None
        X=m.E[p].body['commons']; at=None
        if old and X!='charter' and X in ch.pins: at=s.r.choice(m.chain(R,X,ch)[0])
        b=verdict_body(m,p,R,at); h=dict(b)
        if lie=='copy':                                                # what the decision is on the line, signed from less
            A=m.on(s.main()); A|=m.reach[p]
            if m.line(A) is not None and m.line(R|A) is not None: b=verdict_body(m,p,R|A,None)
        elif lie=='flip': b['result']={'open':'closed','closed':'open'}[b['result']]
        elif lie=='kernel': b['kernel']+=1
        elif lie=='rule': b['rule']=digest('rule','other')
        elif lie=='at': b['at']='nowhere'
        i=s.put(u,'verdict',b,K,fork)
        if i is not None and b!=h and b!=verdict_body(m,p,m.reach[i]&~(1<<i),b['at'] if X!='charter' and b['at'] in m.chain(R,X,ch)[0] else None): s.vlies.add(i)   # what it names joins its reach
        return i
    def put(s,u,kind,body,K=None,fork=False):
        """Before an honest landing, a few judges sync with the lander and sign."""
        if kind=='block' and K is None and body.get('proposal') is not None and not s.busy and s.r.random()<.75:
            s.busy=True
            try:
                m=s.m; p=body['proposal']; K0=s.know.get(u,0)
                if (K0>>p)&1:
                    gs,_=s.live(s.main())
                    for w in s.r.sample(gs,min(len(gs),s.r.randint(1,3))):
                        i=s.sign(w,p,K0,lie=s.r.choice(LIES) if s.r.random()<.06 else None)
                        if i is not None: s.join(u,m.reach[i])
            finally: s.busy=False
        return super().put(u,kind,body,K,fork)
    def step(s,bad=True):
        r,m=s.r,s.m
        if r.random()<.15:
            c=s.main(); gs=[g for g in s.live(c)[0] if 'verdict' in m.grants[g]['acts']]
            if not gs: return
            u=r.choice(gs); K=s.join(u,s.need(u),m.on(c) if r.random()<.8 else 0); P=[j for j in bits(K) if m.E[j].kind=='proposal']
            if P: s.sign(u,r.choice(P[-5:]),K,lie=r.choice(LIES) if r.random()<.1 else None,old=r.random()<.1)
            return
        return super().step(bad)
    def naughty(s,who=None):
        r,m=s.r,s.m
        if r.random()<.35 and (who is None or who):
            gs=who if who is not None else list(m.grants); A=s.all()
            if not A: return
            u=r.choice(gs); K=s.need(u)
            for x in r.sample(list(bits(A)),min(4,bin(A).count('1'))):
                if m.line(K|m.reach[x]) is not None: K|=m.reach[x]
            P=[j for j in bits(K) if m.E[j].kind=='proposal']
            if P: s.sign(u,r.choice(P),K,r.random()<.6,lie=r.choice(LIES) if r.random()<.2 else None)
            return
        return super().naughty(who)
def contexts(m,R,c):
    """Every place a decision is judged, with the block that judges it: where we stand, each first report, each charter block."""
    out=[(p,R,c,None,None) for p in bits(R) if m.E[p].kind=='proposal']
    for X in c.pins:
        for h,b in enumerate(m.chain(R,X,c)[0][1:],1):
            for j in m.reports(b,h,R,X,c):
                p=m.E[j].body['proposal']
                if p is not None and m.E[p].kind=='proposal': r=m.reach[j]&~(1<<j); out.append((p,r,m.line(r),h,j))
    for x in m.path(c)[1:]:
        p=m.E[x.at].body['proposal']
        if p is not None: out.append((p,x.reach&~(1<<x.at),x.up,None,x.at))
    return out
def attack(W,c,stats,bad,w):
    """A lone orderer, with up to two colluding judges, lands past what every other judge saw. Honest members propose,
    approve and give evidence; then one closes it, with a veto or a fail; the honest judges sync and sign; the colluders
    sign from before, and the orderer lands from before, with their verdicts."""
    r,m=W.r,W.m; A=m.on(c); gs,seats=W.live(c)
    Xs=[X for X in ('main','charter') if (X=='charter' or X in c.pins) and 'rule/'+X in c.state and model.has_cert(c.state['rule/'+X][1])]
    if not Xs: return
    X=r.choice(Xs); rule=c.state['rule/'+X]
    voice=lambda x: r.choice([g for g in gs if m.grants[g]['path'][0]==x])
    authors=[x for x in seats if 'propose' in m.grants[x]['acts']]
    if not authors: return
    a=voice(r.choice(authors)); K=W.join(a,A)
    if X=='charter': change=(('note%d'%len(m.E),None,('note',1)),)
    else: cur=m.manifest(m.chain(K,X,c)[0][-1]); n=r.choice(['a','b','x']); change=((n,cur.get(n),cur.get(n,0)+1),)
    if not needs(rule[1],[n for n,_,_ in change]): return
    p=W.put(a,'proposal',dict(commons=X,change=change,**({} if X=='charter' else {'base':root_of(m.manifest(m.chain(K,X,c)[0][-1]))})),K)
    if p is None or not (m.on(c)>>p)&1: return
    for x in seats:
        v=voice(x); W.put(v,'ruling',dict(target=p,say='approve'),W.join(v,m.reach[p],A))
        for d in m.obligations(p,m.on(c),c).values():
            if 'evidence/'+D(d)['kinds'][0] in m.grants[v]['acts']: W.evidence(v,p,d,W.join(v,m.on(c)),honest=True)
    pre=m.on(c)
    if not m.judge(p,pre,c,None,None,True)['open']: return
    E=None
    for x in r.sample(seats,len(seats)):
        v=voice(x); obs=list(m.obligations(p,pre,c).values())
        e=W.put(v,'ruling',dict(target=p,say='veto'),W.join(v,pre)) if r.random()<.6 or not obs else W.put(v,'evidence',dict(ob=oid(obs[0]),result='fail',kind=D(obs[0])['kinds'][0],p=p,base=W.base(pre,X),heads=(),slices=(),unpinned=False,commons=X),W.join(v,pre))
        if e is not None and not m.judge(p,m.on(c),c,None,None,True)['open']: E=e; break
    if E is None: return
    judges=[x for x in seats if 'verdict' in m.grants[x]['acts']]
    C=set(r.sample(judges,min(len(judges),r.choice([0,1,1,2]))))
    for x in judges:
        if x not in C: W.sign(voice(x),p,m.on(c))
    orderers=[g for g in gs if 'order' in m.grants[g]['acts']]
    if not orderers: return
    o=r.choice(orderers); K=pre; used=set()
    for x in C:
        i=W.sign(voice(x),p,pre,fork=True)
        if i is not None and not (m.reach[i]>>E)&1: K|=m.reach[i]; used.add(m.vo(x))
    body=W.body(X,K,p,change)
    if body is None: return
    j=W.put(o,'block',body,K,True)
    if j is None and X!='charter': return
    ov=m.vo(m.grants[o]['path'][0]); others=used-{ov}; landed=j is not None and (j in m.blocks or m.valid.get(j,(0,False))[1])
    stats['lone orderer attacks']=stats.get('lone orderer attacks',0)+1
    stats['attacks with %d other colluders'%len(others)]=stats.get('attacks with %d other colluders'%len(others),0)+1
    if landed:
        stats['landed with %d other colluders'%len(others)]=stats.get('landed with %d other colluders'%len(others),0)+1
        if (m.reach[j]>>E)&1: bad('an attack block reached what it was meant to leave out',w)
        if not others: bad('a lone orderer landed past what the judges saw',w)
        P=Plain(m); P.only=frozenset(others); r_=m.reach[j]&~(1<<j); h=None if X=='charter' else body['height']
        if not P.judge(p,r_,m.line(r_),h,j)[0]: bad('a landing past a veto needed verdicts other than the colluders\'',w)
def statuses(m,P,R,c,St,bad,w):
    """Every block's status read again off the text (judging's statuses, P250), each judgment with the report's maker
    apart."""
    JS.statuses(m,P,R,c,St,bad,w,lambda P_,p,Rs,lR,h,j: P_.judge(p,Rs,lR,h,j)[0])
def race(M,r):
    """A world for what a pin sees: a charter change races a landing on a certified commons, and a later charter block
    pins it. After the comparison's generator: a proposal, approvals, verdicts and perhaps a veto; up to three charter
    changes (a rule, a rule and back, a version, another commons' rule, a note, a checkpoint); a landing from a reach
    holding none, some or all of them, perhaps leaving out the veto; perhaps a block above; then pins, from reaches that
    hold the landing or not, and perhaps verdicts and a landing again."""
    VET=('all',C1,('none','veto',ALL,()))
    n=r.randint(3,5); names=['s%d'%i for i in range(n)]
    acts={x:tuple(a for a in EVERY if i==0 or a not in('order','verdict') or r.random()<.8) for i,x in enumerate(names)}
    def rnd_rule(plain=.15):
        inner=r.choice([C1,VET,('met',),('all',C1,C1),('all',('met',),C1)])
        if r.random()<plain: return inner
        sc=r.choice([ALL,ALL,('s0','s2'),('s1',None)]); t=r.choice([1,1,1,2,2,3]); ap=r.choice([(),(),('author',)]); k=r.random()
        if k<.7: return cert(t,inner,sc,ap)
        if k<.85: return ('all',C1,cert(t,('met',),sc,ap))
        return ('any',('by','s0','approve'),cert(t,inner,sc,ap))
    more={'commons/side':('commons',)}
    if r.random()<.3: more['kernel']=('kernel',r.choice([1,2]))
    b=Book(genesis(acts,{'charter':C1 if r.random()<.8 else cert(1,C1),'main':rnd_rule(),'side':rnd_rule()},[],names,more),M)
    if not b.m.fit: return b
    def L(*a,**k):
        try: return b.land(*a,**k)
        except (AttributeError,TypeError,KeyError): return None
    def without(x):
        if x is None: return None
        sn=[j for j in b.all() if not (b.m.reach[j]>>x)&1]; R_=0
        for j in sn: R_|=b.m.reach[j]
        return sn if b.m.line(R_) is b.ch() else None
    seats=[S(x) for x in names]; orderers=[x for x in seats if 'order' in b.m.grants[x]['acts']] or [S('s0')]
    judges=[x for x in seats if 'verdict' in b.m.grants[x]['acts']]
    def pin_without(x):
        sn=without(x); return L(r.choice(orderers),None,change=[],X='charter',seen=sn) if sn is not None else None
    def chg(u,change,seen=None):
        q=b.propose(u,change,X='charter',seen=seen)
        if q is None: return None
        for a in r.sample(seats,r.randint(1,len(seats))): b.put(a,'ruling',dict(target=q,say='approve'),seen=(seen or b.all())+[q])
        if model.has_cert(b.m.line(b.m.reach[q]).state['rule/charter'][1]):
            for j in r.sample(judges,min(len(judges),2)): b.verdict(j,q,seen=(seen or b.all())+[q])
        return L(r.choice(orderers),q,X='charter',seen=None if seen is None else seen+[x for x in b.all() if (b.m.reach[x]>>q)&1])
    X=r.choice(['main','main','side']); p=b.propose(r.choice(seats),[(r.choice('abc'),None,1)],X=X)
    if p is None: return b
    for a in r.sample(seats,r.randint(1,len(seats))): b.say(a,p,'approve')
    for j in r.sample(judges,r.randint(len(judges)//2,len(judges))): b.verdict(j,p)
    veto=b.say(r.choice(seats),p,'veto') if r.random()<.5 else None
    keep=[j for j in b.all() if j!=veto] if r.random()<.7 else b.all(); land=lambda: L(r.choice(orderers),p,X=X,seen=keep)
    l=land() if r.random()<.3 else None
    for _ in range(r.choice([0,1,1,2,2,3])):
        st=b.ch().state; k=r.random()
        if k<.35: c=chg(r.choice(seats),[('rule/'+X,st.get('rule/'+X),('rule',rnd_rule()))])
        elif k<.45:
            A_=st.get('rule/'+X); c=chg(r.choice(seats),[('rule/'+X,A_,('rule',rnd_rule()))])
            if c is not None: c=chg(r.choice(seats),[('rule/'+X,b.ch().state.get('rule/'+X),A_)])
        elif k<.65:
            v=st.get('kernel'); c=chg(r.choice(seats),[('kernel',v,('kernel',r.choice([x for x in (1,2,3) if x!=(v[1] if v else 1)])))])
        elif k<.75:
            Y='side' if X=='main' else 'main'; c=chg(r.choice(seats),[('rule/'+Y,st.get('rule/'+Y),('rule',rnd_rule()))])
        elif k<.85: c=chg(r.choice(seats),[('note%d'%len(b.m.E),None,('note',1))])
        else: c=pin_without(l) if l is not None else L(r.choice(orderers),None,change=[],X='charter')
        if c is not None and r.random()<.3: keep=keep+[c]
        if r.random()<.25:                                                 # something after, by a key that never saw the landing
            tgt=r.choice(seats); b.put(tgt,'ruling',dict(target=p,say='veto'),seen=without(l) if l is not None else None)
    if l is None: l=land()
    if l is not None and r.random()<.3:                                    # a second report from the same reach; a rule or version change holds one, pins below
        r2=b.put(r.choice(orderers),'block',dict(b.m.E[l].body),seen=keep)
        if r2 is not None:
            sn=[j for j in b.all() if not (b.m.reach[j]>>r.choice([l,r2]))&1]; R_=0
            for j in sn: R_|=b.m.reach[j]
            if b.m.line(R_) is b.ch():
                st=b.ch().state; v=st.get('kernel')
                chg_=[('rule/'+X,st.get('rule/'+X),('rule',rnd_rule()))] if r.random()<.5 else [('kernel',v,('kernel',r.choice([x for x in (1,2,3) if x!=(v[1] if v else 1)])))]
                q=b.propose(r.choice(seats),chg_,X='charter',seen=sn)
                if q is not None:
                    a_=b.put(r.choice(seats),'ruling',dict(target=q,say='approve'),seen=sn+[q])
                    if a_ is not None:
                        ch=b.ch(); new=model.apply(ch.state,b.m.E[q].body['change'])
                        if new is not None: b.put(r.choice(orderers),'block',dict(commons='charter',prev=ch.at,change=b.m.E[q].body['change'],root=root_of(new),proposal=q,pins=dict(ch.pins)),seen=sn+[q,a_])
    if l is not None and r.random()<.3:                                    # a throwaway share reports the block, and is revoked
        o=r.choice(orderers); k=b.put(o,'share',dict(acts=('order',),may=False,max=None,at=None),seen=keep)
        if k is not None:
            d=b.put(k,'block',dict(b.m.E[l].body,proposal=None),seen=keep+[k])
            if r.random()<.5: chg(r.choice(seats),[('note%d'%len(b.m.E),None,('note',1))],seen=without(l))
            b.put(o,'unshare',dict(of=k,honor={}))
    if l is not None and r.random()<.5:                                    # another first report of the same block, from another reach
        b.put(r.choice(orderers),'block',dict(b.m.E[l].body),seen=r.choice([keep,without(l) or keep]))
    if l is not None and r.random()<.4:                                    # a change that holds some reports but not others, pinning below
        xs=[j for j in b.all() if j in b.m.valid and b.m.valid[j][0]==b.m.valid.get(l,(None,))[0]]
        sn=[j for j in b.all() if not any((b.m.reach[j]>>x)&1 for x in r.sample(xs,r.randint(1,len(xs))))] if xs else None
        if sn is not None:
            R_=0
            for j in sn: R_|=b.m.reach[j]
            if b.m.line(R_) is b.ch():
                st=b.ch().state; q=b.propose(r.choice(seats),[('rule/'+X,st.get('rule/'+X),('rule',rnd_rule()))] if r.random()<.6 else [('note%d'%len(b.m.E),None,('note',1))],X='charter',seen=sn)
                if q is not None:
                    a_=b.put(r.choice(seats),'ruling',dict(target=q,say='approve'),seen=sn+[q])
                    if a_ is not None:
                        ch=b.ch(); new=model.apply(ch.state,b.m.E[q].body['change'])
                        if new is not None: b.put(r.choice(orderers),'block',dict(commons='charter',prev=ch.at,change=b.m.E[q].body['change'],root=root_of(new),proposal=q,pins=dict(ch.pins)),seen=sn+[q,a_])
    if l is not None and r.random()<.4:                                    # trailing checkpoints that hold a later veto, not the landing
        b.put(r.choice(seats),'ruling',dict(target=p,say='veto'),seen=without(l))
        for _ in range(r.randint(1,2)): pin_without(l)
    if l is not None and r.random()<.3:
        q2=b.propose(r.choice(seats),[('z%d'%len(b.m.E),None,1)],X=X)
        if q2 is not None:
            b.say(r.choice(seats),q2,'approve')
            for j in r.sample(judges,r.randint(0,len(judges))): b.verdict(j,q2)
            L(r.choice(orderers),q2 if r.random()<.7 else None,change=None if r.random()<.7 else [('y%d'%len(b.m.E),None,1)],X=X)
    if l is not None and r.random()<.3: pin_without(l)
    for _ in range(r.randint(1,2)):
        if r.random()<.6: L(r.choice(orderers),None,change=[],X='charter')
        else: chg(r.choice(seats),[('note%d'%len(b.m.E),None,('note',1))])
    if r.random()<.3:
        for j in r.sample(judges,r.randint(0,len(judges))): b.verdict(j,p)
        L(r.choice(orderers),p,X=X); L(r.choice(orderers),None,change=[],X='charter')
    return b
def ruled(M,r):
    """A world for rulings among verdicts, for oracle.py: certified rules on main and the charter; charter changes landed
    through a waiver, a note, a seat only a waiver set, or honest ones; blocks reported by any seat, those only a waiver
    set included; verdicts by live, late and such seats, onto old and current blocks, before and after rulings; evidence
    on main, some of it set aside; changes of rule/main, reviewed or waived, with charter verdicts."""
    s0,s1,s2,s3=S('s0'),S('s1'),S('s2'),S('s3'); RV=ob('charter','',None,kinds=('review',)); RC=('all',C1,('met',))
    TR=ob('main','',None,kinds=('review',)); OC=ob('main','',None,kinds=('test',),reads=('charter',)); T_=ob('main','',None,kinds=('test',))
    mains=[cert(1,C1),cert(2,C1),('any',('met',),cert(1,C1)),cert(1,('all',C1,('met',))),('all',cert(1,C1),('met',)),cert(1,C1,ALL,('author',)),cert(1,('met',)),cert(1,('met',))]
    charters=[RC,('all',cert(1,C1),('met',)),('all',C1,('met',),('changes','rule/','rule0',cert(1,C1)))]
    NR={'s%d'%i:EVERY+('narrow/review','narrow/test') for i in range(4)}
    b=Book(genesis(NR,{'charter':r.choice(charters),'main':r.choice(mains)},[RV]+[x for x in (TR,OC,T_) if r.random()<.5]),M); m=b.m
    if not m.fit: return b
    def via(change):
        q=b.propose(s0,change,X='charter'); b.say(s1,q,'approve'); b.say(s2,q,'waive',ob=oid(RV)); return b.land(s0,q,X='charter')
    def honest(change):
        q=b.propose(s1,change,X='charter'); b.say(s1,q,'approve'); b.evidence(s3,RV,'pass',q,[(None,change[0][0],change[0][0]+'\0','full')]); return b.land(s0,q,X='charter')
    seats=[s0,s1,s2,s3]; props=[]
    for step in range(r.randint(6,14)):
        try:
            k=r.random(); ch=b.ch()
            if k<.15:
                x=r.random(); nm='s%d'%(5+step)
                if x<.4: via([('note%d'%step,None,('note',1))])
                elif x<.7:
                    cb=via([('seat/'+nm,None,('seat','k'+nm,EVERY))]+([('root/'+nm,None,('root',))] if r.random()<.5 else []))
                    if cb is not None: seats.append(('seat',cb,nm))
                else:
                    c=honest([('seat/'+nm,None,('seat','k'+nm,EVERY))]+([('root/'+nm,None,('root',))] if r.random()<.6 else []))
                    if c is not None: seats.append(('seat',c,nm))
            elif k<.22:
                if r.random()<.5: honest([('note2x%d'%step,None,('note',2))])
                else: b.land(s0,None,change=[],X='charter')
            elif k<.38:
                cur=m.manifest(m.chain(b.R(),'main',ch)[0][-1]); n=r.choice(['a','b','z'])
                p=b.propose(r.choice(seats[:4]),[(n,cur.get(n),r.randint(1,2))] if cur.get(n)!=1 else [(n,1,None)])
                if p is not None: props.append(p); b.say(s1,p,'approve')
            elif k<.6 and props:
                p=r.choice(props); at=None
                if r.random()<.3: at=r.choice(m.chain(b.R(),'main',b.ch())[0])
                b.verdict(r.choice(seats),p,at=at,lie='flip' if r.random()<.1 else None)
            elif k<.72:
                u=r.choice(seats); cur=m.manifest(m.chain(b.R(),'main',ch)[0][-1])
                if props and r.random()<.5: b.land(u,r.choice(props))
                else: b.land(u,None,change=[('z',cur.get('z'),(cur.get('z') or 0)+1)])
            elif k<.85 and props:
                p=r.choice(props); d=r.choice(list(m.obligations(p,b.R(),b.ch()).values()) or [None])
                if d is None: continue
                hd=(('charter',b.ch().at),) if 'charter' in D(d)['reads'] or r.random()<.3 else ()
                e=b.evidence(r.choice(seats),d,r.choice(['pass','pass','fail']),p,[],heads=hd,base=r.choice([None,G]))
                if e is not None and r.random()<.3: b.say(r.choice(seats[:4]),e,'set-aside')
                if r.random()<.1: b.say(r.choice(seats[:4]),p,'waive',ob=oid(d))
                if r.random()<.35:                                                     # A123: every obligation passed, one pass set aside, a
                    ks=[]                                                              # judge signs, then fresh evidence
                    for d_ in m.obligations(p,b.R(),b.ch()).values():
                        h_=(('charter',b.ch().at),) if 'charter' in D(d_)['reads'] else (); ks.append((d_,h_,b.evidence(s3,d_,'pass',p,[],heads=h_)))
                    if ks:
                        d_,h_,k_=r.choice(ks)
                        if k_ is not None: b.say(r.choice(seats[:4]),k_,'set-aside')
                        b.verdict(r.choice(seats),p)
                        if r.random()<.7: b.evidence(r.choice(seats[:3]),d_,'pass',p,[],heads=h_)
            elif k<.92 and props:
                q=b.propose(r.choice(seats[:4]),[('rule/main',ch.state.get('rule/main'),('rule',r.choice(mains)))],X='charter')
                if q is None: continue
                b.say(s1,q,'approve')
                if r.random()<.5: b.evidence(s3,RV,'pass',q,[(None,'rule/main','rule/main\0','full')])
                else: b.say(s2,q,'waive',ob=oid(RV))
                for _ in range(r.randint(0,2)): b.verdict(r.choice(seats),q)
                if r.random()<.7: b.land(s0,q,X='charter')
            else: b.put(r.choice(seats[:4]),'vouch',dict(seat=r.choice(seats)))
        except (KeyError,TypeError,IndexError,AttributeError,ValueError): pass
    return b
def marked(M,r):
    """A world for marks at a pin and in a block's marks. One of: two proposals with the same change, each with its own
    veto and set-aside, the landing naming one and a co-report of the same block the other (A134, A138); a veto or a
    fail the landing leaves out, set aside after it by a key that never saw it, the set-aside held by a later left-out
    charter block or only by the pin (A135); an obligation a left-out charter block adds, waived after the landing by
    a key that never saw it, the waiver held by a later left-out block or only by the pin. Then one or two pins."""
    VET=('all',C1,('none','veto',ALL,())); T_=ob('main','',None,('test',))
    n=r.randint(3,5); names=['s%d'%i for i in range(n)]; seats=[S(x) for x in names]
    kind=r.choice(['two','aside','aside','waive'])
    inner=r.choice([VET,VET,('all',VET,('met',))]) if kind!='waive' else r.choice([('all',C1,('met',)),('all',VET,('met',))])
    rule=cert(r.choice([1,1,2]),inner,ALL,r.choice([(),('author',)])) if r.random()<.85 else inner
    tested=r.random()<.4; b=Book(genesis({x:EVERY for x in names},{'charter':C1,'main':rule,'side':C1},[T_] if tested else [],names,{'commons/side':('commons',)}),M); m=b.m
    if not m.fit: return b
    def L(*a,**k):
        try: return b.land(*a,**k)
        except (AttributeError,TypeError,KeyError,IndexError): return None
    def R_(sn):
        x=0
        for j in sn: x|=m.reach[j]
        return x
    def without(*xs): return [j for j in b.all() if not any(x is not None and (m.reach[j]>>x)&1 for x in xs)]
    def fresh(u,*xs): t=b.last.get(u); return t is None or not any(x is not None and (m.reach[t]>>x)&1 for x in xs)
    def left_change(avoid,change,keep_pins=False):
        """A charter change made without seeing avoid; keep_pins: it pins what the charter before it pinned."""
        sn=without(*avoid); us=[u for u in seats if fresh(u,*avoid)]
        if not us or m.line(R_(sn)) is None: return None
        q=b.propose(r.choice(us),change,X='charter',seen=sn)
        if q is None: return None
        a=b.put(r.choice(us),'ruling',dict(target=q,say='approve'),sn+[q]); seen=sn+[q]+([a] if a is not None else [])
        if not keep_pins: return L(r.choice(us),q,X='charter',seen=seen)
        ch=m.line(R_(seen)); new=None if ch is None else model.apply(ch.state,tuple(change))
        if new is None: return None
        return b.put(r.choice(us),'block',dict(commons='charter',prev=ch.at,change=tuple(change),root=root_of(new),proposal=q,pins=dict(ch.pins)),seen)
    def ev(u,p,res,seen=None):
        try: return b.evidence(u,T_,res,p,[(None,'',None,'full')],seen=seen)
        except (KeyError,TypeError,IndexError,AttributeError): return None
    def proposal():
        p=b.propose(r.choice(seats),[('a',None,1)])
        if p is None: return None
        for u in r.sample(seats,r.randint(1,len(seats))): b.say(u,p,'approve')
        if inner!=VET and r.random()<.8: ev(r.choice(seats),p,'pass')
        for u in r.sample(seats,r.randint(1,len(seats))): b.verdict(u,p)
        return p
    held=[]
    if kind=='two':
        ps=[proposal() for _ in range(2)]
        if None in ps: return b
        for p in ps:
            if r.random()<.75:
                v=b.say(r.choice(seats),p,'veto')
                if v is not None and r.random()<.8: b.say(r.choice(seats),v,'set-aside')
        keep=b.all(); c=b.charter(r.choice(seats),[('note1',None,('note',1))],r.choice(seats)) if r.random()<.7 else None
        os_=[u for u in seats if fresh(u,c)]
        if not os_: return b
        o=r.choice(os_); l=L(o,ps[0],seen=keep)
        if l is None: return b
        o2=[u for u in seats if u!=o and fresh(u,l)]
        if o2: body=dict(m.E[l].body); body['proposal']=ps[1]; b.put(r.choice(o2),'block',body,keep)
        if r.random()<.6: left_change([l],[('note2',None,('note',1))],r.random()<.6)
    else:
        p=proposal()
        if p is None: return b
        keep=b.all(); added=None
        if kind=='aside':
            t=b.say(r.choice(seats),p,'veto') if inner!=('all',C1,('met',)) and (not tested or r.random()<.6) else None
            if t is None: t=ev(r.choice(seats),p,'fail')
            if t is None: return b
            if r.random()<.8: b.charter(r.choice(seats),[('note1',None,('note',1))],r.choice(seats))
        else:
            added=ob('main','',None,('review',)); c=b.charter(r.choice(seats),[('oblige/9',None,('oblige',added))],r.choice(seats))
            if c is None: return b
            if r.random()<.5: b.charter(r.choice(seats),[('note1',None,('note',1))],r.choice(seats))
        os_=[u for u in seats if fresh(u,*[j for j in b.all() if j not in keep])] or seats
        o=r.choice(os_); l=L(o,p,seen=keep)
        if l is None: return b
        if r.random()<.3:                                                  # a co-report from the same reach, or one more
            o2=[u for u in seats if u!=o and fresh(u,l)]
            if o2: b.put(r.choice(o2),'block',dict(m.E[l].body),keep+([t] if kind=='aside' and r.random()<.5 else []))
        xs=[u for u in seats if fresh(u,l)]; sn=without(l)
        if xs and m.line(R_(sn)) is not None and r.random()<.9:
            if kind=='aside': held.append(b.put(r.choice(xs),'ruling',dict(target=t,say='set-aside'),sn))
            else: held.append(b.put(r.choice(xs),'ruling',dict(target=p,say='waive',ob=oid(added)),sn))
        if r.random()<.7: left_change([l],[('note2',None,('note',1))],r.random()<.5)
        if held and held[0] is not None and r.random()<.2:
            u=m.E[held[0]].under; sn=without(l)
            if fresh(u,l) and m.line(R_(sn)) is not None: b.put(u,'ruling',dict(target=p,say='veto'),sn)   # the same key vetoes too, unseen
    for _ in range(r.randint(1,2)): L(r.choice(seats),None,change=[],X='charter')
    return b
def check(M,worlds,seed,stats=None,stop=True,only=None):
    fails={}; stats=stats if stats is not None else {}
    def bad(k,w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
    St=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n)
    for w in (only or range(worlds)):
        r=random.Random(seed*100003+w); W=World(r,M); dirty=r.random()<.6
        for _ in range(r.randint(10,40)): W.step(dirty)
        m=W.m; c=W.main() if r.random()<.7 else r.choice(m.leaves()); R=m.on(c); P=Plain(m)
        vs=[j for j in bits(R) if m.E[j].kind=='verdict']; St('verdicts',len(vs)); St('certified rules',sum(model.has_cert(v[1]) for n,v in c.state.items() if n.startswith('rule/')))
        # 1 every verdict's truth, read again; every lie false
        for j in vs:
            if m.true(j)!=P.true(j): bad('truth differs from the text',w)
            if j in W.vlies and m.true(j): bad('a false verdict is true',w)
            St('true verdicts',m.true(j))
        # 2 decisions, judged decisions and marks, read again, at every place a decision is judged, the orderer apart
        for p,RR,ch,h,j in contexts(m,R,c):
            o=m.vo(m.seat_of(j)) if j is not None else None; X=m.E[p].body['commons']
            Jm=m.judge(p,RR,ch,h,o); Jp=P.judge(p,RR,ch,h,j); St('judged')
            same=m.twin(ch) is ch                                              # the text's second reading has no bare line
            if (Jm['open'],Jm['bare'],set(Jm['mark']))!=Jp if same else Jm['open']!=Jp[0]: bad('decision differs from the text',w)
            Sm=m.judge(p,RR,ch,h,None,True); Sp=P.judge(p,RR,ch,h,None,True)
            if (Sm['open'],Sm['bare'],set(Sm['mark']))!=Sp if same else Sm['open']!=Sp[0]: bad('judged decision differs from the text',w)
            St('judged on a line that differs bare',not same)
            if j in m.blocks and not Jm['open']: bad('a charter block whose decision was closed',w)
            if j in m.valid and m.valid[j][1]!=(Jm['open'] and m.E[j].body['change']==m.E[p].body['change']): bad('a landing matched against its decision',w)
            rule=ch.state.get('rule/'+X)
            if rule is None: continue
            for t in terms(rule[1]):
                V,gone,used=m.judges(t,p,RR,ch,h,o)[:3]
                if o is not None and o in V: bad('the orderer judged its own block',w)
                if used&W.vlies or not all(m.true(k) and m.level(k,RR,ch)==2 for k in used): bad('a verdict counted that should not',w)
                St('verdicts counted',len(used)); St('certified judged'); St('certified held',m.count(*m.graph(RR,ch),V,gone)>=t[2])
            if j is not None and model.has_cert(rule[1]): St('certified landings'); St('certified landings matched',Jm['open'])
        # 2b every report, first or not, matched as the text says
        for j in bits(R):
            if j in m.valid and m.E[j].body['proposal'] is not None and m.E[j].kind=='block' and m.E[m.E[j].body['proposal']].kind=='proposal':
                p=m.E[j].body['proposal']; r_=m.reach[j]&~(1<<j)
                if m.valid[j][1]!=(P.judge(p,r_,m.line(r_),m.E[j].body['height'],j)[0] and m.E[j].body['change']==m.E[p].body['change']): bad('a report matched against the text',w)
        # 2c at its first pin, a report that left out a charter change under a certified rule is judged again
        statuses(m,P,R,c,St,bad,w)
        for X in c.pins:                                                        # 2d and every block's bare status
            for bid in m.chain(R,X,c)[0][1:]:
                if m.twin(c) is c and m.bstatus(R,X,bid,c)!=P.bst(R,X,bid,c): bad('a bare status differs from the text',w)
                St('blocks whose bare status differs',m.bstatus(R,X,bid,c)!=m.status(R,X,bid,c))
        # 3 every ended or revoked key signs verdicts, true ones from any reach: no decision changes
        gone=BS.ended(m,c,R); under=[g for g in m.grants if any(q in gone for q in m.grants[g]['path']) and 'verdict' in m.grants[g]['acts']]
        props=[p for p in bits(R) if m.E[p].kind=='proposal']
        if under and props:
            St('ended judges attacking'); before={p:(m.judge(p,R,c)['open'],m.judge(p,R,c)['bare']) for p in props}
            for _ in range(10):
                u=r.choice(under); K=W.need(u)
                for x in r.sample(list(bits(R)),min(4,bin(R).count('1'))):
                    if m.line(K|m.reach[x]) is not None: K|=m.reach[x]
                W.sign(u,r.choice(props),K,r.random()<.5)
            N=m.on(c)
            for p,v in before.items():
                if (m.judge(p,N,c)['open'],m.judge(p,N,c)['bare'])!=v: bad('an ended judge changed a decision',w)
            R=N
        # 4 a lone orderer, and fewer colluders than the rule asks, can't land past what the other judges saw
        for _ in range(4): attack(W,c,stats,bad,w)
        # 5 the charter as last adopted: its live seats, all cooperating and judging, can open something, an orderer apart
        if m.fit and 'sealed' not in c.state and model.has_cert(c.state['rule/charter'][1]) and all(m.branch(g,c.reach if c.up else 0,c) is None for g in c.live.values()):
            K0=c.reach if c.up else 0; okc=False; St('certified charters cooperating')
            for a in [g for g in c.live.values() if 'propose' in m.grants[g]['acts']]:
                for nm,v in (('note',('note',1)),('seat/zz',('seat','kzz',('propose','rule'))),('rule/side',('rule',('met',))),('root/zz',('root',)),('oblige/9',('oblige',JS0.T))):
                    q=W.put(a,'proposal',dict(commons='charter',change=((nm,c.state.get(nm),v),)),K0,True)
                    if q is None: continue
                    def barred(r_,g):                                          # a none on approve that binds this name forbids g
                        if r_[0] in('all','any'): return any(barred(x,g) for x in r_[1:])
                        if r_[0]=='changes': return inr(nm,r_[1],r_[2]) and barred(r_[3],g)
                        if r_[0]=='certified': return barred(r_[4],g)
                        return r_[0]=='none' and r_[1]=='approve' and r_[2]!='subjects' and inr(g[2],*r_[2]) and not ('author' in r_[3] and m.vo(g)==m.vo(a))
                    for g in c.live.values():
                        if not barred(c.state['rule/charter'][1],g): W.put(g,'ruling',dict(target=q,say='approve'),K0|m.reach[q],True)
                        if 'evidence/review' in m.grants[g]['acts']:
                            for d in m.obligations(q,m.reach[q],c).values(): W.evidence(g,q,d,K0|m.reach[q],True)
                    every=lambda K: functools.reduce(lambda x,e: x|m.reach[e] if m.E[e] is not None and (m.reach[e]>>q)&1 else x,range(len(m.E)),K)
                    K=every(K0)
                    for g in c.live.values(): W.sign(g,q,K,True)
                    K=every(K)
                    if m.line(K) is c and any(m.judge(q,K,c,None,m.vo(g))['open'] for g in c.live.values() if 'order' in m.grants[g]['acts']): okc=True; break
                if okc: break
            if not okc: bad('nobody can change a certified charter',w)
        # 6 a race world: what a pin sees, against the second computation
        rb=race(M,random.Random(seed*7919+w)); rm=rb.m
        if rm.fit:
            rR=rb.R(); rc=rb.ch(); rP=Plain(rm); St('race worlds')
            statuses(rm,rP,rR,rc,St,bad,w)
            for p,RR,ch,h,j in contexts(rm,rR,rc):
                o=rm.vo(rm.seat_of(j)) if j is not None else None
                if (lambda J: (J['open'],J['bare'],set(J['mark'])))(rm.judge(p,RR,ch,h,o))!=rP.judge(p,RR,ch,h,j): bad('decision differs from the text, in a race',w)
        # 6b a world for marks at a pin and in a block's marks, against the second computation
        mb=marked(M,random.Random(seed*104729+w)); mm=mb.m
        if mm.fit:
            mR=mb.R(); mc=mb.ch(); mP=Plain(mm); St('mark worlds')
            statuses(mm,mP,mR,mc,lambda k,n=1: St('mark worlds, '+k,n),bad,w)
            for p,RR,ch,h,j in contexts(mm,mR,mc):
                o=mm.vo(mm.seat_of(j)) if j is not None else None
                if (lambda J: (J['open'],J['bare'],set(J['mark'])))(mm.judge(p,RR,ch,h,o))!=mP.judge(p,RR,ch,h,j): bad('decision differs from the text, in a mark world',w)
            for X in mc.pins:
                for h,bid in enumerate(mm.chain(mR,X,mc)[0][1:],1):
                    if mm.block_marks(mR,X,bid,mc): St('mark worlds, blocks with marks')
                    if mm.bstatus(mR,X,bid,mc)!=mP.bst(mR,X,bid,mc): bad('a bare status differs from the text, in a mark world',w)
                    St('mark worlds, blocks whose bare status differs',mm.bstatus(mR,X,bid,mc)!=mm.status(mR,X,bid,mc))
        if stop and fails: break
    return fails
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order
    n=int(sys.argv[1]) if len(sys.argv)>1 else 100; seed=int(sys.argv[2]) if len(sys.argv)>2 else 1
    sc=scenarios(); print('scenarios: %d of %d hold'%(sum(v for _,v in sc),len(sc)),[k for k,v in sc if not v])
    js=JS0.scenarios(Model); print('judging scenarios on this model: %d of %d hold'%(sum(v for _,v in js),len(js)),[k for k,v in js if not v])
    f0=JS0.check(Model,max(1,n//2),seed); f0['worlds']=f0.get('worlds',[])[:8]; print('judging worlds on this model:',f0)
    st={}; f=check(Model,n,seed,st,stop=False); f['worlds']=f.get('worlds',[])[:8]; print(f); print(st)
