"""Checks what docs/proofs.md promises: named scenarios, each an attack on a proof and the outcome it must have, then
random worlds, where an honest proof of every question must be accepted and say what the ledger computes, a final status
must be the status on that line however much more is known, a checker that lacks a version must hold and never refuse,
and every mutated proof must be refused or say no more than is true. The worlds are the verdicts sim's: its random
worlds, its race worlds for what a pin sees, and its worlds for marks. Usage: sim.py [worlds] [seed]"""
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
def restate(P,res): return put(P,5,P[5][:2]+(res,))
def relabel(P,entries,kernels=None):
    """The same events under another genesis, every id they name and every id of the answer renamed, signatures kept:
    what a replayer without the keys can make."""
    kernels=kernels or P[1][1]; lid=model.ledger_id(entries,kernels); pool=evs(P); new={}
    for i in model.order(pool,set(pool)):
        x,sg=pool[i]; f=lambda y,ref: new.get(y,y)
        u,pv,sn,b=model.walk(x[1],x[2],x[4],x[5],x[6],f,model.cv_enc(pool,x)); y=(lid,x[1],u,x[3],pv,tuple(sorted(sn)),b,x[7]); new[i]=model.eid(y); pool[new[i]]=(y,sg)
    olid=model.ledger_id(*P[1]); ren=lambda v: tuple(ren(a) for a in v) if isinstance(v,tuple) else lid if v==olid else new.get(v,v)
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
    i=model.eid(x); return (x,model.sign(model.key_of(m.entries,m.wire,x[2]),i))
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
    ok('A148 a share beyond its parent: unmatched, and a claim of matched is refused',acc(b.check(pr)) and result(pr)[0]==1 and b.check(lie)==('refused','differs') and result(sk)==(False,()) and acc(b.check(sk)))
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
    nomark=restate(pr,r_[:5]+((),)); nobare=restate(pr,(0,0)+r_[2:]); dec=b.prove([l],('decision',p)); st_=result(dec)[2][3][0]
    D_=model.STATE.index
    ok('A154 a block matched by a set-aside shows the mark and that it would have been unmatched',acc(b.check(pr)) and r_[:2]==(0,1) and r_[5]==(b.m.ids[x],))
    ok('A154 a proof that drops the mark, or the bare status, is refused',b.check(nomark)==('refused','differs') and b.check(nobare)==('refused','differs'))
    ok('A154 the decision shows the obligation met, disputed bare, naming the set-aside',acc(b.check(dec)) and result(dec)[0]=='landed' and st_[1:]==(D_('met'),D_('disputed'),(b.m.ids[x],)))
    ok('A154 the decision is open, would have been closed, and its mark names the set-aside',result(dec)[2][:3]==(True,False,(b.m.ids[x],)))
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
    # A159: smuggled, reordered and repeated events
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); x=b.say(s2,p,'note'); a=b.say(s1,p,'approve')
    pr=b.prove([x],('decision',p)); big=b.prove([x,a],('decision',p)); smug=put(put(big,2,pr[2]),5,big[5])
    ws=list(pr[3]); ws[0],ws[1]=ws[1],ws[0]; ro=put(pr,3,tuple(ws)); du=put(pr,3,pr[3]+pr[3][-1:])
    ok('A159 a later approval smuggled in, to open a decision, is refused',not result(pr)[2][0] and result(big)[2][0] and b.check(smug)==('refused','extra'))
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
    ok('A162 a false verdict is shown false, a true one true, and a claim otherwise refused',result(pf) is False and result(pt) is True and acc(b.check(pf)) and b.check(restate(pf,True))==('refused','differs'))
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
    ok('A164 a branch outside the reach changes nothing there; with both sides, the judge counts for nothing',fk is not None and result(one)[2][0] and not result(both)[2][0] and acc(b.check(one)) and acc(b.check(both)))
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
    ok('A165 several first reports name the proposal: the landed judgment is the lowest id\'s, not the first to arrive',b.m.ids[la]>b.m.ids[lb] and acc(b.check(dec)) and result(dec)[1]==b.m.ids[lb])
    # A166: a grant's standing in a reach
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); k=b.put(s1,'share',dict(acts=('rule',),may=False,max=None,at=None)); a=b.put(k,'ruling',dict(target=b.propose(s2,[('a',None,1)]),say='approve'))
    pre=b.prove([a],('standing',k)); u=b.put(s1,'unshare',dict(of=k,honor={k:a})); post=b.prove([u],('standing',k)); lv=b.prove([u],('level',a))
    ok('A166 a share stands until a cut in the reach; what it honored stays full',result(pre)==(True,('rule',)) and result(post)==(False,('rule',)) and result(lv)==2 and all(acc(b.check(x)) for x in (pre,post,lv)))
    # A168: an event in another encoding of the same content, signed by its own key, is no event
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); b.say(s2,p,'note'); b.say(s3,p,'note'); x=b.say(s1,p,'approve'); pr=b.prove([x],('decision',p))
    w,_=evs(pr)[b.m.ids[x]]; y=w[:5]+(tuple(reversed(w[5])),)+w[6:]; yi=model.eid(y); two=put(adding(without(pr,b.m.ids[x]),(y,model.sign('ks1',yi))),2,(yi,))
    ok('A168 an event that is not the one encoding of its content is no event',len(w[5])>1 and b.check(two)==('refused','not-an-event'))
    # A167: a question about nothing in the reach is refused
    b=Bk(genesis(J4,{'charter':C1,'main':C1})); p=b.propose(s1,[('a',None,1)]); x=b.say(s2,p,'note'); b.say(s1,p,'approve'); l=b.land(s0,p); pr=b.st(l,[l])
    ok('A167 a question about a block, a proposal or an event outside the reach is refused',b.check(put(pr,2,(b.m.ids[x],)))==('refused','extra')
       and b.check(put(b.prove([x],('level',x)),4,('level',b.m.ids[l])))==('refused','no-subject') and b.check(put(b.prove([x],('in',x)),4,('status','main',b.bid(l))))==('refused','no-subject'))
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
    q=Q[4]; f=lambda x: m.idx.get(x,-1) if isinstance(x,str) else -1
    g=lambda x: ('seat',x[1] if x[1]==G else f(x[1]),x[2]) if model.is_seat(x) else f(x)
    qi=q if q[0]=='status' else (q[0],f(q[1]),g(q[2])) if q[0]=='permits' else (q[0],g(q[1])) if q[0]=='standing' else (q[0],f(q[1]))
    try: return P.answer(m,model.reach(m,[m.idx[a] for a in Q[2]]),qi,P.ids_of(m))
    except P.Refused: return 'refused'
