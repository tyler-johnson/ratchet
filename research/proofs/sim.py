"""Checks what docs/proofs.md promises: named scenarios, each an attack on a proof and the outcome it must have, then
random worlds, where an honest proof of every question must be accepted and say what the ledger computes, a final status
must be the status on that line however much more is known, a checker that lacks a version must hold and never refuse,
and every mutated proof must be refused or say no more than is true. The worlds are the verdicts sim's: its random
worlds, its race worlds for what a pin sees, and its worlds for marks, each with one of the judging sim's worlds for rulings
below. Usage: sim.py [worlds] [seed]"""
import importlib.util, os, random, sys
import model
HERE=os.path.dirname(os.path.abspath(__file__))
def _load(name,path,as_model):
    spec=importlib.util.spec_from_file_location(name,path); m=importlib.util.module_from_spec(spec)
    keep=sys.modules.get('model'); sys.modules['model']=as_model
    try: spec.loader.exec_module(m)
    finally: sys.modules['model']=keep
    return m
VS=_load('verdicts_sim',os.path.join(HERE,'..','verdicts','sim.py'),model.V)
G,bits,ALL,EVERY,S,C1,cert,genesis=model.G,model.bits,model.ALL,VS.EVERY,VS.S,VS.C1,VS.cert,VS.genesis
T=VS.JS0.T
VET=('all',C1,('none','veto',ALL,()))
s0,s1,s2,s3=S('s0'),S('s1'),S('s2'),S('s3')
J4={'s%d'%i:EVERY for i in range(4)}
# ---- handling proofs
def evs(P): return {model.eid(w[0]):w for w in P[3]}
def put(P,k,v): d=dict(P); d[k]=v; return d
def without(P,*xs):
    out=put(P,3,tuple(w for w in P[3] if model.eid(w[0]) not in xs)); return out
def adding(P,*ws):
    e=evs(P); e.update({model.eid(w[0]):w for w in ws}); return put(P,3,tuple(e[i] for i in sorted(e)))
def result(P): return P[5][2]
def restate(P,res): return put(P,5,P[5][:2]+(res,)+P[5][3:])
def relabel(P,entries,kernels=None):
    """The same events under another genesis, every id they name and every id of the answer renamed, signatures kept:
    what a replayer without the keys can make."""
    kernels=kernels or P[1][1]; lid=model.ledger_id(entries,kernels); olid=model.ledger_id(*P[1]); pool=evs(P); new={}; stab=model.seats_of(P[1][0],olid,pool)
    gs=lambda y: (model.sid(lid if stab[y][0]==G else new.get(stab[y][0],stab[y][0]),stab[y][1]) if y in stab else new.get(y,y))
    for i in model.order(pool,set(pool),None,stab):
        x,sg=pool[i]; f=lambda y,ref: new.get(y,y)
        u,pv,sn,b=model.walk(x[1],x[2],x[4],x[5],x[6],f,model.cv_enc(pool,x),lambda y,ref: gs(y)); y=(lid,x[1],u,x[3],pv,tuple(sorted(sn)),b,x[7]); new[i]=model.eid(y); pool[new[i]]=(y,sg)
    ren=lambda v: tuple(ren(a) for a in v) if isinstance(v,tuple) else lid if v==olid else gs(v) if v in stab else new.get(v,v)
    ws=sorted(((pool[new[i]]) for i in evs(P)),key=lambda w: model.eid(w[0]))
    return {0:P[0],1:(entries,kernels),2:tuple(sorted(new.get(a,a) for a in P[2])),3:tuple(ws),4:ren(P[4]),5:ren(P[5])}
def bundle(m,anchors,q,ans):
    """A proof put together by hand: the anchors' reach whole, with whatever question and answer."""
    R=model.reach(m,anchors); ws=sorted((m.wire[m.ids[j]] for j in bits(R)),key=lambda w: model.eid(w[0]))
    return {0:model.VERSION,1:(dict(m.gen),tuple(m.kernels)),2:tuple(sorted(m.ids[a] for a in anchors)),3:tuple(ws),4:q,5:ans}
def raw(m,u,kind,body,seen,seq=None,prev=-1):
    """An event's bytes, signed by its own key, whether or not it is an event."""
    last=max((j for j,e in enumerate(m.E) if e is not None and e.under==u),default=None) if prev==-1 else prev
    seq=(m.E[last].seq+1 if last is not None else 0) if seq is None else seq
    e=model.Ev(kind,u,seq,last,[j for j in seen if j!=last],body); n=len(m.E); m.E.append(e)
    try: x=model.encode(m,n)
    finally: m.E.pop()
    i=model.eid(x); return (x,model.sign(model.skey(m,u),i))
class Book(VS.Book):
    def __init__(s,g,P=model): super().__init__(g,P.Model); s.P=P
    def prove(s,anchors,q,base=()): return s.P.prove(s.m,anchors,q,base)
    def check(s,P,**kw): return s.P.Checker(s.m.lid,**kw).check(P)
    def bid(s,j): return s.m.valid[j][0]
    def st(s,j,anchors): return s.prove(anchors,('status',s.m.E[j].body['commons'],s.bid(j)))
