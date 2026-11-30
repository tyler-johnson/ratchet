"""drive.py's child: sim.py's random worlds first to last-1 of a seed, each checked on its own and reported as a line of
JSON, after a line naming the world it starts. Usage: one.py seed first last"""
import json, os, sys, time
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import sim
seed=int(sys.argv[1]); first=int(sys.argv[2]); last=int(sys.argv[3])
for w in range(first,last):
    print(json.dumps({'start':w}),flush=True)
    st={}; t=time.time(); f=sim.check(w+1,seed,st,first=w)
    print(json.dumps({'w':w,'t':round(time.time()-t,1),'st':st,'f':f}),flush=True)
