"""Runs sim.py's random worlds one at a time, each in a child process (one.py) with a cap on its time, logging each world
as a line of JSON so that a run stopped part way resumes where it stopped. A world past its cap is killed, logged as
capped and counted; the totals at the end name the capped worlds. One job at a time: the machine is shared.
Usage: drive.py seed worlds cap-seconds log.jsonl"""
import json, os, queue, subprocess, sys, threading, time
if os.environ.get('PYTHONHASHSEED')!='0': sys.exit('set PYTHONHASHSEED=0: worlds depend on hash order')
seed=int(sys.argv[1]); N=int(sys.argv[2]); CAP=float(sys.argv[3]); out=sys.argv[4]
here=os.path.dirname(os.path.abspath(__file__))
done={}
if os.path.exists(out):
    for line in open(out):
        if line.strip(): d=json.loads(line); done[d['w']]=d
log=open(out,'a')
def record(d): log.write(json.dumps(d)+'\n'); log.flush(); done[d['w']]=d
w=0
while w<N:
    while w<N and w in done: w+=1
    if w>=N: break
    p=subprocess.Popen([sys.executable,'-u',os.path.join(here,'one.py'),str(seed),str(w),str(N)],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
    q=queue.Queue()
    def pump():
        for l in p.stdout: q.put(l)
        q.put(None)
    threading.Thread(target=pump,daemon=True).start()
    cur=None; t0=time.time()
    while True:
        try: line=q.get(timeout=5)
        except queue.Empty:
            if cur is not None and time.time()-t0>CAP:
                p.kill(); p.wait(); record({'w':cur,'capped':CAP}); print('world %d capped at %.0fs'%(cur,CAP),flush=True); w=cur+1; break
            continue
        if line is None:
            p.wait()
            if cur is not None and cur not in done: print('child died at world %d'%cur,flush=True); record({'w':cur,'died':1}); w=cur+1
            else: w=N if cur is None else cur+1
            break
        try: d=json.loads(line)
        except ValueError: print('child: '+line.rstrip(),flush=True); continue
        if 'start' in d: cur=d['start']; t0=time.time(); continue
        record(d)
        if d['t']>120 or d['f']: print('world %d %.0fs %s'%(d['w'],d['t'],d['f'] or ''),flush=True)
        w=d['w']+1
st={}; f={}; capped=[]; died=[]; tt=0
for d in sorted(done.values(),key=lambda d: d['w']):
    if d['w']>=N: continue
    if 'capped' in d: capped.append(d['w']); continue
    if 'died' in d: died.append(d['w']); continue
    tt+=d['t']
    for k,v in d['st'].items(): st[k]=st.get(k,0)+v
    for k,v in d['f'].items():
        if k=='worlds': f.setdefault('worlds',[]).extend(v)
        else: f[k]=f.get(k,0)+v
print('seed %d: %d worlds run, capped %s, died %s, %.0fs'%(seed,sum(1 for d in done.values() if d['w']<N)-len(capped)-len(died),capped,died,tt))
print('fails',f)
for k in sorted(st): print('  %-60s %s'%(k,st[k]))