def check(P,worlds_,seed,stats=None,stop=True,only=None):
    fails={}; stats=stats if stats is not None else {}
    def bad(k,w): fails[k]=fails.get(k,0)+1; fails.setdefault('worlds',[]).append((k,w))
    St=lambda k,n=1: stats.__setitem__(k,stats.get(k,0)+n)
    for w in (only or range(worlds_)):
        r=random.Random(seed*100003+w); m,c=worlds(P,r,w)
        if c is None: St('worlds that are no ledger'); continue
        A=m.on(c); St('worlds'); St('events on the line',bin(A).count('1')); ck=P.Checker(m.lid)
        lines=[m.ids[x.at] for x in m.path(c)]
        for anchors,q,how in questions(m,c,r):
            try: pr=P.prove(m,anchors,q)
            except P.Refused: continue
            except P.Held: continue
            o=ck.check(pr); St('proofs'); St('proofs, %s'%q[0]); St('events in proofs',len(pr[3]))
            if o!=('accepted',pr[5]): bad('an honest proof was not accepted: %s %s'%(q[0],o[1] if o[0]!='accepted' else 'another answer'),w); continue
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
                o=P.Checker(m.lid).check(Q); St('mutated'); St('mutated, %s: %s'%(kind,o[1] if o[0]!='accepted' else 'accepted'))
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
        if stop and fails: break
    return fails
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))   # worlds depend on hash order
    n=int(sys.argv[1]) if len(sys.argv)>1 else 60; seed=int(sys.argv[2]) if len(sys.argv)>2 else 1
    sc=scenarios(); print('scenarios: %d of %d hold'%(sum(v for _,v in sc),len(sc)),[k for k,v in sc if not v])
    st={}; f=check(model,n,seed,st,stop=False); f['worlds']=f.get('worlds',[])[:8]; print(f)
    for k in sorted(st): print('  %-60s %s'%(k,st[k]))