def scenarios(P=model):
    out=[]; Bk=lambda g: Book(g,P)
    def ok(name,v): out.append((name,bool(v)))
    acc=lambda o: o[0]=='accepted'
    # A145: a withheld veto. The veto is in the report's reach, so the proof must hold it; without it, nothing is accepted
    b=Bk(genesis(J4,{'charter':C1,'main':VET})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.say(s3,p,'veto'); l=b.land(s0,p)
    pr=b.st(l,[l]); w=without(pr,b.m.ids[v]); lie=restate(w,(0,0)+result(pr)[2:])
    ok('A145 a proof holding the veto shows the block unmatched',acc(b.check(pr)) and result(pr)[0]==1)
    ok('A145 a proof without the veto is refused, whatever it claims',b.check(w)==('refused','missing') and b.check(lie)==('refused','missing'))
    # A146: the orderer leaves the veto out of its report's reach. Matched, and the proof can show the veto is not there
    b=Bk(genesis(J4,{'charter':C1,'main':VET})); p=b.propose(s1,[('a',None,1)]); a=b.say(s1,p,'approve'); keep=b.all(); v=b.say(s3,p,'veto'); l=b.land(s0,p,seen=keep)
    pr=b.st(l,[l]); out_=b.prove([l],('in',v)); cp=b.land(s2,None,change=[],X='charter'); fin=b.st(l,[cp])
    ok('A146 a veto the orderer left out: matched, and its absence from the reach is shown',acc(b.check(pr)) and result(pr)[0]==0 and b.check(out_)==('accepted',out_[5]) and result(out_) is False)
    ok('A146 pinned by a checkpoint that holds the veto, the block stays matched (A131): the proof says what was reached',acc(b.check(fin)) and result(fin)[:3]==(0,0,True))
    # A147: a forged signature on a share
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); k=b.put(s1,'share',dict(acts=EVERY,may=False,max=None,at=None)); p=b.propose(s2,[('a',None,1)]); b.say(k,p,'approve'); l=b.land(s0,p)
    pr=b.st(l,[l]); x,_=evs(pr)[b.m.ids[k]]; forged=adding(without(pr,b.m.ids[k]),(x,model.sign('kforger',b.m.ids[k])))
    ok('A147 a share signed by a key that is not its parent\'s is no event, nor what stands on it',acc(b.check(pr)) and result(pr)[0]==0 and b.check(forged)==('refused','not-an-event'))
    # A148: a share beyond its parent's capabilities is an event, but its approval counts for nothing
    seats=dict(J4); seats['s3']=tuple(a for a in EVERY if a!='rule'); b=Bk(genesis(seats,{'charter':C1,'main':C1}))
    k=b.put(s3,'share',dict(acts=EVERY,may=False,max=None,at=None)); p=b.propose(s2,[('a',None,1)]); b.say(k,p,'approve'); l=b.land(s0,p)
    pr=b.st(l,[l]); lie=restate(pr,(0,0)+result(pr)[2:]); sk=b.prove([l],('standing',k))
    ok('A148 a share beyond its parent: unmatched, and a claim of matched is refused',acc(b.check(pr)) and result(pr)[0]==1 and b.check(lie)==('refused','differs') and result(sk)[:2]==(False,()) and acc(b.check(sk)))
    # A149: a stale pin. Before its first pin a status is provisional; a proof claiming it final is refused; once pinned
    # it is judged again under the rule change the landing left out, and every later reach on the line says the same
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
    b.charter(s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,C1)))],s3); l=b.land(s0,p,seen=keep)
    pre=b.st(l,[l]); stale=restate(pre,result(pre)[:2]+(True,)+result(pre)[3:]); cp=b.land(s2,None,change=[],X='charter'); fin=b.st(l,[cp])
    q=b.propose(s1,[('b',None,1)]); b.say(s1,q,'approve'); cp2=b.land(s2,None,change=[],X='charter'); later=b.st(l,[cp2])
    ok('A149 before its pin: matched, provisional; claimed final, refused',acc(b.check(pre)) and result(pre)[:3]==(0,0,False) and b.check(stale)==('refused','differs'))
    ok('A149 at its pin: unmatched, final, judged again; the same from any later reach',acc(b.check(fin)) and result(fin)[:3]==(1,1,True) and result(fin)[4][0][3] is not None and result(later)==result(fin))
    ok('A149 the report\'s own judgment is the same before and after the pin',result(pre)[4][0][2]==result(fin)[4][0][2])
    # A150: final stays final: after the pin, a co-orderer's report naming nothing, and the revocation of the reporter
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); k=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None)); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
    l=b.land(k,p); cp=b.land(s2,None,change=[],X='charter'); fin=b.st(l,[cp])
    co=b.put(s3,'block',dict(b.m.E[l].body,proposal=None),seen=[j for j in b.all() if not (b.m.reach[j]>>l)&1]); b.put(s0,'unshare',dict(of=k,honor={})); later=b.st(l,[b.all()[-1]])
    ok('A150 a final status stays: a later co-report and a revocation of the reporter change nothing',acc(b.check(fin)) and result(fin)[:3]==(0,0,True) and co is not None and result(later)==result(fin))
    # A151: a provisional status moves: a co-report naming nothing, before any pin, sinks it (verdicts A137)
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); keep=b.all(); l=b.land(s0,p); pre=b.st(l,[l])
    co=b.put(s3,'block',dict(b.m.E[l].body,proposal=None),seen=keep); both=b.prove([l,co],('status','main',b.bid(l)))
    ok('A151 a provisional status can change: matched, then a co-report makes it unmatched',result(pre)[:3]==(0,0,False) and acc(b.check(both)) and result(both)[:3]==(1,1,False) and len(result(both)[4])==2)
    # A152: another line. Two checkpoints on genesis; a landing on the second line
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); base=b.all(); cA=b.land(s0,None,change=[],X='charter',seen=base); cB=b.land(s1,None,change=[],X='charter',seen=base)
    p=b.propose(s2,[('a',None,1)],seen=[cB]); a=b.put(s2,'ruling',dict(target=p,say='approve'),seen=[cB,p]); l=b.land(s1,p,seen=[cB,p,a]); pB=b.land(s1,None,change=[],X='charter',seen=[cB,p,a,l])
    pr=b.st(l,[pB]); lid=b.m.lid; idA,idB=b.m.ids[cA],b.m.ids[cB]
    ok('A152 a proof from another line is refused by a checker on its own line, and accepted, naming its line, by one with none',
       b.check(pr,line=[lid,idA])==('refused','off-line') and acc(b.check(pr)) and acc(b.check(pr,line=[lid,idB])) and pr[5][0]==b.m.ids[pB])
    two=bundle(b.m,[cA,l],('in',idA),pr[5])
    ok('A152 anchors on two lines are refused',b.check(two)==('refused','two-lines'))
    # A153: a truncated reach: any event the anchors reach, left out, refuses the proof
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); vv=b.verdict(s2,p); ch=b.charter(s3,[('note',None,('note',1))],s3)
    l=b.land(s0,p); cp=b.land(s2,None,change=[],X='charter'); pr=b.st(l,[cp])
    cut=[without(pr,b.m.ids[x]) for x in (ch,p,vv,l)]; short=put(adding(put(b.prove([p],('in',p)),2,pr[2]),evs(pr)[b.m.ids[cp]]),5,pr[5])
    ok('A153 a proof missing any event its anchors reach is refused',acc(b.check(pr)) and all(b.check(c)==('refused','missing') for c in cut+[short]))
    # A154: a missing set-aside mark. The block is matched only through a set-aside of a fail: its mark, and what it would
    # have been, are in the answer, and a proof without them is refused
    b=Bk(genesis(J4,{'charter':C1,'main':('all',('met',),C1)},[T])); p=b.propose(s1,[('a',None,1)]); b.evidence(s1,T,'pass',p,[(None,'a','b','full')])
    f=b.evidence(s2,T,'fail',p,[(None,'a','b','full')]); x=b.say(s3,f,'set-aside'); b.say(s1,p,'approve'); l=b.land(s0,p); pr=b.st(l,[l]); r_=result(pr)
    nomark=restate(pr,r_[:5]+((),)); nobare=restate(pr,(0,0)+r_[2:]); dec=b.prove([l],('decision',p)); st_=result(dec)[0][3][3][0]
    D_=model.STATE.index
    ok('A154 a block matched by a set-aside shows the mark and that it would have been unmatched',acc(b.check(pr)) and r_[:2]==(0,1) and r_[5]==(b.m.ids[x],))
    ok('A154 a proof that drops the mark, or the bare status, is refused',b.check(nomark)==('refused','differs') and b.check(nobare)==('refused','differs'))
    ok('A154 the decision shows the obligation met, disputed bare, naming the set-aside',acc(b.check(dec)) and result(dec)[0][0]=='landed' and st_[1:]==(D_('met'),D_('disputed'),(b.m.ids[x],)))
    ok('A154 the decision is open, would have been closed, and its mark names the set-aside',result(dec)[0][3][:3]==(True,False,(b.m.ids[x],)))
    # A155: a lying orderer. A claim of matched for an unmatched block is refused; a charter block whose decision is closed,
    # signed by the orderer, is no event, and a proof anchored on it is refused
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); l=b.land(s0,p); pr=b.st(l,[l]); lie=restate(pr,(0,0)+result(pr)[2:])
    q=b.propose(s1,[('note',None,('note',1))],X='charter'); ch=b.ch(); new=model.V.apply(ch.state,b.m.E[q].body['change'])
    w=raw(b.m,s0,'block',dict(commons='charter',prev=ch.at,change=b.m.E[q].body['change'],root=model.root_of(new),proposal=q,pins=dict(ch.pins)),b.all())
    base=b.prove([q],('in',q)); bad=adding(put(base,2,(model.eid(w[0]),)),w)
    ok('A155 an orderer\'s claim of matched for an unmatched block is refused',result(pr)[0]==1 and b.check(lie)==('refused','differs'))
    ok('A155 a charter block made without an open decision is no event: refused',b.check(bad)==('refused','not-an-event'))
    # A156: under a certified rule the orderer can leave the veto out only with t judges who signed without it, and the
    # proof's certificate names them
    b=Bk(genesis(J4,{'charter':C1,'main':cert(2,VET)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); base=b.all()
    v1=b.verdict(s1,p); v2=b.verdict(s2,p); keep=b.all(); b.say(s3,p,'veto'); l1=b.land(s0,p,seen=keep); pr=b.st(l1,[l1]); own=result(pr)[4][0][2]
    b2=Bk(genesis(J4,{'charter':C1,'main':cert(2,VET)})); p2=b2.propose(s1,[('a',None,1)]); b2.say(s1,p2,'approve'); base2=b2.all(); u1=b2.verdict(s1,p2); b2.say(s3,p2,'veto'); l2=b2.land(s0,p2,seen=base2+[u1])
    ok('A156 left out past two judges who signed without the veto: matched, the certificate naming both',acc(b.check(pr)) and result(pr)[0]==0 and own[4]==tuple(sorted([b.m.ids[v1],b.m.ids[v2]])))
    ok('A156 with one judge, unmatched',result(b2.st(l2,[l2]))[0]==1)
    # A157: replay to another genesis
    g1=genesis(J4,{'charter':C1,'main':C1}); g2=dict(g1,note=('note',9))
    b=Bk(g1); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p); pr=b.st(l,[l]); lid2=model.ledger_id(g2,pr[1][1])
    swapped=put(put(pr,1,(g2,pr[1][1])),5,(lid2,)+pr[5][1:]); rel=relabel(pr,g2)
    ok('A157 replayed to another ledger: refused for its genesis, its events\' ledger, or their signatures',P.Checker(lid2).check(pr)==('refused','other-ledger') and P.Checker(lid2).check(swapped)==('refused','other-ledger')
       and P.Checker(lid2).check(rel)==('refused','not-an-event') and acc(b.check(pr)))
    # A158: held. A checker that lacks the version in force holds; one that has it accepts
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); b.charter(s0,[('kernel',None,('kernel',2))],s1); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); l=b.land(s0,p)
    cp=b.land(s3,None,change=[],X='charter'); pr=b.st(l,[cp])
    vi=b.all()[-3]; vt=b.prove([cp],('truth',vi)); q2=b.propose(s1,[('b',None,1)]); b.say(s1,q2,'approve'); b.verdict(s2,q2); pq=b.prove([b.all()[-1]],('permits',q2,s3))
    ok('A158 held where a version is lacking, at a report or at a charter block; accepted by one with both',b.check(pr,impl={1})==('held',2) and b.check(pr,impl={2})==('held',1) and acc(b.check(pr,impl={1,2})))
    ok('A158 a verdict\'s truth, and an act, under a version lacking: held',b.m.E[vi].kind=='verdict' and acc(b.check(vt)) and b.check(vt,impl={1})==('held',2) and result(pq)[0] and b.check(pq,impl={1})==('held',2))
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
    b.charter(s3,[('kernel',None,('kernel',2))],s3); l=b.land(s0,p,seen=keep); cp=b.land(s2,None,change=[],X='charter'); pr=b.st(l,[cp])
    ok('A158 held where only the re-judgment at the pin needs the version lacking',acc(b.check(pr)) and result(pr)[0]==1 and b.check(pr,impl={1})==('held',2))
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.verdict(s2,p); keep=b.all()
    b.charter(s3,[('kernel',None,('kernel',2))],s3); l=b.land(s0,p,seen=keep); cp=b.land(s2,None,change=[],X='charter'); pr=b.st(l,[cp])
    ok('A158 held where the report closes in its own reach and the re-judgment at the pin needs the version lacking',acc(b.check(pr)) and result(pr)[0]==1 and b.check(pr,impl={1})==('held',2))
    # A777: a block first pinned after a charter block that reached its report, pinned nothing new and set 3: a status
    # proof needs 3, the version before the pin, so a checker lacking it holds where a full one shows the block matched (P331)
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p)
    q=b.propose(s3,[('kernel',None,('kernel',3))],X='charter'); a=b.say(s3,q,'approve'); ch=b.ch(); chg=b.m.E[q].body['change']
    c=b.put(s3,'block',dict(commons='charter',prev=ch.at,change=chg,root=model.root_of(model.V.apply(ch.state,chg)),proposal=q,pins=dict(ch.pins)))
    cp=b.land(s2,None,change=[],X='charter'); pr=b.st(l,[cp])
    ok('A777 a status at a first pin made under a version a checker lacks: held; matched by a full one',
       None not in (l,c,cp) and acc(b.check(pr)) and result(pr)[0]==0 and b.check(pr,impl={1,2})==('held',3))
    # A159: smuggled, reordered and repeated events
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); x=b.say(s2,p,'note'); a=b.say(s1,p,'approve')
    pr=b.prove([x],('decision',p)); big=b.prove([x,a],('decision',p)); smug=put(put(big,2,pr[2]),5,big[5])
    ws=list(pr[3]); ws[0],ws[1]=ws[1],ws[0]; ro=put(pr,3,tuple(ws)); du=put(pr,3,pr[3]+pr[3][-1:])
    ok('A159 a later approval smuggled in, to open a decision, is refused',not result(pr)[0][3][0] and result(big)[0][3][0] and b.check(smug)==('refused','extra'))
    ok('A159 events out of order, or twice, are refused',b.check(ro)==('refused','not-canonical') and b.check(du)==('refused','not-canonical'))
    # A160: deltas. A checker that holds one pin's reach takes the next proof as what is new
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p); c1=b.land(s2,None,change=[],X='charter')
    q=b.propose(s1,[('b',None,1)]); b.say(s1,q,'approve'); l2=b.land(s0,q); c2=b.land(s2,None,change=[],X='charter')
    full=b.st(l2,[c2]); d=b.prove([c2],('status','main',b.bid(l2)),[c1]); ch_=P.Checker(b.m.lid); first=ch_.check(b.st(l,[c1]))
    ok('A160 a delta against a held reach is accepted and smaller',acc(first) and ch_.check(d)==('accepted',full[5]) and len(d[3])<len(full[3]))
    ch2=P.Checker(b.m.lid); ch2.check(b.st(l,[c1])); old=b.m.ids[p]; ch3=P.Checker(b.m.lid); ch3.check(b.st(l,[c1]))
    ok('A160 a delta to a checker without the base, or listing what the base holds, or short of an event, is refused',b.check(d)==('refused','no-base')
       and ch2.check(adding(d,evs(b.st(l,[c1]))[old]))==('refused','extra') and ch3.check(without(d,b.m.ids[q]))==('refused','missing'))
    # A161: absence within a reach is proved, and only within it
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); x=b.say(s2,p,'note'); v=b.say(s3,p,'veto'); late=b.say(s0,p,'note')
    no=b.prove([x],('in',v)); yes=b.prove([late],('in',v)); lie=restate(no,True); ck=P.Checker(b.m.lid); ck.check(yes)
    ok('A161 an event outside the reach is shown absent; a claim it is there is refused',acc(b.check(no)) and result(no) is False and result(yes) is True and b.check(lie)==('refused','differs'))
    ok('A161 a checker that holds the event from another proof still answers for the reach alone',ck.check(no)==('accepted',no[5]))
    # A162: a verdict's truth
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); f=b.verdict(s2,p,lie='flip'); t=b.verdict(s3,p)
    pf=b.prove([f],('truth',f)); pt=b.prove([t],('truth',t))
    ok('A162 a false verdict is shown false, a true one true, and a claim otherwise refused',result(pf)[0] is False and result(pt)[0] is True and acc(b.check(pf)) and b.check(restate(pf,(True,)+result(pf)[1:]))==('refused','differs'))
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('note',None,('note',1))],X='charter'); c=b.charter(s3,[('other',None,('note',2))],s3)
    v=b.put(s2,'verdict',dict(p=p,at=c,rule=model.V.rdig(b.ch(),'charter'),kernel=1,result='closed'),seen=[p]); pv=b.prove([v],('truth',v))
    ok('A162 a charter verdict names its block by reference: the block is in its reach, and the proof',v is not None and not (b.m.reach[p]>>c)&1 and b.m.ids[c] in evs(pv) and acc(b.check(pv)))
    # A163: an act permitted is relative to the reach: after the commons moves, a later proof says no; the older stands
    g=genesis(J4,{'charter':C1,'main':C1,'acts':cert(1,C1)},more={'commons/acts':('commons',)}); b=Bk(g)
    p=b.propose(s1,[('act/pay-1',None,'pay 1')],X='acts'); b.say(s1,p,'approve'); v=b.verdict(s2,p); old=b.prove([v],('permits',p,s3))
    q=b.propose(s1,[('act/pay-2',None,'pay 2')],X='acts'); b.say(s1,q,'approve'); b.verdict(s2,q); lq=b.land(s3,q,X='acts'); new=b.prove([lq],('permits',p,s3))
    ok('A163 permitted from one reach, not from a later one; both proofs stand',acc(b.check(old)) and result(old)[0] and result(old)[1] is not None and acc(b.check(new)) and not result(new)[0])
    # A164: equivocation. A branch outside the reach changes nothing there; inside it, it can't be withheld
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1,('s3','s4'))})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); e0=b.say(s3,p,'approve'); v=b.verdict(s3,p)
    fk=b.after(s3,e0,'ruling',dict(target=p,say='approve'),b.all()); top=b.put(s1,'ruling',dict(target=p,say='note'))
    one=b.prove([v],('decision',p)); both=b.prove([top],('decision',p))
    ok('A164 a branch outside the reach changes nothing there; with both sides, the judge counts for nothing',fk is not None and result(one)[0][3][0] and not result(both)[0][3][0] and acc(b.check(one)) and acc(b.check(both)))
    ok('A164 the other side cannot be withheld',b.check(without(both,b.m.ids[fk]))==('refused','missing'))
    ok('A164 the judge stands where one side is known, and not where both are',result(b.prove([v],('standing',s3)))[0] and not result(b.prove([top],('standing',s3)))[0])
    ok('A164 an answer must name its line and version',b.check(put(one,5,('x',)+one[5][1:]))==('refused','differs') and b.check(put(one,5,one[5][:1]+(9,)+one[5][2:]))==('refused','differs'))
    # A165: two first reports name one proposal; the landed judgment is the lowest id's, whatever order events arrived in
    def two_reports(n):
        b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); b.propose(s2,[('n%d'%n,None,1)]); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v1=b.verdict(s2,p); keep=b.all()
        v2=b.verdict(s3,p); la=b.land(s0,p); lb=b.put(s1,'block',dict(b.m.E[la].body),seen=keep)
        return b,p,la,lb
    for n in range(40):
        b,p,la,lb=two_reports(n)
        if b.m.ids[la]>b.m.ids[lb]: break
    dec=b.prove([la,lb],('decision',p))
    ok('A165 several first reports name the proposal: the landed judgment is the lowest id\'s, not the first to arrive',b.m.ids[la]>b.m.ids[lb] and acc(b.check(dec)) and result(dec)[0][1]==b.m.ids[lb])
    # A166: a grant's standing in a reach
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); k=b.put(s1,'share',dict(acts=('rule',),may=False,max=None,at=None)); a=b.put(k,'ruling',dict(target=b.propose(s2,[('a',None,1)]),say='approve'))
    pre=b.prove([a],('standing',k)); u=b.put(s1,'unshare',dict(of=k,honor={k:a})); post=b.prove([u],('standing',k)); lv=b.prove([u],('level',a))
    ok('A166 a share stands until a cut in the reach; what it honored stays full',result(pre)[:2]==(True,('rule',)) and result(post)[:2]==(False,('rule',)) and result(lv)[0]==2 and all(acc(b.check(x)) for x in (pre,post,lv)))
    # A168: an event in another encoding of the same content, signed by its own key, is no event
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s2,p,'note'); b.say(s3,p,'note'); x=b.say(s1,p,'approve'); pr=b.prove([x],('decision',p))
    w,_=evs(pr)[b.m.ids[x]]; y=w[:5]+(tuple(reversed(w[5])),)+w[6:]; yi=model.eid(y); two=put(adding(without(pr,b.m.ids[x]),(y,model.sign('ks1',yi))),2,(yi,))
    b2=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p2=b2.propose(s1,[('a',None,1)]); v2=b2.verdict(s2,p2); w2,_=b2.m.wire[b2.m.ids[v2]]; z=w2[:6]+(dict(w2[6],at=0),)+w2[7:]; zi=model.eid(z)
    num=put(adding(without(b2.prove([v2],('level',v2)),b2.m.ids[v2]),(z,model.sign('ks2',zi))),2,(zi,))
    ok('A168 an event that is not the one encoding of its content is no event: seen out of order, a verdict\'s at a number',len(w[5])>1 and b.check(two)==('refused','not-an-event')
       and b2.check(num)==('refused','not-an-event'))
    # A167: a question about nothing in the reach is refused
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); x=b.say(s2,p,'note'); b.say(s1,p,'approve'); l=b.land(s0,p); pr=b.st(l,[l])
    ok('A167 a question about a block, a proposal or an event outside the reach is refused',b.check(put(pr,2,(b.m.ids[x],)))==('refused','extra')
       and b.check(put(b.prove([x],('level',x)),4,('level',b.m.ids[l])))==('refused','no-subject') and b.check(put(b.prove([x],('in',x)),4,('status','main',b.bid(l))))==('refused','no-subject'))
    # ---- draft 2: each break of round 1, and each rule a question of the second implementer changed
    orders=lambda P_,Q,**kw: {(c.check(Q),c.named) for c in [P.Checker(b.m.lid,rng=random.Random(k),**kw) for k in range(6)]}
    # A169: held is all or nothing for a decision. The version moves to 2; a lower block naming the proposal keeps only a
    # first report made under 2; a higher one, made under 1, names the same proposal. A checker with 1 alone must hold,
    # never pass over the lower block and accept the higher one's landing
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m
    sw=b.charter(s2,[('kernel',None,('kernel',2))],s3); k0=b.put(s0,'share',dict(acts=EVERY,may=False,max=None,at=None),seen=[]); p=b.propose(s1,[('a',None,1)],seen=[])
    lo1=b.land(k0,p,seen=[k0,p]); ap=b.put(s1,'ruling',dict(target=p,say='approve'),seen=[p]); mid=b.land(s0,None,change=[('a',1,None)],seen=[lo1])
    hi=b.land(s0,p,seen=[mid,ap]); lo2=b.put(s3,'block',dict(m.E[lo1].body),seen=[sw,ap,lo1]); un=b.put(s0,'unshare',dict(of=k0,honor={}))
    pr=b.prove([un],('decision',p)); ck1=P.Checker(m.lid,impl={1}); lie=None
    try: st_=P.seats_of(pr[1][0],P.ledger_id(*pr[1]),evs(pr)); m1,ix=ck1.rebuild(pr[1][0],pr[1][1],evs(pr),set(evs(pr)),st_); lie=put(pr,5,P.answer(m1,P.reach(m1,[ix[a] for a in pr[2]]),ck1.question(pr[4],ix,st_),P.ids_of(m1)))
    except P.Held: pass
    ok('A169 a decision whose lower block a checker can\'t judge: accepted by a full checker, landed by the lower block; held by one with version 1 alone',
       None not in (sw,lo1,hi,lo2,un) and acc(b.check(pr)) and result(pr)[0][1]==m.ids[lo2] and b.check(pr,impl={1})==('held',2) and b.check(pr,impl={2})==('held',1))
    ok('A169 what a version-1 checker would compute, landed by the higher block, is held by it and refused by a full one',lie is None or b.check(lie,impl={1})==('held',2) and b.check(lie)==('refused','differs'))
    # A170: a report naming another commons' proposal: unmatched, its proposal named and no judgment, never judged again
    g=genesis(J4,{'charter':C1,'main':cert(1,C1),'acts':C1},more={'commons/acts':('commons',)}); b=Bk(g); m=b.m
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); l=b.land(s0,p); q=b.propose(s1,[('x',None,1)],X='acts'); b.say(s1,q,'approve'); keep=b.all()
    b.charter(s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,C1)))],s3)
    r_=b.put(s0,'block',dict(commons='main',height=2,prev=m.valid[l][0],change=(('b',None,1),),root=model.root_of({'a':1,'b':1}),outside=None,proposal=q),seen=keep)
    own=b.st(r_,[r_]); cp=b.land(s2,None,change=[],X='charter'); fin=b.st(r_,[cp]); dec=b.prove([cp],('decision',p))
    ok('A170 a report naming another commons\' proposal: unmatched, naming it, with no judgment, at its pin too',r_ is not None and acc(b.check(own)) and acc(b.check(fin))
       and result(own)[:2]==(1,1) and result(own)[4]==((m.ids[r_],m.ids[q],None,None,None),) and result(fin)[:3]==(1,1,True) and result(fin)[4]==result(own)[4])
    ok('A170 a decision that reads that block is proved as usual',acc(b.check(dec)) and result(dec)[0][:3]==('landed',m.ids[l],True))
    b=Bk(g); m=b.m; b.charter(s2,[('kernel',None,('kernel',2))],s3); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); l=b.land(s0,p); q=b.propose(s1,[('x',None,1)],X='acts')
    r_=b.put(s0,'block',dict(commons='main',height=2,prev=m.valid[l][0],change=(('b',None,1),),root=model.root_of({'a':1,'b':1}),outside=None,proposal=q),seen=[q]+b.all())
    st=b.prove([r_],('status','main',m.valid[r_][0]))
    ok('A170 it needs no judgment: a checker lacking the version it was made under shows it unmatched',acc(b.check(st,impl={1})) and result(st)[:2]==(1,1) and b.check(st,impl={1})==b.check(st))
    # A171: a landed decision is final only when its landing's status is. In A149's world, from the report it landed,
    # provisionally; from the pin it was never carried out, and a claim that the first answer was final is refused
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.verdict(s2,p); keep=b.all()
    b.charter(s3,[('rule/main',b.ch().state['rule/main'],('rule',cert(2,C1)))],s3); l=b.land(s0,p,seen=keep)
    pre=b.prove([l],('decision',p)); cp=b.land(s2,None,change=[],X='charter'); post=b.prove([cp],('decision',p)); claim=restate(pre,(result(pre)[0][:2]+(True,)+result(pre)[0][3:],)+result(pre)[1:])
    ok('A171 landed from the report, provisional; from the pin, judged where it stands and closed; claimed final, refused',acc(b.check(pre)) and result(pre)[0][:3]==('landed',b.m.ids[l],False)
       and result(pre)[0][3][0] and acc(b.check(post)) and result(post)[0][:3]==('judged',None,False) and not result(post)[0][3][0] and b.check(claim)==('refused','differs'))
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p); cp=b.land(s2,None,change=[],X='charter')
    a=b.prove([cp],('decision',p)); b.put(s3,'block',dict(b.m.E[l].body,proposal=None),seen=[j for j in b.all() if not (b.m.reach[j]>>l)&1]); z=b.prove([b.say(s1,p,'note')],('decision',p))
    ok('A171 once its landing is pinned, a landed decision is final, and the same from any later reach',result(a)[0][:3]==('landed',b.m.ids[l],True) and result(z)==result(a))
    # A172: admission in any order. A held charter block and an unrelated non-event: not an event, whatever the claimed
    # time; two non-events: the lower id named; an event that cites a held block: held, unchecked
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p0=b.propose(s2,[('z',None,1)]); c=b.charter(s0,[('kernel',None,('kernel',2))],s1); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p); m=b.m
    pr=b.st(l,[l]); bads=[]
    for t in (0,10**6,3):
        x,_=raw(m,s3,'ruling',dict(target=p0,say='note'),[p0],seq=0,prev=None); x=x[:7]+(t,); bads.append((x,model.sign('kforger',model.eid(x))))
    one=[adding(put(pr,2,tuple(sorted(pr[2]+(model.eid(w[0]),)))),w) for w in bads[:2]]
    two=adding(put(pr,2,tuple(sorted(pr[2]+tuple(model.eid(w[0]) for w in bads[1:])))),*bads[1:])
    low=min(model.eid(w[0]) for w in bads[1:])
    y,_=raw(m,s2,'ruling',dict(target=p,say='note'),[c],seq=0,prev=None); cites=adding(put(pr,2,tuple(sorted(pr[2]+(model.eid(y),)))),(y,model.sign('kforger',model.eid(y))))
    ok('A172 a held block beside a non-event: not an event, whatever the claimed time or the order, for a checker lacking the version too',
       all(orders(P,Q,impl={2})=={(('refused','not-an-event'),Q[2][0] if Q[2][0]!=m.ids[l] else Q[2][1])} and orders(P,Q)==orders(P,Q,impl={2}) for Q in one))
    ok('A172 two non-events: the lower id is named, in every order',orders(P,two)=={(('refused','not-an-event'),low)})
    ok('A172 a non-event that cites only a held block is held, unchecked; a full checker refuses it',orders(P,cites,impl={2})=={(('held',1),None)} and b.check(cites)==('refused','not-an-event'))
    # A173: a body that doesn't read is no event, found when the bodies are read, before any reference is followed
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); a=b.say(s1,p,'approve'); m=b.m; pr=b.prove([a],('level',a))
    x,_=m.wire[m.ids[a]]; body=dict(x[6]); del body['target']; y=x[:6]+(body,)+x[7:]; yi=model.eid(y)
    bad=put(adding(without(pr,m.ids[a]),(y,model.sign('ks1',yi))),2,(yi,)); worse=without(bad,m.ids[p])
    ok('A173 a signed ruling with no target is not an event, even where a reference is missing too',b.check(bad)==('refused','not-an-event') and b.check(worse)==('refused','not-an-event'))
    # A174: a seat is no reference. A vouch must have its seat's block in its reach by its other references
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); nb=b.charter(s0,[('seat/n1',None,('seat','kn1',EVERY))],s1); n1=('seat',nb,'n1'); m=b.m
    v0=b.put(s2,'vouch',dict(seat=n1),seen=[]); v1=b.put(s2,'vouch',dict(seat=n1),seen=[nb]); pv=b.prove([v1],('level',v1))
    x,_=raw(m,s2,'vouch',dict(seat=n1),[],seq=0,prev=None); lone=put(put(bundle(m,[],('level',model.eid(x)),('',0,0,0,())),2,(model.eid(x),)),3,((x,model.sign('ks2',model.eid(x))),))
    both_=put(adding(lone,m.wire[m.ids[nb]]),2,tuple(sorted((model.eid(x),m.ids[nb]))))
    both_=adding(put(both_,3,()),*[m.wire[i] for i in model.closure(m.wire,[m.ids[nb]])],(x,model.sign('ks2',model.eid(x))))
    ok('A174 a vouch citing nothing is no event, in a proof too, also beside its seat\'s block; one citing the block is, and its proof holds it',v0 is None and v1 is not None and acc(b.check(pv)) and m.ids[nb] in evs(pv)
       and b.check(lone)==('refused','not-an-event') and b.check(both_)==('refused','not-an-event'))
    # A175: one proof per anchors, base and question; with another base, another proof
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p); c1=b.land(s2,None,change=[],X='charter'); c2=b.land(s2,None,change=[],X='charter')
    q_=('level',c2); full=b.prove([c2],q_); d1=b.prove([c2],q_,[c1]); d2=b.prove([c2],q_,[l]); ck=P.Checker(b.m.lid); ck.check(b.prove([c1],('level',c1)))
    ok('A175 the same anchors, base and question give the same bytes; each base its own proof, each accepted',b.prove([c2],q_)==full and b.prove([c2],q_,[c1])==d1 and len({repr(full),repr(d1),repr(d2)})==3
       and acc(ck.check(d1)) and acc(ck.check(d2)) and acc(b.check(full)))
    # A176: a proof with no base is read alone: what a checker holds changes no refusal of it
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); a=b.say(s1,p,'approve'); m=b.m
    ck=P.Checker(m.lid); ck.check(b.prove([a],('level',a))); headless=put(without(b.prove([a],('level',a)),m.ids[a]),2,(m.ids[a],)); short=without(b.prove([a],('level',a)),m.ids[p])
    ok('A176 a checker holding the anchor, or a missing event, refuses a proof with no base as one holding nothing does',ck.check(headless)==b.check(headless)==('refused','no-anchor') and ck.check(short)==b.check(short)==('refused','missing'))
    # A177: a verdict's truth shows the ruling it rests on. True only through a waiver: the waiver marks it, and it would
    # have been closed
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('all',C1,('met',)))},[T])); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); w=b.say(s0,p,'waive',ob=model.oid(T)); v=b.verdict(s2,p)
    pt=b.prove([v],('truth',v)); res=result(pt); nomark=restate(pt,(res[0],res[1][:2]+((),)+res[1][3:])) if res[1] else pt
    ok('A177 a verdict true through a waiver: true, open, closed bare, marked by the waiver; without the mark, refused',acc(b.check(pt)) and res[0] is True and res[1] is not None
       and res[1][:3]==(True,False,(b.m.ids[w],)) and b.check(nomark)==('refused','differs'))
    # A178: the order of refusals: a question out of form before another ledger, too many events before their order,
    # extra before missing
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); x=b.say(s2,p,'note'); a=b.say(s1,p,'approve'); pr=b.prove([x],('level',x)); m=b.m
    ws=list(pr[3]); ws[0],ws[1]=ws[1],ws[0]; y=b.say(s3,p,'note'); ck=P.Checker(m.lid); ck.check(pr); d=b.prove([a],('level',a),[p]); both=adding(without(d,m.ids[x]),m.wire[m.ids[y]])
    ok('A178 refusals in their order: malformed before other-ledger, too-large before not-canonical, extra before missing',P.Checker('x').check(put(pr,4,('level',)))==('refused','malformed')
       and b.check(put(pr,3,tuple(ws)),limit=1)==('refused','too-large') and ck.check(both)==('refused','extra') and ck.check(without(d,m.ids[x]))==('refused','missing'))
    # A179: roots on the wire name events by id. A charter block ending a seat honors an event in an ended/ entry; its
    # proof is accepted, with the same answer, in every order of admission
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s2,p,'note'); e=b.put(s1,'ruling',dict(target=p,say='approve'),seen=[p]); b.say(s3,p,'note')
    c=b.propose(s0,[('ended/s1',None,('ended',s1,((s1,e),))),('root/s1',('root',),None),('seat/s1',b.ch().state['seat/s1'],None)],X='charter'); b.say(s0,c,'approve'); cb=b.land(s0,c,X='charter')
    pe=b.prove([cb],('level',e)); ost=orders(P,pe)
    c2=b.propose(s0,[('note',None,('note',1))],X='charter'); ev=b.evidence(s2,T,'pass',c2,[(None,'ended/','ended0','full')]); pv=b.prove([ev],('level',ev))
    ok('A179 a charter holding an ended/ entry, and evidence whose slice reads it: accepted in every order, with one answer',cb is not None and ost=={(('accepted',pe[5]),None)} and result(pe)[0]==2
       and ev is not None and orders(P,pv)=={(('accepted',pv[5]),None)})
    # ---- draft 3
    # A186: a waiver lands p1 and its standing obligation closes p2. Bare, the block below is unmatched, so p2 is open
    # bare: the decision and the status show the waiver, and the obligation binds p2 only with rulings
    O_=model.ob('main','b','c',kinds=('review',),standing=True); oi=model.oid(O_); D_=model.STATE.index
    b=Bk(genesis(J4,{'charter':C1,'main':('all',C1,('met',))},[T])); m=b.m
    p1=b.propose(s1,[('a',None,1)],obliges=(O_,)); b.say(s1,p1,'approve'); b.evidence(s3,T,'pass',p1,[]); w=b.say(s0,p1,'waive',ob=oi); l1=b.land(s0,p1)
    p2=b.propose(s2,[('b',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,T,'pass',p2,[]); x=b.say(s3,p2,'note')
    dec=b.prove([x],('decision',p2)); J_=result(dec)[0][3]; ob_=[o for o in J_[3] if o[0]==oi]; l2=b.land(s0,p2); st=b.st(l2,[l2]); r_=result(st)
    lie=restate(dec,(result(dec)[0][:3]+((J_[0],J_[0],())+J_[3:],),)+result(dec)[1:])
    ok('A186 a waiver below decides a later proposal: closed, open bare, its mark the waiver, the obligation on it only with rulings',acc(b.check(dec)) and result(dec)[0][0]=='judged'
       and J_[:3]==(False,True,(m.ids[w],)) and ob_==[(oi,D_('unmet'),None,(m.ids[w],))] and b.check(lie)==('refused','differs'))
    ok('A186 its block: unmatched, matched bare, marked by the waiver',acc(b.check(st)) and r_[:2]==(1,0) and r_[5]==(m.ids[w],))
    # A187: a proposal's ended/ content names a seat whose block its reach doesn't hold: the seat is a value
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m; start=b.all()
    nb=b.charter(s0,[('seat/n1',None,('seat','kn1',EVERY))],s1); n1=('seat',nb,'n1')
    e=b.put(s2,'ruling',dict(target=b.propose(s2,[('a',None,1)],seen=start),say='note'),seen=start)
    q=b.propose(s3,[('ended/n1',None,('ended',n1,((s2,e),)))],X='charter',seen=start+[e]); pq=b.prove([q],('level',q))
    ok('A187 a seat named only in a proposal\'s content, its block outside the reach: accepted, the block not in the proof',q is not None and acc(b.check(pq)) and m.ids[nb] not in evs(pq) and orders(P,pq)=={(('accepted',pq[5]),None)})
    # A188: a change whose names don't rise isn't an event, so two reports of one block can't carry its change in two orders
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m; k=b.put(s3,'share',dict(acts=EVERY,may=False,max=None,at=None),seen=[])
    p=b.propose(s1,[('a',None,1),('b',None,1)],seen=[]); ap=b.say(s1,p,'approve'); r1=b.land(s0,p,seen=[p,ap]); pr=b.st(r1,[r1])
    y,_=raw(m,k,'block',dict(m.E[r1].body,change=(('b',None,1),('a',None,1)),proposal=None),[k,p,ap]); yi=model.eid(y)
    Q=adding(put(pr,2,tuple(sorted(pr[2]+(yi,)))),(y,model.sign(model.key_of(m.entries,m.wire,y[2],model.seats_of(m.gen,m.lid,m.wire)),yi)))
    ok('A188 a report whose change\'s names don\'t rise is not an event, in every order, found when bodies are read',acc(b.check(pr)) and orders(P,Q)=={(('refused','not-an-event'),yi)}
       and b.check(without(Q,m.ids[k]))==('refused','not-an-event'))
    # A189: a charter block under a version the checker lacks is held only if it fails for want of that alone
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); b.charter(s0,[('kernel',None,('kernel',2))],s1); m=b.m
    q=b.propose(s1,[('note',None,('note',1))],X='charter'); a=b.say(s1,q,'approve'); ch=b.ch(); chg=m.E[q].body['change']; good_root=model.root_of(model.V.apply(ch.state,chg))
    def cb(**kw): return raw(m,s0,'block',dict(dict(commons='charter',prev=ch.at,change=chg,root=good_root,proposal=q,pins=dict(ch.pins)),**kw),b.all())
    base=b.prove([a],('in',a)); outs={}
    for name,kw in (('right',{}),('root',dict(root='0'*16)),('pins',dict(pins={})),('prev',dict(prev=G))):
        w_=cb(**kw); P_=put(adding(put(base,2,(model.eid(w_[0]),)),w_),4,('in',model.eid(w_[0]))); outs[name]=(b.check(P_)[0:2],b.check(P_,impl={1}))
    ok('A189 a charter block with a wrong root, no pins or another prev: not an event to a checker lacking the version too; right but for it, held',
       outs['right'][1]==('held',2) and all(outs[k][0]==('refused','not-an-event') and outs[k][1]==('refused','not-an-event') for k in ('root','pins','prev')))
    # A190: which event a refusal names can depend on the checker's versions: what cites a held block is held, unchecked
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p0=b.propose(s2,[('z',None,1)]); c=b.charter(s0,[('kernel',None,('kernel',2))],s1)
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p); m=b.m; pr=b.st(l,[l])
    def forged(target,seen,t):
        x_,_=raw(m,s3,'ruling',dict(target=target,say='note'),seen,seq=0,prev=None); x_=x_[:7]+(t,); return (x_,model.sign('kforger',model.eid(x_)))
    y=forged(p,[c],0); z=next(z_ for z_ in (forged(p0,[p0],t) for t in range(1,500)) if model.eid(z_[0])>model.eid(y[0])); yi,zi=model.eid(y[0]),model.eid(z[0])
    Q=adding(put(pr,2,tuple(sorted(pr[2]+(yi,zi)))),y,z)
    ok('A190 a forged event citing only a held block is named by a full checker; one lacking the version names the next, in every order',
       orders(P,Q)=={(('refused','not-an-event'),yi)} and orders(P,Q,impl={2})=={(('refused','not-an-event'),zi)})
    # A191: every id a proof's envelope and question name is a digest, read at step 1
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); x=b.say(s2,p,'note'); a=b.say(s1,p,'approve'); l=b.land(s0,p); m=b.m
    pr=b.prove([x],('level',x)); d=b.prove([a],('level',a),[p]); sp=b.st(l,[l]); junk='a'*5
    bads=[put(pr,2,(junk,)),put(pr,4,('level',junk)),put(pr,4,('in',junk)),put(d,6,(junk,)),put(sp,4,('status','main',junk)),put(pr,4,('standing',('seat',junk,'s1')))]
    ok('A191 an anchor, a base entry or any id a question names that isn\'t a digest, a status\'s block id included: malformed',all(b.check(Q)==('refused','malformed') for Q in bads) and acc(b.check(sp)))
    # A192: the ledger id is no reference: a charter verdict before any charter change names it as its at
    b=Bk(genesis(J4,{'charter':cert(1,C1),'main':C1})); q=b.propose(s1,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); v=b.verdict(s2,q); pv=b.prove([v],('truth',v))
    ok('A192 a charter verdict whose at is the ledger id: accepted, nothing missing',v is not None and b.m.E[v].body['at']==G and acc(b.check(pv)) and result(pv)[0] is True)
    # A193: standing's capabilities in the order the grant lists them
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); k=b.put(s1,'share',dict(acts=('rule','order','propose'),may=False,max=None,at=None)); m=b.m
    pk=b.prove([k],('standing',k)); ps=b.prove([k],('standing',s1)); srt=restate(pk,(True,tuple(sorted(result(pk)[1])),result(pk)[2]))
    ok('A193 a share\'s and a seat\'s capabilities come as they list them; sorted, refused',acc(b.check(pk)) and result(pk)[:2]==(True,('rule','order','propose')) and result(ps)[:2]==(True,tuple(EVERY))
       and acc(b.check(ps)) and b.check(srt)==('refused','differs'))
    # A194: keeping events: a copy the checker holds stays as it was, and a proof with no base is read alone
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); a=b.say(s1,p,'approve'); m=b.m; ck=P.Checker(m.lid); first=b.prove([p],('level',p)); ck.check(first)
    held=ck.store[m.ids[p]]; pr=b.prove([a],('level',a)); badsig=put(pr,3,tuple((w_[0],'0'*16) if model.eid(w_[0])==m.ids[p] else w_ for w_ in pr[3]))
    o1=ck.check(badsig); kept=ck.store[m.ids[p]] is held; o2=ck.check(pr)
    ok('A194 a proof with no base carrying a held event with a bad signature is refused; the held copy stays, and after an accepted proof too',o1==('refused','not-an-event') and kept and acc(o2) and ck.store[m.ids[p]] is held)
    # A195: an act on the charter is [false, null, false], and needs the version in force like every act
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); b.charter(s0,[('kernel',None,('kernel',2))],s1); q=b.propose(s1,[('note',None,('note',1))],X='charter'); b.say(s1,q,'approve'); pq=b.prove([b.all()[-1]],('permits',q,s3))
    ok('A195 an act on the charter: not permitted either way, no judgment; held by a checker lacking the version in force',acc(b.check(pq)) and result(pq)==(False,None,False) and b.check(pq,impl={1})==('held',2))
    # A196: on another commons, content under an ended/ name is a digest on the wire: it names nothing
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m; p=b.propose(s1,[('a',None,1)]); e=b.say(s2,p,'note'); start=[p]
    q=b.propose(s3,[('ended/x',None,('ended',s2,((s2,e),)))],seen=start); pq=b.prove([q],('level',q))
    ok('A196 an ended/ entry on another commons is content: no reference, and the event it seems to name is not in the proof',q is not None and not (m.reach[q]>>e)&1 and acc(b.check(pq)) and m.ids[e] not in evs(pq))
    # A197: a truth judgment has nobody apart and an empty certificate: the verdict's signer's approval counts in it
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); p=b.propose(s1,[('a',None,1)]); b.say(s2,p,'approve'); v=b.verdict(s2,p); pv=b.prove([v],('truth',v)); r_=result(pv)
    ok('A197 a verdict\'s judged decision: its signer apart from nothing, its certificate empty',acc(b.check(pv)) and r_[0] is True and r_[1][0] is True and r_[1][4:]==((),()))
    # ---- draft 4
    ob,oid=model.ob,model.oid
    blind=lambda b,xs: [j for j in b.all() if not any((b.m.reach[j]>>x)&1 for x in xs)]
    # A208: a landing matched at its pin only through a set-aside the left-out change held: the decision shows it, both ways
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('all',C1,('met',)))},[T])); m=b.m; ev=b.put(s3,'share',dict(acts=('evidence/test',),may=False,max=None,at=None))
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s1,T,'pass',p,[(None,'',None,'full')]); b.verdict(s2,p); keep=b.all(); l=b.land(s0,p,seen=keep)
    f=b.evidence(ev,T,'fail',p,[(None,'',None,'full')],base=G,seen=blind(b,[l])); x=b.put(s1,'ruling',dict(target=f,say='set-aside'),seen=blind(b,[l]))
    sn=blind(b,[l]); q=b.propose(s3,[('note',None,('note',1))],X='charter',seen=sn); a=b.put(s3,'ruling',dict(target=q,say='approve'),seen=sn+[q]); b.land(s3,q,X='charter',seen=sn+[q,a])
    pin=b.land(s2,None,change=[],X='charter'); st=b.st(l,[pin]); dec=b.prove([pin],('decision',p)); d=result(dec); lie=restate(dec,(d[0],d[0],()))
    ok('A208 a landing its block shows only through a set-aside: landed and final with rulings, bare never carried out, and the set-aside named',acc(b.check(st)) and result(st)[:3]==(0,1,True) and m.ids[x] in result(st)[5]
       and acc(b.check(dec)) and d[0][:3]==('landed',m.ids[l],True) and d[1][0]=='judged' and m.ids[x] in d[2] and b.check(lie)==('refused','differs'))
    # A209: carried out bare and not with rulings: the bare side lands, and keeps its landing's judgment
    Q2=ob('main','',None,kinds=('review',),standing=True,q='all')
    b=Bk(genesis(J4,{'charter':C1,'main':('all',C1,('met',))},[T])); m=b.m; p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); P_=b.evidence(s3,T,'pass',p,[]); S_=b.say(s0,P_,'set-aside'); l=b.land(s0,p)
    q=b.propose(s2,[('b',None,1)],obliges=(Q2,)); b.say(s1,q,'approve'); P2=b.evidence(s3,T,'pass',q,[]); b.evidence(s2,Q2,'pass',q,[]); b.say(s0,P2,'set-aside'); b.land(s0,q); x=b.say(s3,p,'note')
    dec=b.prove([x],('decision',p)); d=result(dec)
    ok('A209 a landing only bare: where it stands with rulings, landed bare by its report with that report\'s judgment, the set-aside named',acc(b.check(dec)) and d[0][0]=='judged' and d[1][:2]==('landed',m.ids[l])
       and oid(Q2) not in [o[0] for o in d[1][3][3]] and m.ids[S_] in d[2])
    # A210: a charter change in force only through a waiver: every proof on the line names it, and shows the bare line
    RV=ob('charter','',None,kinds=('review',)); RC=('all',C1,('met',)); C2=('count','approve',ALL,2,())
    b=Bk(genesis(J4,{'charter':RC,'main':C2},[RV])); m=b.m; c=b.propose(s0,[('rule/main',b.ch().state['rule/main'],('rule',C1))],X='charter'); b.say(s1,c,'approve'); w=b.say(s2,c,'waive',ob=oid(RV)); cb=b.land(s0,c,X='charter')
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); x=b.say(s3,p,'note'); dec=b.prove([x],('decision',p)); lv=b.prove([x],('level',x)); d=result(dec); quiet=put(dec,5,dec[5][:4]+((),))
    ok('A210 a charter change in force only through a waiver: open, closed bare, the waiver named, in the line\'s marks of every proof on the line',cb is not None and acc(b.check(dec)) and dec[5][4]==(m.ids[w],) and lv[5][4]==(m.ids[w],)
       and d[0][3][:3]==(True,False,(m.ids[w],)) and b.check(quiet)==('refused','differs'))
    b=Bk(genesis(J4,{'charter':RC,'main':C2},[RV])); m=b.m; c=b.propose(s0,[('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))],X='charter'); b.say(s1,c,'approve'); w=b.say(s2,c,'waive',ob=oid(RV)); cb=b.land(s0,c,X='charter')
    p=b.propose(s1,[('a',None,1)]); a4=b.say(('seat',cb,'s4'),p,'approve'); lv=b.prove([a4],('level',a4)); sd=b.prove([a4],('standing',('seat',cb,'s4'))); lie=restate(lv,(2,2))
    ok('A210 a seat set only through a waiver: its approval full, none bare, and it stands only with rulings; a level claimed full bare is refused',cb is not None and acc(b.check(lv)) and result(lv)==(2,0)
       and result(sd)[0] and not result(sd)[2] and lv[5][4]==(m.ids[w],) and b.check(lie)==('refused','differs'))
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,C1)},[RV])); m=b.m; c=b.propose(s0,[('kernel',None,('kernel',2))],X='charter'); b.say(s1,c,'approve'); w=b.say(s2,c,'waive',ob=oid(RV)); cb=b.land(s0,c,X='charter')
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.verdict(s2,p); x=b.say(s3,p,'note'); dec=b.prove([x],('decision',p)); d=result(dec)
    ok('A211 a kernel version in force only through a waiver: the answer names version 2, and 1 bare, a verdict under 2 unknown bare so the decision too; a checker lacking 1 holds at admission, one lacking 2 at the answer',cb is not None and acc(b.check(dec))
       and dec[5][1]==2 and dec[5][3]==1 and d[0][3][:2]==(True,None) and m.ids[w] in d[0][3][2] and b.check(dec,impl={2})==('held',1) and b.check(dec,impl={1})==('held',2))
    # A212: a seat is one digest on the wire: an event under a seat whose block is in nothing the proof holds is missing
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m; nb=b.charter(s0,[('seat/n1',None,('seat','kn1',EVERY))],s1); n1=('seat',nb,'n1'); p0=b.propose(s1,[('a',None,1)],seen=[])
    xw=raw(m,n1,'ruling',dict(target=p0,say='note'),[p0],seq=0,prev=None); xi=model.eid(xw[0]); pool={model.eid(w_[0]):w_ for w_ in [m.wire[m.ids[p0]]]}; pool[xi]=xw
    lone={0:1,1:(dict(m.gen),tuple(m.kernels)),2:(xi,),3:tuple(pool[i] for i in sorted(pool)),4:('in',xi),5:(m.lid,1,True,1,())}
    good=b.put(n1,'ruling',dict(target=p0,say='note')); pg=b.prove([good],('level',good))
    ok('A212 a seat whose block nothing in the proof holds is a missing reference; with its block in the reach, an event',b.check(lone)==('refused','missing') and model.is_digest(xw[0][2]) and acc(b.check(pg)) and m.ids[nb] in evs(pg))
    # A213: a block's outside id is bytes, not an id: a git commit's forty hex digits read as they are
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m; p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); c_=m.chain(b.R(),'main',b.ch())[0]
    l=b.put(s0,'block',dict(commons='main',height=len(c_),prev=c_[-1],change=m.E[p].body['change'],root=model.root_of(model.J.apply({},m.E[p].body['change'])),outside='ab'*20,proposal=p)); st=b.st(l,[l])
    ok('A213 a report whose outside id is a forty-digit git hash: an event, and matched',l is not None and acc(b.check(st)) and result(st)[0]==0 and not model.is_digest('ab'*20))
    # A214: a charter block right but for a version the checker lacks, whose charter names an event, is held, not refused
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m; p=b.propose(s1,[('a',None,1)]); e=b.put(s1,'ruling',dict(target=p,say='approve'),seen=[p])
    c=b.propose(s0,[('ended/s1',None,('ended',s1,((s1,e),))),('root/s1',('root',),None),('seat/s1',b.ch().state['seat/s1'],None)],X='charter'); b.say(s0,c,'approve'); cb=b.land(s0,c,X='charter'); pr=b.prove([cb],('level',e))
    ok('A214 a charter holding an ended/ entry, under a version the checker lacks: held, in every order; a full checker accepts',cb is not None and acc(b.check(pr)) and orders(P,pr,impl={2})=={(('held',1),None)})
    # ---- draft 5
    def via(b,change,u=s0,approvers=(s1,)):
        q=b.propose(u,change,X='charter')
        for a_ in approvers: b.say(a_,q,'approve')
        w=b.say(s2,q,'waive',ob=oid(RV)); return b.land(u,q,X='charter'),w
    # A218: held both ways. A block unmatched with rulings through a closing set-aside, so the walk with rulings passes it;
    # bare it is matched, and its first report there was made under version 2. A checker lacking 2 holds
    b=Bk(genesis(J4,{'charter':C1,'main':('all',C1,('met',))},[T])); m=b.m
    p=b.propose(s1,[('a',None,1)],seen=[]); k=b.put(s2,'share',dict(acts=EVERY,may=False,max=None,at=None),seen=[]); j0=b.land(k,p,seen=[p,k])
    a=b.put(s1,'ruling',dict(target=p,say='approve'),seen=[p]); P_=b.evidence(s3,T,'pass',p,[],base=G,seen=[p])
    kp=b.propose(s3,[('kernel',None,('kernel',2))],X='charter',seen=[P_]); akp=b.put(s3,'ruling',dict(target=kp,say='approve'),seen=[kp]); c1=b.land(s3,kp,X='charter',seen=[kp,akp])
    r=b.propose(s1,[('a',1,None)],seen=[a,j0]); ar=b.put(s1,'ruling',dict(target=r,say='approve'),seen=[r]); Pr=b.evidence(s2,T,'pass',r,[],base=j0,seen=[r,j0]); jr=b.land(s0,r,seen=[j0,r,ar,Pr])
    j2=b.land(s0,p,seen=[jr,p,a,P_]); x=b.put(s1,'ruling',dict(target=P_,say='set-aside'),seen=[P_,ar]); j1=b.put(s1,'block',dict(m.E[j0].body),seen=[x,ar,j0])
    b.put(s2,'unshare',dict(of=k,honor={}),seen=[Pr]); j3=b.put(s3,'block',dict(m.E[j0].body),seen=[c1,p,a]); z=b.say(s0,p,'note')
    dec=b.prove([z],('decision',p)); d=result(dec); forged=restate(dec,(d[0],d[0],()))
    ok('A218 a decision needs each version both ways: bare, a block the walk with rulings passes is matched under version 2, so a checker lacking 2 holds the honest proof and a forged one',
       None not in (j0,c1,j1,j3) and acc(b.check(dec)) and d[0][1]==m.ids[j2] and d[1][1]==m.ids[j3] and b.check(dec,impl={1})==('held',2) and b.check(forged)==('refused','differs') and b.check(forged,impl={1})==('held',2))
    NR={'s%d'%i:EVERY+('narrow/review',) for i in range(4)}
    b=Bk(genesis(NR,{'charter':RC,'main':('all',C1,('met',))},[RV,T])); m=b.m; c0,w=via(b,[('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))]); s4=('seat',c0,'s4')
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s3,T,'pass',p,[],base=G); jp=b.land(s4,p); pre=[j for j in b.all() if j!=jp]
    kp=b.propose(s3,[('kernel',None,('kernel',2))],X='charter',seen=pre); ak=b.put(s3,'ruling',dict(target=kp,say='approve'),seen=pre+[kp])
    ev=b.evidence(s2,RV,'pass',kp,[(None,'kernel','kernel\0','full')],seen=pre+[kp]); c1=b.land(s3,kp,X='charter',seen=pre+[kp,ak,ev]); j3=b.put(s0,'block',dict(m.E[jp].body)); z=b.say(s0,p,'note')
    st=b.prove([z],('status','main',m.valid[jp][0]))
    ok('A218 a status needs each version both ways: a first report only bare, made under version 2, holds a checker lacking 2',None not in (c0,jp,c1,j3) and acc(b.check(st)) and b.check(st,impl={1})==('held',2)
       and b.check(b.prove([z],('decision',p)),impl={1})==('held',2))
    # A218: the bare walk reaches a block the walk with rulings never does: b1 lands p only through a waiver; bare, p lands
    # at H, whose first reports were made under 2 and 1; b3 above lands p again, and in its own reach a dropped report of H
    # sinks H, so b3 is matched bare. A checker lacking 2 that walked only the chain with rulings would pass over H bare
    Oo=ob('main','',None,('review',),q='o')
    b=Bk(genesis(J4,{'charter':C1,'main':('all',C1,('met',))},[T])); m=b.m
    p=b.propose(s1,[('a',None,1)],obliges=(Oo,)); b.say(s1,p,'approve'); b.evidence(s3,T,'pass',p,[],base=G); b.say(s0,p,'waive',ob=oid(Oo)); l1=b.land(s0,p)
    r=b.propose(s1,[('a',1,None)]); b.say(s1,r,'approve'); b.evidence(s3,T,'pass',r,[]); lr=b.land(s0,r)
    k=b.put(s2,'share',dict(acts=EVERY,may=False,max=None,at=None)); j0=b.land(k,p); nj=lambda: [j for j in b.all() if j!=j0]
    b.evidence(s3,Oo,'pass',p,[],base=G,seen=nj()); pre=nj(); kq=b.propose(s0,[('kernel',None,('kernel',2))],X='charter',seen=pre); ka=b.put(s0,'ruling',dict(target=kq,say='approve'),seen=pre+[kq])
    c1=b.land(s0,kq,X='charter',seen=pre+[kq,ka]); j2a=b.put(s0,'block',dict(m.E[j0].body),seen=nj()); j2b=b.put(s1,'block',dict(m.E[j0].body),seen=pre); q_=pre+[j0,j2b]
    r2=b.propose(s1,[('a',1,None)],seen=q_); a2=b.put(s1,'ruling',dict(target=r2,say='approve'),seen=q_+[r2]); t2=b.evidence(s1,T,'pass',r2,[],base=j2b,seen=q_+[r2,a2])
    lr2=b.put(s1,'block',dict(commons='main',height=4,prev=m.valid[j2b][0],change=m.E[r2].body['change'],root=m.E[lr].body['root'],outside=None,proposal=r2),seen=q_+[r2,a2,t2])
    j3=b.put(s1,'block',dict(commons='main',height=5,prev=m.valid[lr2][0],change=m.E[p].body['change'],root=m.E[j0].body['root'],outside=None,proposal=p),seen=q_+[r2,a2,t2,lr2])
    b.put(s2,'unshare',dict(of=k,honor={}),seen=nj()); z=b.say(s3,p,'note'); dec=b.prove([z],('decision',p)); d=result(dec)
    ok('A218 the bare walk passes a block the walk with rulings never reaches: landed with rulings at b1, bare at a block with a first report under 2, so a checker lacking 2 holds rather than find the landing above it',
       None not in (l1,c1,j2a,j2b,lr2,j3) and acc(b.check(dec)) and d[0][1]==m.ids[l1] and d[1][1]==min(m.ids[j2a],m.ids[j2b]) and b.check(dec,impl={1})==('held',2)
       and b.check(restate(dec,(d[0],('landed',m.ids[j3])+d[1][2:],d[2])),impl={1})==('held',2))
    # A219: an act's answer is bare too: permitted with rulings, its judgment, and permitted bare, on the bare line
    b=Bk(genesis(J4,{'charter':RC,'main':C1},[RV])); m=b.m; cb,w=via(b,[('root/s3',('root',),None),('seat/s3',b.ch().state['seat/s3'],None)])
    p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); x=b.say(s1,p,'note'); pa=b.prove([x],('permits',p,s3))
    b2=Bk(genesis(J4,{'charter':RC,'main':C1},[RV])); cb2,w2=via(b2,[('root/s4',None,('root',)),('seat/s4',None,('seat','ks4',EVERY))]); s4=('seat',cb2,'s4')
    p2=b2.propose(s1,[('a',None,1)]); b2.say(s1,p2,'approve'); x2=b2.say(s1,p2,'note'); pb=b2.prove([x2],('permits',p2,s4)); lie=restate(pb,result(pb)[:2]+(True,))
    ok('A219 an act bare: a seat removed only through a waiver may act bare and not with rulings; one set only through a waiver, the reverse; and the line\'s marks name the waiver',None not in (cb,cb2)
       and acc(b.check(pa)) and result(pa)==(False,None,True) and pa[5][4]==(m.ids[w],) and acc(b2.check(pb)) and result(pb)[0] is True and result(pb)[2] is False and b2.check(lie)==('refused','differs'))
    # A221: a side judged where it stands is judged there both ways: its half with rulings doesn't see the landing
    b=Bk(genesis(J4,{'charter':RC,'main':C2},[RV])); m=b.m; c=b.propose(s0,[('rule/main',b.ch().state['rule/main'],('rule',C1))],X='charter'); b.say(s1,c,'approve'); w=b.say(s2,c,'waive',ob=oid(RV))
    cb=b.land(s0,c,X='charter'); x=b.say(s3,c,'note'); dec=b.prove([x],('decision',c)); d=result(dec)
    ok('A221 landed with rulings, where it stands bare: that side\'s judgment is made where it stands, both halves, its change already applied with rulings, so no state that way',cb is not None and acc(b.check(dec))
       and d[0][:2]==('landed',m.ids[cb]) and d[1][0]=='judged' and dict((o[0],o[1:3]) for o in d[1][3][3]).get(oid(RV))==(None,0) and d[1][3][:2]==(False,False) and m.ids[w] in d[2])
    # A223: a decision on another commons whose sides differ names the line's marks too, wherever the line differs bare:
    # here the landing came before the charter change the waiver made
    b=Bk(genesis(J4,{'charter':RC,'main':('all',C1,('met',))},[RV,T])); m=b.m; p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s3,T,'pass',p,[])
    f=b.evidence(s2,T,'fail',p,[]); xs=b.say(s0,f,'set-aside'); l=b.land(s0,p); cb,w=via(b,[('note',None,('note',1))]); z=b.say(s3,p,'note')
    dec=b.prove([z],('decision',p)); d=result(dec); st=b.st(l,[z])
    ok('A223 a main proposal landed only through a set-aside, then a charter change only through a waiver: its decision names the set-aside and the line\'s waiver, its status only the set-aside',None not in (cb,l) and acc(b.check(dec))
       and d[0][:2]==('landed',m.ids[l]) and d[1][0]=='judged' and {m.ids[xs],m.ids[w]}<=set(d[2]) and acc(b.check(st)) and m.ids[w] not in result(st)[5] and st[5][4]==(m.ids[w],))
    # A225: a seat resolves from the event's own reach: a charter proposal's ended/ content naming a seat whose block it
    # doesn't reach is a value, whether or not the checker holds that block
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m; start=b.all(); nb=b.charter(s0,[('seat/n1',None,('seat','kn1',EVERY))],s1); n1=('seat',nb,'n1')
    e=b.put(s2,'ruling',dict(target=b.propose(s2,[('a',None,1)],seen=start),say='note'),seen=start); q=b.propose(s3,[('ended/n1',None,('ended',n1,((s2,e),)))],X='charter',seen=start+[e])
    ck=P.Checker(m.lid); o1=ck.check(b.prove([nb],('level',nb))); o2=ck.check(b.prove([q],('level',q),(nb,)))
    ok('A225 a delta against a seat\'s block: an ended/ content naming that seat, from a proposal that doesn\'t reach it, is a value, and the proposal an event, as in its full proof',q is not None
       and acc(b.check(b.prove([q],('level',q)))) and acc(o1) and acc(o2))
    # ---- draft 6: what the record can't say is unknown in the answer, and the ruling is named
    def honest(b,change,sl=()):
        q=b.propose(s1,change(b.ch().state),X='charter'); b.say(s1,q,'approve'); b.evidence(s3,RV,'pass',q,list(sl)); return q,b.land(s0,q,X='charter')
    b=Bk(genesis(J4,{'charter':RC,'main':C2},[RV,T])); m=b.m; c=b.propose(s0,[('note',None,('note',1))],X='charter'); b.say(s1,c,'approve'); w=b.say(s2,c,'waive',ob=oid(RV)); cb=b.land(s0,c,X='charter')
    p0=b.propose(s1,[('x',None,1)]); b.say(s1,p0,'approve'); b.say(s2,p0,'approve'); b.evidence(s3,T,'pass',p0,[]); l0=b.land(s0,p0); pin=b.land(s2,None,change=[],X='charter'); st0=b.st(l0,[pin])
    q2,c2=honest(b,lambda st: [('rule/main',st['rule/main'],('rule',C1))]); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); b.evidence(s3,T,'pass',p,[]); x=b.say(s3,p,'note')
    dec=b.prove([x],('decision',p)); lv=b.prove([x],('level',x)); d=result(dec); st1=b.st(l0,[x]); dl=b.prove([x],('decision',p0)); sd=b.prove([x],('standing',s1)); pm=b.prove([x],('permits',p,s0))
    claim=restate(dec,(d[0][:3]+((d[0][3][0],True)+d[0][3][2:],),)+d[1:]); claimv=put(dec,5,dec[5][:3]+(1,)+dec[5][4:])
    ok('A241 after a change whose review read what a waiver let in: the decision is open, its bare result null, the version bare null, the waiver named in its mark and the line\'s marks; claiming it known is refused',
       None not in (cb,c2) and acc(b.check(dec)) and d[0][3][:2]==(True,None) and m.ids[w] in d[0][3][2] and dec[5][3] is None and dec[5][4]==(m.ids[w],) and [o[1:3] for o in d[0][3][3]]==[(1,5)]
       and b.check(claim)==('refused','differs') and b.check(claimv)==('refused','differs'))
    ok('A242 on that line every bare level, standing and act is null, and named',acc(b.check(lv)) and result(lv)==(2,None) and lv[5][3] is None and lv[5][4]==(m.ids[w],)
       and acc(b.check(sd)) and result(sd)[0] and result(sd)[2] is None and acc(b.check(pm)) and result(pm)[0] and result(pm)[2] is None)
    ok('A243 a status final before the line became unknown keeps its bare status, the same from its pin as from later; and a landing so fixed keeps its bare side',
       acc(b.check(st0)) and acc(b.check(st1)) and result(st0)[:3]==(0,0,True) and result(st1)==result(st0) and acc(b.check(dl)) and result(dl)[0][:2]==('landed',m.ids[l0]) and result(dl)[1]==result(dl)[0])
    p2=b.propose(s1,[('y',None,1)]); b.say(s1,p2,'approve'); b.evidence(s3,T,'pass',p2,[]); l2=b.land(s0,p2); y=b.say(s3,p2,'note'); dl2=b.prove([y],('decision',p2)); st2=b.st(l2,[y])
    ok('A244 a landing after the line became unknown: landed with rulings, its bare side null and its status\'s bare status null, the waiver named',acc(b.check(dl2)) and result(dl2)[0][:2]==('landed',m.ids[l2])
       and result(dl2)[1] is None and m.ids[w] in result(dl2)[2] and acc(b.check(st2)) and result(st2)[1] is None)
    # ---- draft 7: unknown is exact, so every checker gives one answer
    # A258: Q70: on an unknown line a decision with no landing fixed before it has a null bare side, never one judged where
    # it stands; its bare certificate is null; a judgment on a known line under a rule with no certified term has an empty one
    lie=restate(dec,(d[0],('judged',None,False,d[0][3]),d[2]))
    ok('A258 on an unknown line a decision that landed nowhere has a null bare side and a null bare certificate; on a known line, a rule with no certified term gives an empty one; a side judged where it stands bare is refused',
       d[1] is None and d[0][3][5] is None and result(st0)[4][0][2][5]==() and b.check(lie)==('refused','differs'))
    # ---- draft 8
    # A266: a truth whose verdict's at is a block the bare chain doesn't hold in its own reach: the judged decision it
    # states is unknown bare there, as verdicts section 4 reads it, never judged onto another block
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,C1)},[RV])); m=b.m; cb,w=via(b,[('seat/s9',None,('seat','ks9',EVERY))]); s9=('seat',cb,'s9')
    b1=b.land(s9,None,change=[('z',None,1)]); b2=b.land(s0,None,change=[('z',1,None)]); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); v=b.verdict(s2,p)
    tr=b.prove([v],('truth',v)); t=result(tr); lie=restate(tr,(t[0],t[1][:1]+(False,)+t[1][2:])) if t[1] is not None else None
    ok('A266 a truth whose verdict names a block the bare chain doesn\'t hold: true, its judged decision open with rulings and null bare, marked by the waiver; claiming it known bare is refused',
       None not in (cb,b1,b2,v) and acc(b.check(tr)) and t[0] is True and t[1][:2]==(True,None) and m.ids[w] in t[1][2] and all(o[2]==5 for o in t[1][3]) and lie is not None and b.check(lie)==('refused','differs'))
    # ---- draft 9: a verdict's own reach in the mark (verdicts A268)
    # A271: a set-aside closed the judged decision in a verdict's own reach, so its judge truthfully signed closed, and a
    # later pass met the obligation: bare it counts, so the landing is matched only bare, and the set-aside shows
    T_=ob('main','',None,kinds=('test',))
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('met',))},[T_])); m=b.m; p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,T_,'pass',p,[(None,'a','b','full')]); x=b.say(s2,k1,'set-aside')
    v=b.verdict(s3,p); b.evidence(s2,T_,'pass',p,[(None,'a','b','full')]); l=b.land(s0,p); z=b.say(s3,p,'note'); st=b.st(l,[z]); dec=b.prove([z],('decision',p)); d=result(dec); r_=result(st)
    ok('A271 a verdict truthfully closed by a set-aside in its own reach, then a fresh pass: the status proof says unmatched, matched bare, and its marks name the set-aside; the decision proof, where it stands with rulings and landed bare, names it too',
       None not in (x,v,l) and acc(b.check(st)) and r_[:2]==(1,0) and r_[5]==(m.ids[x],) and acc(b.check(dec)) and d[0][0]=='judged' and d[1][:2]==('landed',m.ids[l]) and m.ids[x] in d[2])
    # ---- draft 10
    # A275's landing as a proof: the judge signed open, false with rulings only by its result, after the set-aside closed
    # its own reach; bare its currency is unknown, so the block's bare status is null, and its marks name the set-aside
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,('met',))},[T_])); m=b.m; p=b.propose(s1,[('a',None,1)]); k1=b.evidence(s1,T_,'pass',p,[]); x=b.say(s2,k1,'set-aside')
    v=b.verdict(s3,p,lie='flip'); b.evidence(s2,T_,'pass',p,[]); l=b.land(s0,p); z=b.say(s3,p,'note'); st=b.st(l,[z]); r_=result(st); lie=restate(st,r_[:1]+(1,)+r_[2:])
    ok('A275 a verdict that signed open after a set-aside closed its own reach, false with rulings only by its result: the status proof says unmatched, its bare status null, its marks the set-aside; claiming it known unmatched bare is refused',
       None not in (x,v,l) and m.E[v].body['result']=='open' and acc(b.check(st)) and r_[0]==1 and r_[1] is None and r_[5]==(m.ids[x],) and b.check(lie)==('refused','differs'))
    # A276: judging section 4's codes. A fail from a voice ended only through a ruling, beside a pass, both narrowed to
    # what no ruling touched: disputed bare, 3. A fail known bare beside unknown evidence that bears: known not met, 5
    TC=ob('charter','',None,kinds=('test',))
    b=Bk(genesis(J4,{'charter':RC,'main':C1},[TC])); m=b.m; c=b.propose(s0,[('root/s3',('root',),None),('seat/s3',b.ch().state['seat/s3'],None)],X='charter'); b.say(s1,c,'approve'); w=b.say(s2,c,'waive',ob=oid(TC)); cb=b.land(s0,c,X='charter')
    c2=b.propose(s1,[('note',None,('note',1))],X='charter'); b.say(s2,c2,'approve'); f=b.evidence(s3,TC,'fail',c2,[(None,'note','notf','full')]); b.evidence(s1,TC,'pass',c2,[(None,'note','notf','full')]); z=b.say(s1,c2,'note')
    dec=b.prove([z],('decision',c2)); d=result(dec)
    b2=Bk(genesis(J4,{'charter':RC,'main':('met',)},[RV,T])); m2=b2.m; q=b2.propose(s0,[('y',None,('note','bad'))],X='charter'); b2.say(s1,q,'approve'); w2=b2.say(s2,q,'waive',ob=oid(RV)); cb2=b2.land(s0,q,X='charter')
    p=b2.propose(s1,[('a',None,1)]); f2=b2.evidence(s2,T,'fail',p,[]); x2=b2.say(s0,f2,'set-aside'); b2.evidence(s1,T,'pass',p,[]); q2=b2.propose(s3,[('a',None,2)]); y=b2.evidence(s3,T,'pass',q2,[('charter','y','y\0','full')],heads=(('charter',cb2),)); z2=b2.say(s3,p,'note')
    dec2=b2.prove([z2],('decision',p)); d2=result(dec2)
    ok('A276 a fail from a voice ended only through a ruling, beside a pass, both narrowed to what no ruling touched: its proof gives the state met, disputed bare, code 3; and a fail known bare beside unknown evidence that bears: met, known not met bare, code 5, the decision closed bare',
       None not in (cb,f,z,cb2,y,z2) and acc(b.check(dec)) and [o[1:3] for o in d[0][3][3]]==[(1,3)] and acc(b2.check(dec2)) and [o[1:3] for o in d2[0][3][3]]==[(1,5)] and d2[0][3][:2]==(True,False))
    # ---- draft 11
    # A287: verdicts A279 as proofs. A waiver lands rule/main = met over certified(1, met); a judge signs open with the
    # rule genesis has. With rulings it is false by its rule; bare its currency is unknown: the decision proof gives the
    # decision open, null bare, and once landed the status proof says matched, its bare status null. Claiming either known
    # (closed bare, or unmatched bare), as draft 10 gave them, is refused
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,('met',))},[RV,T_])); m=b.m; r0=P.V.rdig(b.ch(),'main')
    q=b.propose(s0,[('rule/main',b.ch().state['rule/main'],('rule',('met',)))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV)); cb=b.land(s0,q,X='charter')
    p=b.propose(s1,[('a',None,1)]); b.evidence(s1,T_,'pass',p,[]); v=b.verdict(s3,p,rule=r0); z=b.say(s3,p,'note'); dec=b.prove([z],('decision',p)); d=result(dec)
    l=b.land(s0,p); z2=b.say(s3,p,'note'); st=b.st(l,[z2]); r_=result(st); lie=restate(st,r_[:1]+(1,)+r_[2:])
    ok('A287 a judge who signed the rule the bare charter has, after a waiver landed another: the decision proof gives it open, null bare, marked by the waiver; landed, the status proof says matched, its bare status null, and claiming it known unmatched bare is refused',
       None not in (cb,v,z,l,z2) and m.true(v) is False and acc(b.check(dec)) and d[0][0]=='judged' and d[0][3][:2]==(True,None) and m.ids[w] in d[0][3][2]
       and acc(b.check(st)) and r_[0]==0 and r_[1] is None and b.check(lie)==('refused','differs'))
    # ---- draft 12
    # A291: verdicts A291 as proofs. Under certified(1, met) a pass, set aside; s2 signs closed truthfully, then open,
    # false with rulings only by its result, of unknown currency bare. The decision proof's bare certificate is null; the
    # list of the one verdict that counts bare, as draft 11 gave it, is refused
    b=Bk(genesis(J4,{'charter':RC,'main':cert(1,('met',))},[RV,T_])); m=b.m
    p=b.propose(s1,[('a',None,1)]); k=b.evidence(s0,T_,'pass',p,[]); x=b.say(s2,k,'set-aside'); v1=b.verdict(s2,p); v2=b.verdict(s2,p,lie='flip')
    z=b.say(s3,p,'note'); dec=b.prove([z],('decision',p)); d=result(dec)
    side=lambda S: S[:3]+(S[3][:5]+((m.ids[v1],),),) if S[0]=='judged' else S
    lie=restate(dec,(side(d[0]),side(d[1]))+d[2:])
    ok('A291 a voice with a verdict that counts bare and another of unknown currency: the decision proof gives it closed, open bare, its bare certificate null; claiming the one verdict known is refused',
       None not in (k,x,v1,v2,z) and acc(b.check(dec)) and d[0][0]=='judged' and d[0][3][:2]==(False,True) and d[0][3][5] is None and b.check(lie)==('refused','differs'))
    # A292: judging A292 as proofs. A waiver lands commons/side, which genesis lacks; p on side lands at height 1. Bare
    # the landing has no version: the status proof says matched, unmatched bare, its marks the waiver, and the report's
    # judgment open, closed bare, marked by it. Draft 11's answer, open bare and unmarked, is refused
    b=Bk(genesis(J4,{'charter':RC,'main':('met',),'side':('met',)},[RV])); m=b.m
    q=b.propose(s0,[('commons/side',None,('commons',))],X='charter'); b.say(s1,q,'approve'); w=b.say(s2,q,'waive',ob=oid(RV))
    ch=b.ch(); new=P.V.J.apply(ch.state,[('commons/side',None,('commons',))])
    cb=b.put(s0,'block',dict(commons='charter',prev=ch.at,change=(('commons/side',None,('commons',)),),root=P.V.J.root_of(new),proposal=q,pins={'main':G,'side':G}))
    p=b.propose(s1,[('a',None,1)],X='side'); l=b.land(s0,p,X='side'); z=b.say(s3,p,'note'); st=b.st(l,[z]); r_=result(st)
    old=lambda F: (F[0],F[1],(F[2][0],True,())+F[2][3:],F[3],F[4])
    lie=restate(st,r_[:4]+((old(r_[4][0]),),())+r_[6:])
    ok('A292 a landing on a commons only a waiver added: the status proof says matched, unmatched bare, marked by the waiver, the report open, closed bare; draft 11\'s answer, open bare and unmarked, is refused',
       None not in (cb,l,z) and acc(b.check(st)) and r_[:2]==(0,1) and r_[5]==(m.ids[w],) and r_[4][0][2][:3]==(True,False,(m.ids[w],)) and b.check(lie)==('refused','differs'))
    def cl(b,u,q):
        ch=b.ch(); change=b.m.E[q].body['change']; new=P.V.J.apply(ch.state,change)
        return b.put(u,'block',dict(commons='charter',prev=ch.at,change=change,root=P.V.J.root_of(new),proposal=q,pins={Y:b.m.chain(b.R(),Y,ch)[0][-1] for Y in ch.pins}))
    # A302: judging A302 as a decision proof. Two set-asides cancel in the decision of a charter block not in force bare,
    # its maker a seat only a waiver set: p's decision names both through the line's closure; draft 12's answer, marked by
    # the waiver alone, is refused
    b=Bk(genesis(NR,{'charter':RC,'main':('by','s0','approve')},[RV])); m=b.m
    q0=b.propose(s0,[('seat/s5',None,('seat','ks5',EVERY+('narrow/review',)))],X='charter'); b.say(s1,q0,'approve'); w0=b.say(s2,q0,'waive',ob=oid(RV)); cw=cl(b,s0,q0); s5=('seat',cw,'s5')
    ch=[('rule/main',b.ch().state['rule/main'],('rule',('met',)))]
    q=b.propose(s2,ch,X='charter'); b.say(s1,q,'approve'); q2=b.propose(s3,ch+[('n1',None,('note',1))],X='charter'); r2=b.propose(s1,ch+[('n2',None,('note',2))],X='charter')
    k1=b.evidence(s1,RV,'pass',q,[(None,'rule/main','rule/main\0','full')]); x=b.say(s0,k1,'set-aside')
    c=b.evidence(s3,RV,'pass',q2,[(None,'rule/main','rule/main\0','full')]); f=b.evidence(s0,RV,'fail',r2,[(None,'n2','n2\0','full')]); y=b.say(s2,f,'set-aside')
    cb=cl(b,s5,q); p=b.propose(s1,[('b',None,1)]); z=b.say(s3,p,'note'); dec=b.prove([z],('decision',p)); d=result(dec)
    side=lambda S: S[:3]+((S[3][0],S[3][1],(m.ids[w0],))+S[3][3:],) if S[0]=='judged' else S
    lie=restate(dec,(side(d[0]),side(d[1]))+d[2:])
    ok('A302 two set-asides that cancel in the decision of a charter block not in force bare: the decision proof names both beside the waiver; draft 12\'s answer, the waiver alone, is refused',
       None not in (cw,x,y,cb,z) and acc(b.check(dec)) and d[0][0]=='judged' and d[0][3][:3]==(True,False,tuple(sorted((m.ids[w0],m.ids[x],m.ids[y])))) and b.check(lie)==('refused','differs'))
    lv=b.prove([z],('level',z))
    ok('A302 and a level proof on that line: its line\'s marks, the closure of each charter block not in force bare, name both set-asides beside the waiver (A210)',
       acc(b.check(lv)) and lv[5][4]==tuple(sorted((m.ids[w0],m.ids[x],m.ids[y]))))
    # A306: verdicts A306 as decision proofs: the bare certificate is over the bare rule's certified terms (P153). A waiver
    # lands certified(1, met) over bare met: the bare certificate empty, known; or lands met over certified(1, met): the
    # bare certificate the verdict, though with rulings no term counts it. Each certificate read off the other rule's
    # terms is refused
    C6=cert(1,('met',))
    for case in ('landed','lifted'):
        b=Bk(genesis(J4,{'charter':RC,'main':('met',) if case=='landed' else C6},[RV,T_])); m=b.m
        def viaw6(change):
            q6=b.propose(s0,change,X='charter'); b.say(s1,q6,'approve'); w6=b.say(s2,q6,'waive',ob=oid(RV)); return cl(b,s0,q6),w6
        if case=='landed': cw,w=viaw6([('rule/main',b.ch().state['rule/main'],('rule',C6))]); p=b.propose(s1,[('a',None,1)]); b.evidence(s0,T_,'pass',p,[]); v=b.verdict(s1,p)
        else: p=b.propose(s1,[('a',None,1)]); b.evidence(s0,T_,'pass',p,[]); v=b.verdict(s1,p); cw,w=viaw6([('rule/main',b.ch().state['rule/main'],('rule',('met',)))])
        z=b.say(s3,p,'note'); dec=b.prove([z],('decision',p)); d=result(dec)
        want=((m.ids[v],),()) if case=='landed' else ((),(m.ids[v],))
        side=lambda S: S[:3]+(S[3][:5]+((None if case=='landed' else ()),),) if S[0]=='judged' else S
        lie=restate(dec,(side(d[0]),side(d[1]))+d[2:])
        ok('A306 the bare certificate over the bare rule\'s certified terms, %s; read off the rule with rulings, it is refused'%('a waiver having landed certified(1, met): empty, known' if case=='landed' else 'a waiver having landed met: the verdict, which with rulings no term counts'),
           None not in (cw,w,v,z) and acc(b.check(dec)) and d[0][0]=='judged' and d[0][3][4:6]==want and b.check(lie)==('refused','differs'))
    # A315 (section 8, step 3): the ledger field is an id, so an event whose ledger field isn't a digest is not an event,
    # named at step 3, before step 4 reads the field; one whose field is a digest of another ledger is other-ledger at
    # step 4. Each is the one change to an honest report, signed again by its own key
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); m=b.m; p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); l=b.land(s0,p); pr=b.st(l,[l])
    w,_=evs(pr)[m.ids[l]]; ck=P.Checker(m.lid); outs=[]
    for led in (w[0]+'x',model.digest('another ledger')):
        y=(led,)+w[1:]; yi=model.eid(y); Q=put(adding(without(pr,m.ids[l]),(y,model.sign('ks0',yi))),2,(yi,)); outs.append((ck.check(Q),ck.named,yi))
    ok('A315 an event whose ledger field isn\'t a digest is not an event, named at step 3; one whose field is a digest of another ledger is other-ledger, at step 4',
       acc(b.check(pr)) and outs[0][0]==('refused','not-an-event') and outs[0][1]==outs[0][2] and outs[1][0]==('refused','other-ledger'))
    # A640: round 4's H2 as proofs (P250). Main's rule, count 1 with no certified term, tightened to count 2; a report that
    # hasn't read the change lands one approval. From the report: matched, provisional, no second judgment. From the pin:
    # unmatched, final, the re-judgment shown; the pin's reach holds every charter block of the span, so the proof needs
    # nothing more; a proof that claims it still matched there is refused
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve'); keep=b.all()
    tc=b.charter(s3,[('rule/main',('rule',C1),('rule',('count','approve',ALL,2,())))],s3); l=b.land(s0,p,seen=keep)
    pre=b.st(l,[l]); cp=b.land(s2,None,change=[],X='charter'); fin=b.st(l,[cp]); lie=restate(fin,(0,0)+result(fin)[2:])
    dec=b.prove([cp],('decision',p))
    ok('A640 a report that left out a tightening of a rule with no certified term: matched and provisional from the report, no re-judgment; unmatched and final from the pin, judged again; a claim of matched refused',
       None not in (tc,l,cp) and acc(b.check(pre)) and result(pre)[:3]==(0,0,False) and result(pre)[4][0][3] is None and acc(b.check(fin)) and result(fin)[:3]==(1,1,True)
       and result(fin)[4][0][3] is not None and b.check(lie)==('refused','differs') and acc(b.check(dec)))
    # A641: the certificate is over the certified terms of every rule on the span (P251). p made under
    # certified(1, count 1); an honest change to count 1; a judge signs after it. A decision proof's certificate lists that
    # verdict both ways, by the first rule's term; read off the rule in force alone, it is empty, and refused
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); m=b.m; p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
    hc=b.charter(s3,[('rule/main',('rule',cert(1,C1)),('rule',C1))],s3); v2=b.verdict(s2,p); z=b.say(s3,p,'note'); dec=b.prove([z],('decision',p)); d=result(dec)
    side=lambda S: S[:3]+(S[3][:4]+((),())+S[3][6:],) if S[0]=='judged' else S
    lie=restate(dec,(side(d[0]),side(d[1]))+d[2:])
    ok('A641 a decision proof\'s certificate counts a verdict by a certified term of an earlier rule on the span, both ways; read off the rule in force alone, refused',
       None not in (hc,v2,z) and acc(b.check(dec)) and d[0][0]=='judged' and d[0][3][4:6]==((m.ids[v2],),(m.ids[v2],)) and b.check(lie)==('refused','differs'))
    # A670: judging A650 as proofs (P265). A block below kept unmatched in the lander's reach by a throwaway share's
    # report, revoked after the landing. From the report: matched, provisional, no judgment at a pin. From the pin:
    # unmatched, final, the report's own judgment made again with the block below as final shown in its fifth place, no
    # synced judgment; a proof that leaves that judgment out, or claims the block matched, as draft 18 had it, is refused
    St=model.ob('main','a','a\0',('test',),standing=True); MM=('all',C1,('met',))
    b=Bk(genesis(J4,{'charter':C1,'main':MM})); m=b.m; g0=b.put(s0,'share',dict(acts=EVERY,may=True,max=None,at=None)); g=b.put(g0,'share',dict(acts=EVERY,may=False,max=None,at=None))
    p1=b.propose(s1,[('x',None,1)],obliges=(St,)); b.say(s1,p1,'approve'); b.evidence(s2,St,'pass',p1,[]); before=b.all()
    k1=b.land(s0,p1,seen=before); g1=b.put(g,'block',dict(m.E[k1].body,proposal=None),seen=before)
    p=b.propose(s2,[('a',None,1)]); b.say(s1,p,'approve'); j=b.land(s0,p); pre=b.st(j,[j])
    b.put(g0,'unshare',dict(of=g,honor={}),seen=[x for x in b.all() if not (m.reach[x]>>j)&1]); cp=b.land(s2,None,change=[],X='charter'); fin=b.st(j,[cp]); rf=result(fin)
    lie=restate(fin,rf[:4]+(tuple(x[:4]+(None,) for x in rf[4]),)+rf[5:]); lie2=restate(fin,(0,0)+rf[2:])
    ok('A670 a status proof of a block judged at its pin with the block below as final: matched and provisional from the report; unmatched and final from the pin, its own judgment as final shown; without it, or claimed matched, refused',
       None not in (g,k1,g1,j,cp) and acc(b.check(pre)) and result(pre)[:3]==(0,0,False) and result(pre)[4][0][4] is None and acc(b.check(fin)) and rf[:3]==(1,1,True)
       and rf[4][0][4] is not None and rf[4][0][3] is None and b.check(lie)==('refused','differs') and b.check(lie2)==('refused','differs'))
    # A740: judging A699 as proofs (round 4's L1, P270). After honest s1 lands p above b1, synced, s0 adds a first report
    # of b1 naming px, the same change with a standing obligation Sx, from the reach before b1's report. From the report:
    # b2 matched, provisional. From the pin: b1 matched and final, b2 unmatched and final, its own judgment with b1 as
    # final shown in its fifth place and closed; a proof claiming b2 matched is refused
    Sx=model.ob('main','',None,('test',),standing=True,q='late')
    b=Bk(genesis(J4,{'charter':C1,'main':MM})); m=b.m
    p1=b.propose(s2,[('x',None,1)]); b.say(s2,p1,'approve'); before=b.all(); k1=b.land(s1,p1)
    p=b.propose(s2,[('a',None,1)]); b.say(s2,p,'approve'); j=b.land(s1,p); pre=b.st(j,[j])
    px=b.propose(s0,[('x',None,1)],seen=before,obliges=(Sx,)); a=b.put(s0,'ruling',dict(target=px,say='approve'),seen=before+[px])
    e=b.evidence(s0,Sx,'pass',px,[],base=model.G,seen=before+[px,a]); g1=b.put(s0,'block',dict(m.E[k1].body,proposal=px),seen=before+[px,a,e])
    cp=b.land(s2,None,change=[],X='charter'); fin=b.st(j,[cp]); rf=result(fin); r1=result(b.st(k1,[cp])); lie=restate(fin,(0,)+tuple(rf[1:]))
    ok('A740 a status proof of a landing sunk by a first report of the block below added after it: matched and provisional from the report; from the pin, the block below matched and final, the landing unmatched and final, claimed matched, refused',
       None not in (k1,j,px,a,e,g1,cp) and acc(b.check(pre)) and result(pre)[:3]==(0,0,False) and r1[:3]==(0,0,True) and acc(b.check(fin)) and rf[:3]==(1,1,True)
       and rf[4][0][4] is not None and b.check(lie)==('refused','differs'))
    # A742: the pin's re-judgment carries its certificate (section 3, verdicts section 5). Main under certified(1, count
    # 1); s2 and the lander s0 sign verdicts; the report leaves out a charter block that changes another entry. From the
    # pin: matched, final, judged again in its synced set, whose certificate lists s2's verdict both ways and not s0's,
    # the report's maker being apart. A proof claiming that certificate empty, as the model had it, or with s0's verdict,
    # is refused
    b=Bk(genesis(J4,{'charter':C1,'main':cert(1,C1)})); m=b.m; p=b.propose(s1,[('a',None,1)]); b.say(s1,p,'approve')
    v2=b.verdict(s2,p); v0=b.verdict(s0,p); keep=b.all(); nc=b.charter(s3,[('note',None,('note',1))],s3); l=b.land(s0,p,seen=keep)
    cp=b.land(s2,None,change=[],X='charter'); fin=b.st(l,[cp]); rf=result(fin); want=((m.ids[v2],),(m.ids[v2],))
    def certs(c): return restate(fin,rf[:4]+(tuple(x[:3]+(x[3][:4]+c,)+x[4:] for x in rf[4]),)+rf[5:])
    lie=certs(((),())); lie2=certs((tuple(sorted((m.ids[v2],m.ids[v0]))),)*2)
    ok('A742 a status proof from the pin of a report that left out a change of another entry: matched and final, judged again in its synced set with its certificate, the maker apart; claimed with none, or with the maker\'s verdict, refused',
       None not in (v2,v0,nc,l,cp) and acc(b.check(fin)) and rf[:3]==(0,0,True) and rf[4][0][3] is not None and rf[4][0][3][4:6]==want
       and b.check(lie)==('refused','differs') and b.check(lie2)==('refused','differs'))
    return out
