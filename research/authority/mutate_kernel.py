"""Breaks the Rust kernel one rule at a time, in a copy, and checks that its tests notice.
cargo-mutants changes operators and bodies. These change rules. Usage: mutate_kernel.py <scratch folder> [word]"""
import os, shutil, subprocess, sys
here=os.path.dirname(os.path.abspath(__file__)); root=os.path.abspath(os.path.join(here,'..','..')); work=os.path.join(sys.argv[1],'assay-mutants')
A,L,E,K,G,C,S='authority.rs','ledger.rs','event.rs','key.rs','genesis.rs','cbor.rs','scope.rs'
M=[
(A,"level = level.min(Level::Closing);\n                } else {\n                    level = Level::None;","level = level.min(Level::Closing);\n                } else {","unseen events under a revoked share still act"),
(A,"} else if revocation.reach.contains(&at) {\n                    level = level.min(Level::Closing);","} else if revocation.reach.contains(&at) {\n                    level = Level::None;","revocation erases closers"),
(A,"if revocation.honored.contains(&at) {","if false {","honor ignored"),
(A,"if record.event.under != *grant {\n                break;\n            }","","honor reaches into chains it wasn't given for"),
(A,"share.map_or(Level::Full, |share| self.level_at(share))","Level::Full","parent share levels ignored"),
(A,"for grant in &grant.path {","for grant in grant.path.last() {","only the last grant checked for revocation"),
(A,"                && record.covered\n","","revocations from anyone count"),
(A,"if !record.covered {\n            return Level::None;\n        }","","coverage ignored"),
(A,"            return Level::Full;\n        }\n        let Some(grant)","            return match self.ledger.grants.get(&record.event.under).and_then(|g| g.path.last()).and_then(|id| self.ledger.position(id)) { Some(at) => self.level_at(at), None => Level::Full };\n        }\n        let Some(grant)","a dead key's revocation is worth nothing"),
(A,"if !settled && branch","if branch","honor cannot settle a branch"),
(A,"record.event.seq >= *first","record.event.seq > *first","branch off by one"),
(A,"*first = seq.min(*first);","*first = seq.max(*first);","the last branch instead of the first"),
(A,"if !places.insert((under, seq))","if !places.insert((under, 0.max(seq))) && seq > 0","a branch at the start isn't one"),
(A,"self.reach.0.contains(&at).then(|| self.level_at(at))","Some(self.level_at(at))","events outside the reach have levels"),
(L,"next && prev.event.under == event.under","next","a chain may continue another's"),
(L,"let next = prev.event.seq.checked_add(1) == Some(event.seq);","let next = prev.event.seq < event.seq;","gaps allowed"),
(L,"None => event.prev.is_none() && event.seq == 0,","None => event.prev.is_none(),","a chain may start anywhere"),
(L,"None => event.prev.is_none() && event.seq == 0,","None => event.seq == 0,","a chain may follow a seat"),
(L,"if !missing.is_empty() {\n            return Err(Refused::Missing(missing));\n        }","","events citing what isn't there"),
(L,"if !grant.key.verify(EVENT, &bytes, &signature) {\n            return never(Why::Signature);\n        }","","signatures unchecked"),
(L,"if event.ledger != self.genesis.id {\n            return never(Why::Ledger);\n        }","","another ledger's events"),
(L,"if !grant.sound || grant","if grant","unsound grants act"),
(L,"event.seq >= max","event.seq > max","one event too many"),
(L,"grant.may_share && grant.max_events.is_none()","grant.may_share","capped shares may share"),
(L,"let may = grant.may_share && grant.max_events.is_none();","let may = grant.max_events.is_none();","may-share ignored"),
(L,"grant.path.len() <= MAX_PATH && share.judgeable()","share.judgeable()","depth unlimited"),
(L,"grant.path.len() <= MAX_PATH && share.judgeable()","grant.path.len() <= MAX_PATH","endings nobody can judge ignored"),
(L,"may && fits && scope::all_inside(&share.caps, &grant.caps)","may && fits","capabilities can grow"),
(L,"share.sound && above.contains(grant)","above.contains(grant)","unsound shares can be revoked"),
(L,"share.sound && above.contains(grant)","share.sound && share.path.contains(grant)","a share may revoke itself"),
(L,"share.sound && above.contains(grant)","share.sound && above.first() == Some(grant)","only the seat may revoke"),
(L,"share.sound && above.contains(grant)","share.sound","anyone may revoke"),
(S,"let commons = self.commons.is_none() || self.commons == other.commons;","let commons = true;","commons ignored"),
(S,"self.actions.covers(&other.actions) && self.names.covers(&other.names)","self.names.covers(&other.names)","actions ignored"),
(S,"self.actions.covers(&other.actions) && self.names.covers(&other.names)","self.actions.covers(&other.actions)","names ignored"),
(S,"(Some(_), None) => false,","(Some(_), None) => true,","open ends escape"),
(S,"*to <= from","*to < from","empty ranges"),
(S,"next.push(0);","next.push(1);","a name covers its neighbors"),
(E,"let honor = u.honor.iter().flat_map(|(grant, event)| [*grant, *event]);","let honor = std::iter::empty();","reach ignores what's honored"),
(E,"refs.extend(self.seen.iter().copied());","","reach ignores seen"),
(E,"refs.insert(self.under);","","reach ignores the grant"),
(E,"refs.extend(self.prev);","","reach ignores the chain"),
(E,"1 if !is_known(kind) => return","1 => return","known kinds by digest"),
(E,"(from != to).then_some(","Some(","a change that changes nothing"),
(K,"(canonical && !point.is_small_order())","canonical","small-order keys"),
(K,"(canonical && !point.is_small_order())","(!point.is_small_order())","Ed25519 keys in two encodings"),
(K,"canonical.then_some(PublicKey(Alg::P256(bytes)))","Some(PublicKey(Alg::P256(bytes)))","P-256 keys in two encodings"),
(K,"let message = pae(purpose, body);","let message = pae(\"\", body); let _ = purpose;","purpose not signed"),
(G,"let parts = vec![block.value(), Value::Bytes(name.to_vec())];","let parts = vec![Value::Bytes(name.to_vec())]; let _ = block;","seat ids the same in every ledger"),
(C,"if last.is_some_and(|last| last >= encoded) {","if last.is_some_and(|last| last > encoded) {","repeated map keys"),
(C,"if n < least {","if n < least.min(24) {","long integers"),
]
def run():
    r=subprocess.run(['cargo','test','-q','-p','sim','--no-fail-fast'],cwd=work,capture_output=True,text=True)
    return r.returncode,r.stdout+r.stderr
shutil.rmtree(work,ignore_errors=True)
shutil.copytree(root,work,ignore=shutil.ignore_patterns('target','.git','__pycache__'))
code,out=run(); assert code==0,out[-2000:]
alive=[]; broken=[]
M=[m for m in M if len(sys.argv)<3 or sys.argv[2] in m[3]]
for f,a,b,name in M:
    p=os.path.join(work,'crates/kernel/src',f); s=open(p).read(); assert s.count(a)==1,(s.count(a),name)
    open(p,'w').write(s.replace(a,b)); code,out=run(); open(p,'w').write(s)
    if 'could not compile' in out and 'kernel' in out.split('could not compile')[1][:20]: broken.append(name); print('DOES NOT COMPILE',name,out[:600])
    elif code==0: alive.append(name)
print(len(M),'mutants',len(M)-len(alive)-len(broken),'caught; alive:',alive,'; uncompilable:',broken)