# ---- random worlds
def worlds(P,r,w):
    """One world of each of the verdicts sim's kinds, in turn: (model, the line people follow)."""
    k=w%3; M=P.Model
    if k==0:
        W=VS.World(r,M); dirty=r.random()<.6
        for _ in range(r.randint(10,40)): W.step(dirty)
        m=W.m
        return m,(W.main() if m.fit else None)
    b=VS.race(M,r) if k==1 else VS.marked(M,r); m=b.m
    return m,(max(m.leaves(),key=lambda c:(c.height,-(c.at if c.at!=G else -1))) if m.fit else None)
def questions(m,c,r):
    """Questions with anchors on the line: every block's status from its first pin, a report and a later event; each
    proposal's decision; verdicts' truth; acts; levels; grants; and whether events are in a reach."""
    A=m.on(c); every=list(bits(A)); out=[]; path=m.path(c)
    grants=[g for g in m.grants if model.is_seat(g) and g[1] in m.ids]+[g for g in m.grants if not model.is_seat(g) and g in m.ids]   # not seats of a refused block
    if not every: return out
    above=lambda j: [x for x in every if (m.reach[x]>>j)&1]
    for X in c.pins:
        seen=set()
        for j in every:
            if j not in m.valid or m.E[j].body['commons']!=X: continue
            bid=m.valid[j][0]
            if bid in seen: continue
            seen.add(bid); h=len(m.back(bid))-1; q=('status',X,bid)
            pin=next((x for x in path[1:] if X in x.pins and len(m.back(x.pins[X]))>h),None)
            if pin is not None: out.append(([pin.at],q,'pin'))
            out.append(([j],q,'report')); out.append(([r.choice(above(j))],q,'later'))
    for j in every:
        e=m.E[j]
        if e.kind=='proposal' and r.random()<.5: out.append(([r.choice(above(j))],('decision',j),None))
        if e.kind=='verdict' and r.random()<.5: out.append(([j] if r.random()<.5 else [r.choice(above(j))],('truth',j),None))
        if e.kind=='proposal' and e.body['commons']!='charter' and r.random()<.2:
            gs=[g for g in grants if 'order' in m.grants[g]['acts']]
            if gs: x=r.choice(above(j)); g=r.choice(gs); out.append(([x],('permits',j,g),None))
    for _ in range(4):
        x=r.choice(every); y=r.choice(above(x)); out.append(([y],('level',x),None)); out.append(([y],('in',r.choice([i for i,e in enumerate(m.E) if e is not None])),None))
        g=r.choice(grants); out.append(([y],('standing',g),None))
    if len(every)>1: x,y=r.sample(every,2); out.append(([x,y],('level',x),None))
    return out
def leaf(v,r):
    """A value with one leaf changed."""
    if isinstance(v,dict) and v:
        k=r.choice(list(v)); d=dict(v); d[k]=leaf(v[k],r); return d
    if isinstance(v,(tuple,list)) and v:
        i=r.randrange(len(v)); x=list(v); x[i]=leaf(v[i],r); return type(v)(x)
    if isinstance(v,bool): return not v
    if isinstance(v,int): return v+1
    if isinstance(v,str): return v+'x'
    if v is None: return 0
    return None
def mutate(P,m,r):
    """One random change to a proof: an event dropped, one on the way to the subject, a block swapped, a byte altered with
    or without signing again, a signature replaced, the answer or the question altered, an anchor moved, an event added, events reordered or
    repeated, genesis changed, a base claimed, or the proof cut down to a smaller reach that keeps its answer."""
    ws=list(P[3]); ids=[model.eid(w[0]) for w in ws]; k=r.choice(['drop','path','swap','alter','resign','sign','answer','question','anchor','extra','reorder','repeat','genesis','base','shrink'])
    if k=='drop' and ws: return k,without(P,r.choice(ids))
    if k=='path':
        q=P[4]; sub=q[1] if q[0]!='status' else None; n=m.idx.get(sub) if isinstance(sub,str) else None
        on=[i for i in ids if n is not None and i in m.idx and (m.reach[m.idx[i]]>>n)&1 and i not in P[2]]
        if on: return k,without(P,r.choice(on))
        return k,without(P,r.choice(ids)) if ids else P
    if k=='swap':
        bl=[i for i in ids if evs(P)[i][0][1]=='block']; other=[i for i in m.wire if m.wire[i][0][1]=='block' and i not in ids]
        if bl and other: return k,adding(without(P,r.choice(bl)),m.wire[r.choice(other)])
        return k,None
    if k in('alter','resign') and ws:
        i=r.randrange(len(ws)); x,sg=ws[i]; y=list(x); at=r.choice([1,2,3,4,5,6,6,6,7])
        y[at]=leaf(x[at],r) if not(at==5 and x[5] and r.random()<.5) else x[5][:-1]; y=tuple(y)
        if k=='resign': sg=model.sign('k%d'%r.randrange(9),model.eid(y))
        ws[i]=(y,sg); return k,put(P,3,tuple(sorted(ws,key=lambda w: model.eid(w[0]))))
    if k=='sign' and ws: i=r.randrange(len(ws)); ws[i]=(ws[i][0],model.sign('k%d'%r.randrange(9),ids[i])); return k,put(P,3,tuple(ws))
    if k=='answer': return k,put(P,5,leaf(P[5],r))
    if k=='question':
        q=P[4]
        if q[0]=='status': return k,put(P,4,(q[0],q[1],r.choice([m.valid[j][0] for j in m.valid] or [q[2]])))
        if q[0]=='permits': return k,put(P,4,(q[0],r.choice(ids) if ids else q[1],q[2]))
        return k,put(P,4,(q[0],r.choice(ids))) if ids else (k,None)
    if k=='anchor' and ids: return k,put(P,2,tuple(sorted(set(r.sample(ids,min(len(ids),r.randint(1,2)))))))
    if k=='extra':
        other=[i for i in m.wire if i not in set(ids)]
        return k,adding(P,m.wire[r.choice(other)]) if other else None
    if k=='reorder' and len(ws)>1: i=r.randrange(len(ws)-1); ws[i],ws[i+1]=ws[i+1],ws[i]; return k,put(P,3,tuple(ws))
    if k=='repeat' and ws: i=r.randrange(len(ws)); return k,put(P,3,tuple(ws[:i+1]+ws[i:]))
    if k=='genesis': g=dict(P[1][0]); g['note%d'%r.randrange(9)]=('note',1); return k,put(P,1,(g,P[1][1]))
    if k=='base' and ids: return k,put(P,6,(r.choice(ids),))
    if k=='shrink' and ids:
        a=r.choice(ids); keep=model.closure(evs(P),[a]); return k,put(put(P,2,(a,)),3,tuple(w for w in P[3] if model.eid(w[0]) in keep))
    return k,None
def truth(P,m,Q):
    """What the ledger says for an accepted proof's anchors and question: the answer it must have stated."""
    if Q[1][0]!=m.gen or tuple(Q[1][1])!=tuple(m.kernels) or any(a not in m.idx for a in Q[2]): return None
    q=Q[4]; f=lambda x: m.idx.get(x,-1) if isinstance(x,str) else -1; stab=model.seats_of(m.gen,m.lid,m.wire)
    g=lambda x: ('seat',G if stab[x][0]==G else f(stab[x][0]),stab[x][1]) if x in stab else f(x)
    qi=q if q[0]=='status' else (q[0],f(q[1]),g(q[2])) if q[0]=='permits' else (q[0],g(q[1])) if q[0]=='standing' else (q[0],f(q[1]))
    try: return P.answer(m,model.reach(m,[m.idx[a] for a in Q[2]]),qi,P.ids_of(m))
    except P.Refused: return 'refused'
def oneway(x):
    """Whether an answer holds an obligation that binds only with rulings or only bare: a state null (judging section 4)."""
    if not isinstance(x,tuple): return False
    if len(x)==4 and isinstance(x[0],str) and (x[1] is None)!=(x[2] is None) and isinstance(x[3],tuple) and all(isinstance(y,str) for y in x[3]): return True
    return any(oneway(y) for y in x)
def unknowns(x):
    """The judgments in an answer whose bare result is unknown, each with its mark."""
    if not isinstance(x,tuple): return []
    if len(x)==6 and isinstance(x[0],bool) and x[1] is None and isinstance(x[2],tuple) and isinstance(x[3],tuple): return [x]
    return [y for z in x for y in unknowns(z)]
def world_checks(P,m,c,r,w,St,bad):
    """Every check of one world, on the line that ends at c."""
    A=m.on(c); St('worlds'); St('events on the line',bin(A).count('1')); ck=P.Checker(m.lid)
    lines=[m.ids[x.at] for x in m.path(c)]
    for anchors,q,how in questions(m,c,r):
        try: pr=P.prove(m,anchors,q)
        except P.Refused: continue
        except P.Held: continue
        o=ck.check(pr); St('proofs'); St('proofs, %s'%q[0]); St('events in proofs',len(pr[3])); St('events on their lines',bin(A).count('1'))
        if o!=('accepted',pr[5]): bad('an honest proof was not accepted: %s %s'%(q[0],o[1] if o[0]!='accepted' else 'another answer'),w); continue
        if r.random()<.5:                                                     # in another order of admission
            St('proofs admitted in another order')
            if P.Checker(m.lid,rng=random.Random(r.random())).check(pr)!=o: bad('an honest proof depends on the order of admission',w)
        if oneway(pr[5][2]): St('answers with an obligation binding one way only')
        if pr[5][4]: St('answers naming the line\'s marks')
        if pr[5][1]!=pr[5][3]: St('answers whose version differs bare')
        U=unknowns(pr[5][2])                                                 # what the record can't say still names the rulings
        if pr[5][3] is None: St('answers whose bare line is unknown')
        if U: St('answers with a judgment unknown bare')
        if q[0]=='decision' and pr[5][2][1] is None: St('decisions whose bare side is unknown')
        if (pr[5][3] is None or U) and not pr[5][4]: bad('an answer the record can\'t say bare names no line\'s marks',w)
        if any(not J_[2] for J_ in U): bad('a judgment unknown bare names no ruling',w)
        if q[0]=='level' and pr[5][2][0]!=pr[5][2][1]: St('levels that differ bare')
        if q[0]=='decision' and pr[5][2][0][0]=='landed':
            res=pr[5][2][0]; full=P.answer(m,A,q,P.ids_of(m))[2]; St('decisions landed, %s'%('final' if res[2] else 'provisional'))
            if res[2] and res!=full[0]: bad('a final landed decision that differs from the whole line',w)
            if not res[2] and res!=full[0]: St('decisions landed, provisional, the answer changed on the whole line')
            if pr[5][2][1] is not None and pr[5][2][1][0]=='landed' and pr[5][2][1][2] and pr[5][2][1]!=full[1]: bad('a final bare landing that differs from the whole line',w)
            if pr[5][2][0]!=pr[5][2][1]: St('decisions landed one way and not the other, or by two events')
        if not P.Checker(m.lid,line=lines).check(pr)[0]=='accepted': bad('an honest proof on the line is off it',w)
        if q[0]=='status':
            res=pr[5][2]; full=P.answer(m,A,q,P.ids_of(m))[2]; St('statuses, %s'%how)
            if res[2]:
                St('statuses final')
                if res!=full: bad('a final status that differs from the whole line',w)
            else:
                St('statuses provisional')
                if res!=full: St('statuses provisional, the answer changed on the whole line')
                if res[0]!=full[0]: St('statuses provisional, the status changed on the whole line')
            if how=='pin' and not res[2]: bad('a status at its first pin not final',w)
            if res[4] and any(x[3] is not None for x in res[4]): St('statuses judged again at a pin')
            if res[5]: St('statuses with marks')
            if res[0]!=res[1]: St('statuses a ruling changed')
        if r.random()<.25:                                                    # a checker that lacks a version holds
            vs=sorted({m.kv(x) for x in m.path(c)})
            if len(vs)>1 or vs!=[m.kernels[0]]:
                imp={r.choice(vs)}; o2=P.Checker(m.lid,impl=imp).check(pr); St('proofs to a kernel lacking a version')
                if o2[0]=='held': St('held')
                elif o2!=('accepted',pr[5]): bad('a kernel lacking a version refused or misread an honest proof',w)
        for _ in range(2):                                                    # mutated
            kind,Q=mutate(pr,m,r)
            if Q is None: continue
            c1=P.Checker(m.lid); o=c1.check(Q); St('mutated'); St('mutated, %s: %s'%(kind,o[1] if o[0]!='accepted' else 'accepted'))
            c2=P.Checker(m.lid,rng=random.Random(r.random()))
            if (c2.check(Q),c2.named)!=(o,c1.named): bad('a mutated proof\'s outcome depends on the order of admission',w)
            if o[0]=='error': bad('the checker failed: %s'%o[1][:40],w)
            if o[0]=='accepted':
                t=truth(P,m,Q)
                if t!=Q[5] or t!=o[1]: bad('a mutated proof (%s) accepted with a claim the ledger does not make'%kind,w)
                if Q!=pr: St('mutated and accepted, its claim true')
            elif o[0]=='held': bad('a full kernel held a mutated proof',w)
    # deltas: a checker that took one charter block's proof takes a later one's as what is new
    pins=[x for x in m.path(c)[1:]]
    if len(pins)>=2:
        a,b=sorted(r.sample(pins,2),key=lambda x:x.height); X=r.choice(list(c.pins)) if c.pins else None
        qs=[('level',a.at)]; ck2=P.Checker(m.lid)
        try: p1=P.prove(m,[a.at],qs[0]); p2=P.prove(m,[b.at],('level',b.at),[a.at])
        except (P.Refused,P.Held): p1=None
        if p1 is not None:
            o1=ck2.check(p1); o2=ck2.check(p2); St('deltas'); St('events in deltas',len(p2[3])); St('events in their full proofs',len(P.prove(m,[b.at],('level',b.at))[3]))
            if o1!=('accepted',p1[5]) or o2!=('accepted',p2[5]): bad('an honest delta was not accepted',w)
            if P.Checker(m.lid).check(p2)!=('refused','no-base'): bad('a delta to a checker without its base was not refused',w)
    # another line: proofs from other leaves are off a checker's line
    for x in m.leaves():
        if x is c or x.at==G or (A>>x.at)&1: continue
        try: pr=P.prove(m,[x.at],('level',x.at))
        except (P.Refused,P.Held): continue
        St('proofs from another line'); o=P.Checker(m.lid,line=lines).check(pr)
        if o!=('refused','off-line'): bad('a proof from another line was taken as on it',w)
        if P.Checker(m.lid).check(pr)!=('accepted',pr[5]): bad('a proof from another line was refused by a checker with no line',w)
def check(P,worlds_,seed,stats=None,stop=True,only=None):
    fails={}; stats=stats if stats is not None else {}
    def bad(k,w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
    St=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n)
    for w in (only or range(worlds_)):
        r=random.Random(seed*100003+w); m,c=worlds(P,r,w)
        if c is None: St('worlds that are no ledger'); continue
        world_checks(P,m,c,r,w,St,bad)
        b_=VS.JS0.below_world(P.Model,random.Random(seed*7477+w)); m=b_.m                # and one for rulings below
        if m.fit: St('below worlds'); world_checks(P,m,max(m.leaves(),key=lambda x:(x.height,-(x.at if x.at!=G else -1))),random.Random(seed*7919+w),w,St,bad)
        b_=VS.JS0.charter_world(P.Model,random.Random(seed*7481+w)); m=b_.m               # and one for rulings on the charter
        if m.fit: St('charter worlds'); world_checks(P,m,max(m.leaves(),key=lambda x:(x.height,-(x.at if x.at!=G else -1))),random.Random(seed*7927+w),w,St,bad)
        if stop and fails: break
    return fails
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order
    n=int(sys.argv[1]) if len(sys.argv)>1 else 60; seed=int(sys.argv[2]) if len(sys.argv)>2 else 1
    sc=scenarios(); print('scenarios: %d of %d hold'%(sum(v for _,v in sc),len(sc)),[k for k,v in sc if not v])
    st={}; f=check(model,n,seed,st,stop=False); f['worlds']=f.get('worlds',[])[:8]; print(f)
    for k in sorted(st): print('  %-60s %s'%(k,st[k]))
